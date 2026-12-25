//! Provisioning planner & hardware auto-probe for `atrium-installer`.
//!
//! Pure functions produce deterministic partitioning, Btrfs subvolume, GPU driver,
//! CachyOS microarchitecture repo, and `systemd-boot` plans so every path is unit-tested
//! without touching real host disks.

use std::fs;
use std::path::Path;

use atrium_ipc::{GpuInfo, GpuVendor};
use serde::{Deserialize, Serialize};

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
}

/// Exact disk partitioning & Btrfs subvolume plan shown on Screen 2 and run on Screen 3.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartitionPlan {
    pub target_disk: String,
    pub efi_size_gib: u32,
    pub efi_filesystem: String,
    pub root_filesystem: String,
    pub mount_options: String,
    pub subvolumes: Vec<String>,
    pub driver_packages: Vec<String>,
    pub bootloader: String,
}

/// Determines the optimal CachyOS microarchitecture repo tier from CPU flags.
#[must_use]
pub fn select_cachyos_repo_tier(cpu_flags: &str) -> &'static str {
    let has = |flag: &str| cpu_flags.split_whitespace().any(|f| f == flag);
    if has("avx512f") && has("avx512_vnni") && has("gfni") && has("vaes") {
        // Zen 4 / Zen 5 or modern AVX-512 Intel.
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

/// Builds the canonical Atrium TVOS Btrfs + `systemd-boot` partition plan.
#[must_use]
pub fn build_partition_plan(target_disk: &str, gpu: &GpuInfo) -> PartitionPlan {
    PartitionPlan {
        target_disk: target_disk.to_string(),
        efi_size_gib: 2,
        efi_filesystem: "FAT32".into(),
        root_filesystem: "Btrfs".into(),
        mount_options: "compress=zstd:1,noatime".into(),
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

/// Formats the exact provisioning command sequence for logging, dry-run, or execution.
#[must_use]
pub fn render_provisioning_commands(plan: &PartitionPlan, repo_tier: &str) -> Vec<String> {
    let part_prefix = if plan.target_disk.contains("nvme") || plan.target_disk.contains("mmcblk") {
        format!("{}p", plan.target_disk)
    } else {
        plan.target_disk.clone()
    };
    let efi_part = format!("{part_prefix}1");
    let root_part = format!("{part_prefix}2");
    let drivers = plan.driver_packages.join(" ");

    vec![
        format!("parted -s {} mklabel gpt", plan.target_disk),
        format!(
            "parted -s {} mkpart ESP fat32 1MiB {}GiB",
            plan.target_disk, plan.efi_size_gib
        ),
        format!("parted -s {} set 1 esp on", plan.target_disk),
        format!(
            "parted -s {} mkpart primary btrfs {}GiB 100%",
            plan.target_disk, plan.efi_size_gib
        ),
        format!("mkfs.fat -F32 {}", efi_part),
        format!("mkfs.btrfs -f -L ATRIUM_ROOT {}", root_part),
        format!("mount {} /mnt", root_part),
        "btrfs subvolume create /mnt/@".into(),
        "btrfs subvolume create /mnt/@home".into(),
        "btrfs subvolume create /mnt/@var_games".into(),
        "btrfs subvolume create /mnt/@snapshots".into(),
        "umount /mnt".into(),
        format!(
            "mount -o subvol=@,{} {} /mnt",
            plan.mount_options, root_part
        ),
        format!(
            "mount --mkdir -o subvol=@home,{} {} /mnt/home",
            plan.mount_options, root_part
        ),
        format!(
            "mount --mkdir -o subvol=@var_games,{} {} /mnt/var/lib/atrium/games",
            plan.mount_options, root_part
        ),
        format!(
            "mount --mkdir -o subvol=@snapshots,{} {} /mnt/.snapshots",
            plan.mount_options, root_part
        ),
        format!("mount --mkdir {} /mnt/boot", efi_part),
        format!(
            "pacstrap -K /mnt base linux-cachyos linux-cachyos-headers scx-scheds ananicy-cpp cachyos-ananicy-rules btrfs-progs greetd inputplumber atrium-compositor atrium-tvd atrium-pam-pin atrium-shell {} # repo tier: {}",
            drivers, repo_tier
        ),
        "arch-chroot /mnt bootctl install".into(),
        "arch-chroot /mnt systemctl enable greetd atrium-tvd NetworkManager bluetooth".into(),
        "touch /mnt/var/lib/atrium/first-boot-onboarding".into(),
    ]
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

    HardwareProbe {
        gpu,
        form_factor,
        uefi,
        tpm2,
        iommu,
        cachyos_repo_tier: repo_tier,
        network_connected,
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
    fn builds_btrfs_subvolume_and_driver_plan() {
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
        let plan = build_partition_plan("/dev/nvme0n1", &amd);
        assert_eq!(plan.efi_size_gib, 2);
        assert_eq!(
            plan.subvolumes,
            vec!["@", "@home", "@var_games", "@snapshots"]
        );
        assert!(plan.driver_packages.contains(&"vulkan-radeon".to_string()));
        let cmds = render_provisioning_commands(&plan, "cachyos-v3");
        assert!(cmds.iter().any(|c| c.contains("/dev/nvme0n1p1")));
        assert!(cmds.iter().any(|c| c.contains("subvol=@var_games")));
        assert!(cmds.iter().any(|c| c.contains("bootctl install")));
    }
}
