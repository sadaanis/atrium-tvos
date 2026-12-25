//! Sub-1-minute offline `unsquashfs` provisioning engine & hardware auto-probe
//! for `atrium-installer`.
//!
//! Pure functions produce deterministic partitioning, Btrfs subvolume, GPU driver,
//! CachyOS microarchitecture repo, and `systemd-boot` plans so every path is unit-tested
//! without touching real host disks. Destructive disk execution is strictly gated behind
//! `is_live_iso_environment()`.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::Instant;

use atrium_ipc::{GpuInfo, GpuVendor};
use serde::{Deserialize, Serialize};

/// Canonical SquashFS image path on the booted Atrium TVOS live ISO.
pub const LIVE_SQUASHFS_PATH: &str = "/run/archiso/bootmnt/arch/x86_64/airootfs.sfs";

/// Canonical kernel path on the booted Atrium TVOS live ISO.
pub const LIVE_KERNEL_PATH: &str = "/run/archiso/bootmnt/arch/boot/x86_64/vmlinuz-linux-cachyos";

/// Detected system form factor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormFactor {
    Handheld,
    DesktopOrHtpc,
}

/// Installation mode chosen by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallMode {
    EraseDisk,
    AdvancedPartitioning,
}

/// Candidate target disk detected from `/sys/block`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiskInfo {
    pub path: String,
    pub size_gib: u64,
    pub model: String,
}

/// Complete hardware probe summary shown on Screen 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HardwareProbe {
    pub gpu: GpuInfo,
    pub form_factor: FormFactor,
    pub uefi: bool,
    pub tpm2: bool,
    pub iommu: bool,
    pub cachyos_repo_tier: String,
    pub network_connected: bool,
    pub target_disks: Vec<DiskInfo>,
}

/// Exact disk partitioning & Btrfs subvolume plan shown on Screen 2 and run on Screen 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionPlan {
    pub target_disk: String,
    pub target_disk_gib: u64,
    pub efi_size_gib: u32,
    pub efi_filesystem: String,
    pub root_filesystem: String,
    pub mount_options: String,
    pub subvolumes: Vec<String>,
    pub driver_packages: Vec<String>,
    pub bootloader: String,
}

/// Progress update streamed from the background installer thread to the GPUI UI.
#[derive(Debug, Clone)]
pub enum InstallEvent {
    Log(String),
    Progress {
        pct: u32,
        milestone: usize,
        subtitle: String,
        elapsed_secs: u64,
    },
    Done {
        elapsed_secs: u64,
    },
    Failed(String),
}

/// Returns `true` only when running inside the booted Atrium TVOS live ISO with SquashFS present.
#[must_use]
pub fn is_live_iso_environment() -> bool {
    Path::new(LIVE_SQUASHFS_PATH).is_file()
}

/// Determines the optimal CachyOS microarchitecture repo tier from CPU flags.
#[must_use]
pub fn select_cachyos_repo_tier(cpu_flags: &str) -> &'static str {
    let has = |flag: &str| cpu_flags.split_whitespace().any(|f| f == flag);
    if has("avx512f") && has("avx512_vnni") && has("gfni") && has("vaes") {
        "cachyos-v4"
    } else if has("avx2") && has("bmi2") && has("fma") {
        "cachyos-v3"
    } else {
        "cachyos"
    }
}

/// Selects the GPU driver packages matching detected hardware.
#[must_use]
pub fn driver_packages_for_gpu(gpu: &GpuInfo) -> Vec<String> {
    match gpu.vendor {
        GpuVendor::Amd => vec![
            "mesa".into(),
            "vulkan-radeon".into(),
            "lib32-vulkan-radeon".into(),
        ],
        GpuVendor::Nvidia => {
            if gpu.nvidia_open_supported {
                vec![
                    "nvidia-open".into(),
                    "nvidia-utils".into(),
                    "lib32-nvidia-utils".into(),
                ]
            } else {
                vec![
                    "nvidia-580xx".into(),
                    "nvidia-580xx-utils".into(),
                    "lib32-nvidia-580xx-utils".into(),
                ]
            }
        }
        GpuVendor::Intel => vec![
            "mesa".into(),
            "vulkan-intel".into(),
            "lib32-vulkan-intel".into(),
            "intel-media-driver".into(),
        ],
        GpuVendor::Unknown => vec!["mesa".into()],
    }
}

/// Detects writable non-removable block devices suitable for installation (sorted largest first).
#[must_use]
pub fn detect_target_disks() -> Vec<DiskInfo> {
    let mut disks = Vec::new();
    let Ok(entries) = fs::read_dir("/sys/block") else {
        return disks;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !(name.starts_with("nvme")
            || name.starts_with("vd")
            || name.starts_with("sd")
            || name.starts_with("mmcblk"))
        {
            continue;
        }
        if name.starts_with("mmcblk") && name.contains("boot") {
            continue;
        }
        let dev_dir = entry.path();
        let removable =
            fs::read_to_string(dev_dir.join("removable")).is_ok_and(|s| s.trim() == "1");
        let ro = fs::read_to_string(dev_dir.join("ro")).is_ok_and(|s| s.trim() == "1");
        if removable || ro {
            continue;
        }
        let sectors = fs::read_to_string(dev_dir.join("size"))
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
            .unwrap_or(0);
        let size_gib = (sectors * 512) / (1024 * 1024 * 1024);
        if size_gib < 8 {
            continue;
        }
        let model = fs::read_to_string(dev_dir.join("device/model"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if name.starts_with("nvme") {
                    "NVMe SSD".to_string()
                } else if name.starts_with("vd") {
                    "VirtIO Disk".to_string()
                } else {
                    "Storage Drive".to_string()
                }
            });
        disks.push(DiskInfo {
            path: format!("/dev/{name}"),
            size_gib,
            model,
        });
    }
    disks.sort_by_key(|d| std::cmp::Reverse(d.size_gib));
    disks
}

fn partition_paths(disk: &str) -> (String, String) {
    let prefix = if disk.contains("nvme") || disk.contains("mmcblk") {
        format!("{disk}p")
    } else {
        disk.to_string()
    };
    (format!("{prefix}1"), format!("{prefix}2"))
}

/// Builds the canonical Atrium TVOS Btrfs + `systemd-boot` partition plan.
#[must_use]
pub fn build_partition_plan(target_disk: &str, disk_gib: u64, gpu: &GpuInfo) -> PartitionPlan {
    PartitionPlan {
        target_disk: target_disk.to_string(),
        target_disk_gib: disk_gib,
        efi_size_gib: 2,
        efi_filesystem: "FAT32".into(),
        root_filesystem: "Btrfs".into(),
        mount_options: "compress=zstd:1,noatime,space_cache=v2".into(),
        subvolumes: vec![
            "@".into(),
            "@home".into(),
            "@var_games".into(),
            "@snapshots".into(),
        ],
        driver_packages: driver_packages_for_gpu(gpu),
        bootloader: "systemd-boot".into(),
    }
}

/// Formats the exact sub-1-minute offline `unsquashfs` provisioning command sequence.
#[must_use]
pub fn render_provisioning_commands(plan: &PartitionPlan, repo_tier: &str) -> Vec<String> {
    let (efi_part, root_part) = partition_paths(&plan.target_disk);
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    vec![
        format!("parted -s {} mklabel gpt", plan.target_disk),
        format!(
            "parted -s {} mkpart ESP fat32 1MiB {}GiB && parted -s {} set 1 esp on",
            plan.target_disk, plan.efi_size_gib, plan.target_disk
        ),
        format!(
            "parted -s {} mkpart primary btrfs {}GiB 100%",
            plan.target_disk, plan.efi_size_gib
        ),
        format!("mkfs.fat -F32 {efi_part}"),
        format!("mkfs.btrfs -f -L ATRIUM_ROOT {root_part}"),
        format!(
            "mount {root_part} /mnt && btrfs subvolume create /mnt/{{@,@home,@var_games,@snapshots}}"
        ),
        format!(
            "mount -o subvol=@,{} {root_part} /mnt && mount --mkdir -o subvol=@home,{} {root_part} /mnt/home && mount --mkdir -o subvol=@var_games,{} {root_part} /mnt/var/lib/atrium/games && mount --mkdir -o subvol=@snapshots,{} {root_part} /mnt/.snapshots && mount --mkdir {efi_part} /mnt/boot",
            plan.mount_options, plan.mount_options, plan.mount_options, plan.mount_options
        ),
        format!("unsquashfs -f -d /mnt -p {cores} {LIVE_SQUASHFS_PATH}"),
        "rm -f /mnt/etc/mkinitcpio.conf.d/archiso.conf /mnt/usr/local/bin/atrium-live-session"
            .into(),
        "configure /mnt/etc/greetd/config.toml -> /usr/local/bin/atrium-session".into(),
        "genfstab -U /mnt >> /mnt/etc/fstab".into(),
        format!("cp {LIVE_KERNEL_PATH} /mnt/boot/vmlinuz-linux-cachyos"),
        format!("arch-chroot /mnt mkinitcpio -p linux-cachyos # zstd -1 -T0 • tier {repo_tier}"),
        "arch-chroot /mnt bootctl --esp-path=/mnt/boot install".into(),
        "write /mnt/boot/loader/entries/atrium-tvos.conf (rootflags=subvol=@ rw quiet)".into(),
        "btrfs subvolume snapshot -r /mnt /mnt/.snapshots/initial-install".into(),
        "touch /mnt/var/lib/atrium/first-boot-onboarding && sync && umount -R /mnt".into(),
    ]
}

fn run_step(cmd: &mut Command, label: &str, tx: &Sender<InstallEvent>) -> Result<(), String> {
    let _ = tx.send(InstallEvent::Log(format!("$ {label}")));
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("failed to spawn `{label}`: {e}"))?;
    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                let _ = tx.send(InstallEvent::Log(line));
            }
        }
    }
    let status = child
        .wait()
        .map_err(|e| format!("wait failed for `{label}`: {e}"))?;
    if !status.success() {
        return Err(format!("`{label}` exited with {status}"));
    }
    Ok(())
}

fn run_shell_step(script: &str, label: &str, tx: &Sender<InstallEvent>) -> Result<(), String> {
    let mut cmd = Command::new("bash");
    cmd.args(["-euo", "pipefail", "-c", script]);
    run_step(&mut cmd, label, tx)
}

/// Executes the real sub-1-minute offline `unsquashfs` bare-metal installation.
///
/// Safety invariant: refuses to run unless `is_live_iso_environment()` is `true`.
pub fn execute_fast_install(plan: &PartitionPlan, tx: Sender<InstallEvent>) {
    if !is_live_iso_environment() {
        let _ = tx.send(InstallEvent::Failed(
            "Refusing to partition disk outside the booted Atrium TVOS live ISO.".into(),
        ));
        return;
    }

    let started = Instant::now();
    let emit = |pct: u32, milestone: usize, subtitle: &str| {
        let _ = tx.send(InstallEvent::Progress {
            pct,
            milestone,
            subtitle: subtitle.to_string(),
            elapsed_secs: started.elapsed().as_secs(),
        });
    };

    let (efi_part, root_part) = partition_paths(&plan.target_disk);
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    // Milestone 0: Partition & Btrfs subvolumes (~2s)
    emit(4, 0, "Partitioning storage & creating Btrfs subvolumes…");
    let part_script = format!(
        r#"
umount -R /mnt 2>/dev/null || true
parted -s "{disk}" mklabel gpt
parted -s "{disk}" mkpart ESP fat32 1MiB {efi_gib}GiB
parted -s "{disk}" set 1 esp on
parted -s "{disk}" mkpart primary btrfs {efi_gib}GiB 100%
udevadm settle --timeout=10
mkfs.fat -F32 "{efi}"
mkfs.btrfs -f -L ATRIUM_ROOT "{root}"
mount "{root}" /mnt
btrfs subvolume create /mnt/@
btrfs subvolume create /mnt/@home
btrfs subvolume create /mnt/@var_games
btrfs subvolume create /mnt/@snapshots
umount /mnt
mount -o subvol=@,{opts} "{root}" /mnt
mount --mkdir -o subvol=@home,{opts} "{root}" /mnt/home
mount --mkdir -o subvol=@var_games,{opts} "{root}" /mnt/var/lib/atrium/games
mount --mkdir -o subvol=@snapshots,{opts} "{root}" /mnt/.snapshots
mount --mkdir "{efi}" /mnt/boot
"#,
        disk = plan.target_disk,
        efi_gib = plan.efi_size_gib,
        efi = efi_part,
        root = root_part,
        opts = plan.mount_options,
    );
    if let Err(err) = run_shell_step(&part_script, "partition + mkfs.btrfs + subvolumes", &tx) {
        let _ = tx.send(InstallEvent::Failed(err));
        return;
    }

    // Milestone 1: Multi-core offline SquashFS extraction (~12-28s)
    emit(18, 1, "Extracting pre-built Atrium TVOS system image…");
    let mut unsquash = Command::new("unsquashfs");
    unsquash.args([
        "-f",
        "-no-progress",
        "-d",
        "/mnt",
        "-p",
        &cores.to_string(),
        LIVE_SQUASHFS_PATH,
    ]);
    if let Err(err) = run_step(
        &mut unsquash,
        &format!("unsquashfs -f -d /mnt -p {cores} airootfs.sfs"),
        &tx,
    ) {
        let _ = tx.send(InstallEvent::Failed(err));
        return;
    }

    // Milestone 2: fstab, fast zstd-1 initramfs, greetd session switch, systemd-boot (~5-10s)
    emit(
        74,
        2,
        "Configuring systemd-boot, initramfs & console session…",
    );
    let config_script = format!(
        r#"
rm -f /mnt/etc/mkinitcpio.conf.d/archiso.conf /mnt/usr/local/bin/atrium-live-session
cat > /mnt/etc/greetd/config.toml <<'EOF'
[terminal]
vt = 1

[default_session]
command = "/usr/local/bin/atrium-session"
user = "root"
EOF
cat > /mnt/etc/mkinitcpio.conf.d/atrium-target.conf <<'EOF'
HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block filesystems fsck)
COMPRESSION="zstd"
COMPRESSION_OPTIONS=(-1 -T0)
EOF
mkdir -p /mnt/boot /mnt/var/lib/atrium
cp "{kernel}" /mnt/boot/vmlinuz-linux-cachyos
genfstab -U /mnt > /mnt/etc/fstab
arch-chroot /mnt mkinitcpio -p linux-cachyos
arch-chroot /mnt bootctl --esp-path=/boot install
ROOT_UUID="$(blkid -s UUID -o value "{root}")"
mkdir -p /mnt/boot/loader/entries
cat > /mnt/boot/loader/loader.conf <<'EOF'
default atrium-tvos.conf
timeout 1
console-mode max
editor no
EOF
cat > /mnt/boot/loader/entries/atrium-tvos.conf <<EOF
title   Atrium TVOS 1.0
linux   /vmlinuz-linux-cachyos
initrd  /initramfs-linux-cachyos.img
options root=UUID=${{ROOT_UUID}} rootflags=subvol=@ rw quiet
EOF
"#,
        kernel = LIVE_KERNEL_PATH,
        root = root_part,
    );
    if let Err(err) = run_shell_step(&config_script, "mkinitcpio (zstd -1 -T0) + bootctl", &tx) {
        let _ = tx.send(InstallEvent::Failed(err));
        return;
    }

    // Milestone 3: Initial snapshot, onboarding marker, sync & unmount (~1s)
    emit(94, 3, "Creating Btrfs recovery snapshot & finalizing…");
    let finish_script = r#"
btrfs subvolume snapshot -r /mnt /mnt/.snapshots/initial-install || true
touch /mnt/var/lib/atrium/first-boot-onboarding
sync
umount -R /mnt
"#;
    if let Err(err) = run_shell_step(finish_script, "btrfs snapshot + sync + umount", &tx) {
        let _ = tx.send(InstallEvent::Failed(err));
        return;
    }

    let elapsed = started.elapsed().as_secs();
    let _ = tx.send(InstallEvent::Log(format!(
        "Installation completed cleanly in {elapsed}s."
    )));
    let _ = tx.send(InstallEvent::Done {
        elapsed_secs: elapsed,
    });
}

/// Performs a read-only hardware probe on the running machine.
#[must_use]
pub fn probe_host_hardware() -> HardwareProbe {
    let cpuinfo = fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let flags_line = cpuinfo
        .lines()
        .find(|l| l.starts_with("flags"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v)
        .unwrap_or("");
    let repo_tier = select_cachyos_repo_tier(flags_line).to_string();

    let chassis = fs::read_to_string("/sys/class/dmi/id/chassis_type")
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    let form_factor = if matches!(chassis.as_str(), "30" | "31" | "32") {
        FormFactor::Handheld
    } else {
        FormFactor::DesktopOrHtpc
    };

    let gpu = probe_primary_gpu(Path::new("/sys/class/drm"));
    let uefi = Path::new("/sys/firmware/efi").is_dir();
    let tpm2 =
        fs::read_to_string("/sys/class/tpm/tpm0/tpm_version_major").is_ok_and(|s| s.trim() == "2");
    let iommu = Path::new("/sys/kernel/iommu_groups")
        .read_dir()
        .is_ok_and(|mut d| d.next().is_some());
    let network_connected = Path::new("/sys/class/net").read_dir().is_ok_and(|entries| {
        entries.flatten().any(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            name != "lo"
                && fs::read_to_string(e.path().join("operstate")).is_ok_and(|st| st.trim() == "up")
        })
    });
    let target_disks = detect_target_disks();

    HardwareProbe {
        gpu,
        form_factor,
        uefi,
        tpm2,
        iommu,
        cachyos_repo_tier: repo_tier,
        network_connected,
        target_disks,
    }
}

fn probe_primary_gpu(drm_root: &Path) -> GpuInfo {
    if let Ok(entries) = fs::read_dir(drm_root) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("card") || name.contains('-') {
                continue;
            }
            let dev = entry.path().join("device");
            let vendor_id = fs::read_to_string(dev.join("vendor"))
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let device_id = fs::read_to_string(dev.join("device"))
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_default();
            let vendor = match vendor_id.as_str() {
                "0x1002" => GpuVendor::Amd,
                "0x10de" => GpuVendor::Nvidia,
                "0x8086" => GpuVendor::Intel,
                _ => GpuVendor::Unknown,
            };
            let dev_num = u16::from_str_radix(device_id.trim_start_matches("0x"), 16).unwrap_or(0);
            let nvidia_open = vendor == GpuVendor::Nvidia && dev_num >= 0x1e00;
            return GpuInfo {
                vendor,
                vendor_id,
                device_id,
                arch: String::new(),
                driver_in_use: String::new(),
                supports_dlss: nvidia_open,
                supports_fsr4: vendor == GpuVendor::Amd,
                supports_xess: vendor != GpuVendor::Unknown,
                supports_vrs_2x2: vendor == GpuVendor::Amd,
                needs_rdna3_wmma_workaround: false,
                nvidia_open_supported: nvidia_open,
                recommended_driver_pkg: match vendor {
                    GpuVendor::Amd => "vulkan-radeon".into(),
                    GpuVendor::Nvidia if nvidia_open => "nvidia-open".into(),
                    GpuVendor::Nvidia => "nvidia-580xx".into(),
                    GpuVendor::Intel => "vulkan-intel".into(),
                    GpuVendor::Unknown => "mesa".into(),
                },
                recommended_vaapi_driver: String::new(),
                recommended_jellyfin_hwaccel: String::new(),
            };
        }
    }
    GpuInfo {
        vendor: GpuVendor::Unknown,
        vendor_id: String::new(),
        device_id: String::new(),
        arch: String::new(),
        driver_in_use: String::new(),
        supports_dlss: false,
        supports_fsr4: false,
        supports_xess: false,
        supports_vrs_2x2: false,
        needs_rdna3_wmma_workaround: false,
        nvidia_open_supported: false,
        recommended_driver_pkg: "mesa".into(),
        recommended_vaapi_driver: String::new(),
        recommended_jellyfin_hwaccel: "none".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_correct_cachyos_repo_tier() {
        assert_eq!(select_cachyos_repo_tier("sse2 avx2 bmi2 fma"), "cachyos-v3");
        assert_eq!(
            select_cachyos_repo_tier("avx2 bmi2 fma avx512f avx512_vnni gfni vaes"),
            "cachyos-v4"
        );
        assert_eq!(select_cachyos_repo_tier("sse2 sse4_2"), "cachyos");
    }

    #[test]
    fn builds_fast_offline_unsquashfs_plan() {
        let amd = GpuInfo {
            vendor: GpuVendor::Amd,
            vendor_id: "0x1002".into(),
            device_id: "0x744c".into(),
            arch: "RDNA 3".into(),
            driver_in_use: "amdgpu".into(),
            supports_dlss: false,
            supports_fsr4: true,
            supports_xess: true,
            supports_vrs_2x2: true,
            needs_rdna3_wmma_workaround: true,
            nvidia_open_supported: false,
            recommended_driver_pkg: "vulkan-radeon".into(),
            recommended_vaapi_driver: "radeonsi".into(),
            recommended_jellyfin_hwaccel: "vaapi".into(),
        };
        let plan = build_partition_plan("/dev/nvme0n1", 512, &amd);
        assert_eq!(plan.efi_size_gib, 2);
        assert_eq!(
            plan.subvolumes,
            vec!["@", "@home", "@var_games", "@snapshots"]
        );
        assert!(plan.driver_packages.contains(&"vulkan-radeon".to_string()));
        let cmds = render_provisioning_commands(&plan, "cachyos-v3");
        assert!(cmds.iter().any(|c| c.contains("/dev/nvme0n1p1")));
        assert!(cmds.iter().any(|c| c.contains("unsquashfs")));
        assert!(cmds.iter().any(|c| c.contains("atrium-session")));
        assert!(cmds.iter().any(|c| c.contains("genfstab -U")));
        assert!(cmds.iter().any(|c| c.contains("bootctl")));
        assert!(cmds.iter().any(|c| c.contains("btrfs subvolume snapshot")));
    }
}
