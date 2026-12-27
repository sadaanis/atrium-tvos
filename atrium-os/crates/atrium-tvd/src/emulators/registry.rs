//! Registry, host detection, 1-click installation, and fullscreen Gamescope launch
//! for the 7 first-class Atrium Classics emulators.

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

/// Static definition of one first-class emulator.
#[derive(Debug, Clone, Copy)]
pub struct EmulatorDef {
    pub id: &'static str,
    pub name: &'static str,
    pub systems_label: &'static str,
    pub binaries: &'static [&'static str],
    pub flatpak_id: Option<&'static str>,
    pub github_repo: Option<&'static str>,
    pub input_profile: &'static str,
    pub description: &'static str,
}

pub const EMULATORS: [EmulatorDef; 7] = [
    EmulatorDef {
        id: "duckstation",
        name: "DuckStation",
        systems_label: "PS1",
        binaries: &["duckstation-qt", "duckstation", "duckstation-nogui"],
        flatpak_id: Some("org.duckstation.DuckStation"),
        github_repo: None,
        input_profile: "console-ps",
        description: "High-compatibility PlayStation 1 emulator with PGXP and upscaling.",
    },
    EmulatorDef {
        id: "pcsx2",
        name: "PCSX2",
        systems_label: "PS2",
        binaries: &["pcsx2-qt", "pcsx2", "PCSX2"],
        flatpak_id: Some("net.pcsx2.PCSX2"),
        github_repo: None,
        input_profile: "console-ps",
        description: "PlayStation 2 emulator with built-in Memory Card Manager.",
    },
    EmulatorDef {
        id: "rpcs3",
        name: "RPCS3",
        systems_label: "PS3",
        binaries: &["rpcs3", "RPCS3"],
        flatpak_id: Some("net.rpcs3.RPCS3"),
        github_repo: None,
        input_profile: "console-ps",
        description: "Open-source PlayStation 3 emulator with trophy directory support.",
    },
    EmulatorDef {
        id: "shadps4",
        name: "shadPS4",
        systems_label: "PS4",
        binaries: &["shadps4", "shadPS4QtLauncher-qt.AppImage"],
        flatpak_id: None,
        github_repo: Some("shadps4-emu/shadPS4"),
        input_profile: "console-ps",
        description: "PlayStation 4 emulator with guided Base + Update .pkg installer.",
    },
    EmulatorDef {
        id: "ppsspp",
        name: "PPSSPP",
        systems_label: "PSP",
        binaries: &["PPSSPPSDL", "PPSSPPQt", "ppsspp"],
        flatpak_id: Some("org.ppsspp.PPSSPP"),
        github_repo: None,
        input_profile: "console-ps",
        description: "Fast, portable PlayStation Portable emulator for TV and handhelds.",
    },
    EmulatorDef {
        id: "dolphin",
        name: "Dolphin",
        systems_label: "GameCube / Wii",
        binaries: &["dolphin-emu", "dolphin-emu-qt2"],
        flatpak_id: Some("org.DolphinEmu.dolphin-emu"),
        github_repo: None,
        input_profile: "console-nintendo",
        description: "Flagship GameCube and Wii emulator with HD texture support.",
    },
    EmulatorDef {
        id: "retroarch",
        name: "RetroArch",
        systems_label: "NES / SNES / N64 / GB / GBC / GBA / Genesis / Saturn / Dreamcast",
        binaries: &["retroarch"],
        flatpak_id: Some("org.libretro.RetroArch"),
        github_repo: None,
        input_profile: "console-retro",
        description: "Unified libretro frontend for 8-bit, 16-bit, and classic 3D systems.",
    },
];

/// Live status payload returned by `ListEmulatorsJson`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorStatus {
    pub id: String,
    pub name: String,
    pub systems_label: String,
    pub description: String,
    pub installed: bool,
    pub install_source: String, // "binary" | "flatpak" | "appimage" | "missing"
    pub target: Option<String>,
    pub flatpak_id: Option<String>,
    pub input_profile: String,
}

#[must_use]
pub fn find_emulator_def(id: &str) -> Option<&'static EmulatorDef> {
    EMULATORS.iter().find(|e| e.id.eq_ignore_ascii_case(id))
}

#[must_use]
pub fn emulators_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            PathBuf::from(home).join(".local/share")
        });
    base.join("atrium").join("emulators")
}

fn find_in_path(bin: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let p = dir.join(bin);
        if fs::metadata(&p).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0)) {
            return Some(p);
        }
    }
    None
}

fn is_flatpak_installed(app_id: &str) -> bool {
    if find_in_path("flatpak").is_none() {
        return false;
    }
    Command::new("flatpak")
        .args(["info", app_id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn find_local_appimage(emu_id: &str) -> Option<PathBuf> {
    let dir = emulators_dir().join(emu_id);
    let entries = fs::read_dir(&dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            if (name.ends_with(".appimage") || name == emu_id)
                && fs::metadata(&p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
            {
                return Some(p);
            }
        }
    }
    None
}

#[must_use]
pub fn detect_emulator(def: &EmulatorDef) -> EmulatorStatus {
    for bin in def.binaries {
        if let Some(p) = find_in_path(bin) {
            return EmulatorStatus {
                id: def.id.to_string(),
                name: def.name.to_string(),
                systems_label: def.systems_label.to_string(),
                description: def.description.to_string(),
                installed: true,
                install_source: "binary".to_string(),
                target: Some(p.display().to_string()),
                flatpak_id: def.flatpak_id.map(ToString::to_string),
                input_profile: def.input_profile.to_string(),
            };
        }
    }
    if let Some(app_img) = find_local_appimage(def.id) {
        return EmulatorStatus {
            id: def.id.to_string(),
            name: def.name.to_string(),
            systems_label: def.systems_label.to_string(),
            description: def.description.to_string(),
            installed: true,
            install_source: "appimage".to_string(),
            target: Some(app_img.display().to_string()),
            flatpak_id: def.flatpak_id.map(ToString::to_string),
            input_profile: def.input_profile.to_string(),
        };
    }
    if let Some(fp_id) = def.flatpak_id
        && is_flatpak_installed(fp_id)
    {
        return EmulatorStatus {
            id: def.id.to_string(),
            name: def.name.to_string(),
            systems_label: def.systems_label.to_string(),
            description: def.description.to_string(),
            installed: true,
            install_source: "flatpak".to_string(),
            target: Some(fp_id.to_string()),
            flatpak_id: Some(fp_id.to_string()),
            input_profile: def.input_profile.to_string(),
        };
    }
    EmulatorStatus {
        id: def.id.to_string(),
        name: def.name.to_string(),
        systems_label: def.systems_label.to_string(),
        description: def.description.to_string(),
        installed: false,
        install_source: "missing".to_string(),
        target: None,
        flatpak_id: def.flatpak_id.map(ToString::to_string),
        input_profile: def.input_profile.to_string(),
    }
}

#[must_use]
pub fn detect_all_emulators() -> Vec<EmulatorStatus> {
    EMULATORS.iter().map(detect_emulator).collect()
}

/// Builds the fullscreen Gamescope + emulator command argv for launching a ROM.
#[must_use]
pub fn build_launch_argv(
    status: &EmulatorStatus,
    rom_path: &str,
    ps2_memcard: Option<&str>,
    use_gamescope: bool,
) -> Vec<String> {
    let mut cmd = Vec::new();
    if use_gamescope {
        cmd.extend([
            "gamescope".to_string(),
            "-W".to_string(),
            "1920".to_string(),
            "-H".to_string(),
            "1080".to_string(),
            "-f".to_string(),
            "--".to_string(),
        ]);
    }
    if status.install_source == "flatpak"
        && let Some(fp) = &status.target
    {
        cmd.extend(["flatpak".to_string(), "run".to_string(), fp.clone()]);
    } else if let Some(bin) = &status.target {
        cmd.push(bin.clone());
    } else {
        cmd.push(status.id.clone());
    }
    match status.id.as_str() {
        "duckstation" | "pcsx2" => {
            cmd.push("-fullscreen".to_string());
            cmd.push("-batch".to_string());
            if status.id == "pcsx2"
                && let Some(mc) = ps2_memcard
                && !mc.trim().is_empty()
            {
                cmd.push("-cfg".to_string());
                cmd.push(format!("MemoryCards/Slot1_Filename={mc}"));
            }
            if !rom_path.trim().is_empty() {
                cmd.push(rom_path.to_string());
            }
        }
        "rpcs3" => {
            cmd.push("--no-gui".to_string());
            if !rom_path.trim().is_empty() {
                cmd.push(rom_path.to_string());
            }
        }
        "shadps4" => {
            if !rom_path.trim().is_empty() {
                cmd.push("-g".to_string());
                cmd.push(rom_path.to_string());
            }
        }
        "ppsspp" => {
            cmd.push("--fullscreen".to_string());
            if !rom_path.trim().is_empty() {
                cmd.push(rom_path.to_string());
            }
        }
        "dolphin" => {
            cmd.push("-b".to_string());
            if !rom_path.trim().is_empty() {
                cmd.push("-e".to_string());
                cmd.push(rom_path.to_string());
            }
        }
        "retroarch" => {
            cmd.push("--fullscreen".to_string());
            if !rom_path.trim().is_empty() {
                cmd.push(rom_path.to_string());
            }
        }
        _ => {
            if !rom_path.trim().is_empty() {
                cmd.push(rom_path.to_string());
            }
        }
    }
    cmd
}

/// Spawns an emulator fullscreen (wrapped in Gamescope when available), detached.
pub fn launch_rom_fullscreen(
    emu_id: &str,
    rom_path: &str,
    ps2_memcard: Option<&str>,
) -> Result<String, String> {
    let def = find_emulator_def(emu_id).ok_or_else(|| format!("Unknown emulator: {emu_id}"))?;
    let status = detect_emulator(def);
    if !status.installed {
        return Err(format!(
            "{} is not installed yet — click Install first",
            def.name
        ));
    }
    let has_gamescope = find_in_path("gamescope").is_some();
    let argv = build_launch_argv(&status, rom_path, ps2_memcard, has_gamescope);
    let Some((prog, args)) = argv.split_first() else {
        return Err("Empty launch argv".to_string());
    };
    Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", def.name))?;
    Ok(format!("Launched {} fullscreen", def.name))
}

/// Installs a Flatpak-backed emulator via `flatpak install --user`.
pub fn install_flatpak_emulator(
    app_id: &str,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(f32, String),
) -> Result<(), String> {
    if find_in_path("flatpak").is_none() {
        return Err("flatpak is not installed on this system".to_string());
    }
    let mut child = Command::new("flatpak")
        .args([
            "install",
            "--user",
            "-y",
            "--noninteractive",
            "flathub",
            app_id,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to invoke flatpak: {e}"))?;
    if let Some(stdout) = child.stdout.take() {
        let reader = BufReader::new(stdout);
        let mut frac = 0.1_f32;
        for line in reader.lines().map_while(Result::ok) {
            if cancel.is_cancelled() {
                let _ = child.kill();
                return Err("cancelled".to_string());
            }
            if let Some(tok) = line.split_whitespace().find(|t| t.ends_with('%'))
                && let Ok(pct) = tok.trim_end_matches('%').parse::<f32>()
            {
                frac = (pct / 100.0).clamp(0.0, 1.0);
            } else {
                frac = (frac + 0.04).min(0.95);
            }
            on_progress(frac, line.trim().chars().take(64).collect());
        }
    }
    let st = child
        .wait()
        .map_err(|e| format!("flatpak wait error: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("flatpak install exited with {st}"))
    }
}

/// Installs `shadPS4` Linux release directly from GitHub (`shadps4-emu/shadPS4`).
pub async fn install_github_emulator(
    client: &reqwest::Client,
    emu_id: &str,
    repo: &str,
    cancel: CancellationToken,
    mut on_progress: impl FnMut(f32, String),
) -> Result<(), String> {
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub release lookup failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", resp.status()));
    }
    let val: Value = resp
        .json()
        .await
        .map_err(|e| format!("Parse release JSON failed: {e}"))?;
    let assets = val["assets"]
        .as_array()
        .ok_or_else(|| "Release contains no downloadable assets".to_string())?;
    let asset = assets
        .iter()
        .find(|a| {
            a["name"].as_str().is_some_and(|n| {
                let low = n.to_ascii_lowercase();
                low.contains("linux")
                    && (low.ends_with(".appimage")
                        || low.ends_with(".zip")
                        || low.ends_with(".tar.gz"))
            })
        })
        .ok_or_else(|| "No Linux release asset found for shadPS4".to_string())?;
    let name = asset["name"].as_str().unwrap_or("shadps4-linux.zip");
    let dl_url = asset["browser_download_url"]
        .as_str()
        .ok_or_else(|| "Asset missing download URL".to_string())?;

    let dir = emulators_dir().join(emu_id);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| format!("Create emulator dir failed: {e}"))?;
    let dst = dir.join(name);
    let mut dl_resp = client
        .get(dl_url)
        .send()
        .await
        .map_err(|e| format!("Asset download failed: {e}"))?;
    if !dl_resp.status().is_success() {
        return Err(format!("Download returned HTTP {}", dl_resp.status()));
    }
    let total = dl_resp.content_length().unwrap_or(0);
    let mut done = 0u64;
    let mut file = tokio::fs::File::create(&dst)
        .await
        .map_err(|e| format!("Create asset file failed: {e}"))?;
    while let Some(chunk) = dl_resp
        .chunk()
        .await
        .map_err(|e| format!("Stream error: {e}"))?
    {
        if cancel.is_cancelled() {
            drop(file);
            let _ = tokio::fs::remove_file(&dst).await;
            return Err("cancelled".to_string());
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Write chunk failed: {e}"))?;
        done = done.saturating_add(chunk.len() as u64);
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.3
        };
        on_progress(
            frac,
            format!(
                "{:.1} / {:.1} MB",
                done as f64 / (1024.0 * 1024.0),
                total as f64 / (1024.0 * 1024.0)
            ),
        );
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    let low = name.to_ascii_lowercase();
    if low.ends_with(".appimage") {
        let mut perms = fs::metadata(&dst).map_err(|e| e.to_string())?.permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&dst, perms).map_err(|e| e.to_string())?;
    } else if low.ends_with(".zip") {
        let _ = Command::new("unzip")
            .args([
                "-o",
                &dst.display().to_string(),
                "-d",
                &dir.display().to_string(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = fs::remove_file(&dst);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_contains_all_seven_emulators_and_builds_fullscreen_argv() {
        assert_eq!(EMULATORS.len(), 7);
        for required in [
            "duckstation",
            "pcsx2",
            "rpcs3",
            "shadps4",
            "ppsspp",
            "dolphin",
            "retroarch",
        ] {
            assert!(find_emulator_def(required).is_some());
        }
        let pcsx2 = EmulatorStatus {
            id: "pcsx2".into(),
            name: "PCSX2".into(),
            systems_label: "PS2".into(),
            description: String::new(),
            installed: true,
            install_source: "flatpak".into(),
            target: Some("net.pcsx2.PCSX2".into()),
            flatpak_id: Some("net.pcsx2.PCSX2".into()),
            input_profile: "console-ps".into(),
        };
        let argv = build_launch_argv(&pcsx2, "/roms/sotc.iso", Some("slot1.ps2"), true);
        assert_eq!(argv[0], "gamescope");
        assert!(argv.contains(&"-fullscreen".to_string()));
        assert!(argv.contains(&"-batch".to_string()));
        assert!(argv.contains(&"MemoryCards/Slot1_Filename=slot1.ps2".to_string()));
    }
}
