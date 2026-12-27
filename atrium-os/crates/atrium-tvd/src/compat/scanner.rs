//! Fast bounded-depth local Drive Scanner & mount-point discovery.
//!
//! Discovers:
//! - Steam libraries (`steamapps/appmanifest_*.acf`)
//! - Epic Games installs (`.egstore/*.item` / `*.mancpn`)
//! - Standalone Windows PC games (filtering installers/redistributables)

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Candidate root directory presented in `Library -> Scan Drives`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanRoot {
    pub label: String,
    pub path: String,
}

/// Discovered game entry returned by `ScanDriveJson`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredGame {
    pub id: String,
    pub source: String,
    pub external_id: String,
    pub title: String,
    pub install_path: String,
    pub executable: Option<String>,
}

const SKIP_DIRS: &[&str] = &[
    "windows",
    "system32",
    "syswow64",
    "node_modules",
    "shadercache",
    "compatdata",
    "downloading",
    "temp",
    "tmp",
    "__pycache__",
    ".git",
    "steamapps/workshop",
];

const IGNORE_EXE_TOKENS: &[&str] = &[
    "unins",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "ue4prereq",
    "ueprereq",
    "redist",
    "setup",
    "installer",
    "crashreport",
    "crashhandler",
    "easyanticheat_setup",
    "battleye",
    "unitycrashhandler",
    "dotnet",
];

/// Enumerates sensible scan roots on the host (`~/Games`, `~/Downloads`, Steam dirs, `/mnt/*`, `/run/media/*/*`).
#[must_use]
pub fn list_scan_roots() -> Vec<ScanRoot> {
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    let mut push_root = |label: String, path: PathBuf| {
        if path.is_dir() {
            let s = path.display().to_string();
            if seen.insert(s.clone()) {
                roots.push(ScanRoot { label, path: s });
            }
        }
    };

    if let Ok(home) = std::env::var("HOME") {
        let h = PathBuf::from(&home);
        push_root("Games (Home)".to_string(), h.join("Games"));
        push_root("Downloads".to_string(), h.join("Downloads"));
        push_root(
            "Steam Library".to_string(),
            h.join(".local/share/Steam/steamapps"),
        );
    }

    for base in [PathBuf::from("/mnt"), PathBuf::from("/run/media")] {
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            if base == Path::new("/run/media") {
                if let Ok(sub) = fs::read_dir(&p) {
                    for s in sub.flatten() {
                        let sp = s.path();
                        if sp.is_dir() {
                            let label = s.file_name().to_string_lossy().to_string();
                            push_root(label, sp);
                        }
                    }
                }
            } else {
                let label = entry.file_name().to_string_lossy().to_string();
                push_root(label, p);
            }
        }
    }
    roots
}

fn parse_vdf_kv(raw: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix(&needle) {
            let parts: Vec<&str> = rest.split('"').collect();
            if parts.len() >= 2 {
                return Some(parts[1].to_string());
            }
        }
    }
    None
}

fn is_ignored_exe(name_low: &str) -> bool {
    IGNORE_EXE_TOKENS.iter().any(|tok| name_low.contains(tok))
}

fn best_exe_in_dir(dir: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<(u64, PathBuf)> = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !name.ends_with(".exe") || is_ignored_exe(&name) {
            continue;
        }
        let size = fs::metadata(&p).map_or(0, |m| m.len());
        candidates.push((size, p));
    }
    candidates.sort_by_key(|c| std::cmp::Reverse(c.0));
    candidates.into_iter().next().map(|(_, p)| p)
}

fn parse_epic_egstore(egstore_dir: &Path, install_dir: &Path) -> Option<DiscoveredGame> {
    let entries = fs::read_dir(egstore_dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !(name.ends_with(".item") || name.ends_with(".mancpn")) {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&p) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        let app_name = val["AppName"]
            .as_str()
            .or_else(|| val["app_name"].as_str())?;
        let title = val["DisplayName"]
            .as_str()
            .or_else(|| install_dir.file_name().and_then(|n| n.to_str()))
            .unwrap_or(app_name)
            .to_string();
        let executable = val["LaunchExecutable"]
            .as_str()
            .map(|e| install_dir.join(e.replace('\\', "/")).display().to_string())
            .or_else(|| best_exe_in_dir(install_dir).map(|p| p.display().to_string()));
        return Some(DiscoveredGame {
            id: format!("epic:{app_name}"),
            source: "epic".to_string(),
            external_id: app_name.to_string(),
            title,
            install_path: install_dir.display().to_string(),
            executable,
        });
    }
    None
}

/// Scans `root` recursively (max depth 4) for Steam, Epic, and standalone PC game folders.
#[must_use]
pub fn scan_directory_for_games(root: &Path) -> Vec<DiscoveredGame> {
    let mut results = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut claimed_dirs = HashSet::new();
    scan_walk(root, 4, &mut results, &mut seen_ids, &mut claimed_dirs);
    results
}

fn scan_walk(
    dir: &Path,
    depth: usize,
    out: &mut Vec<DiscoveredGame>,
    seen_ids: &mut HashSet<String>,
    claimed_dirs: &mut HashSet<PathBuf>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    // 1. Check for Epic `.egstore` marker directly in `dir`.
    let egstore = dir.join(".egstore");
    if egstore.is_dir()
        && let Some(epic) = parse_epic_egstore(&egstore, dir)
        && seen_ids.insert(epic.id.clone())
    {
        claimed_dirs.insert(dir.to_path_buf());
        out.push(epic);
        return;
    }

    let mut subdirs = Vec::new();
    let mut steam_acfs = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        let fname = entry.file_name().to_string_lossy().to_string();
        let fname_low = fname.to_ascii_lowercase();
        if p.is_file() && fname_low.starts_with("appmanifest_") && fname_low.ends_with(".acf") {
            steam_acfs.push(p);
            continue;
        }
        if p.is_dir() && !fname.starts_with('.') && !SKIP_DIRS.contains(&fname_low.as_str()) {
            subdirs.push(p);
        }
    }

    // 2. Parse Steam manifests inside this `steamapps/` directory.
    if !steam_acfs.is_empty() {
        for acf in steam_acfs {
            let Ok(raw) = fs::read_to_string(&acf) else {
                continue;
            };
            let Some(appid_str) = parse_vdf_kv(&raw, "appid") else {
                continue;
            };
            let Some(title) = parse_vdf_kv(&raw, "name") else {
                continue;
            };
            let title_low = title.to_ascii_lowercase();
            if title_low.starts_with("proton ")
                || title_low.contains("steam linux runtime")
                || title_low.contains("steamworks common redistributables")
            {
                continue;
            }
            let installdir = parse_vdf_kv(&raw, "installdir").unwrap_or_default();
            let game_dir = dir.join("common").join(&installdir);
            let id = format!("steam:{appid_str}");
            if seen_ids.insert(id.clone()) {
                claimed_dirs.insert(game_dir.clone());
                out.push(DiscoveredGame {
                    id,
                    source: "steam".to_string(),
                    external_id: appid_str,
                    title,
                    install_path: game_dir.display().to_string(),
                    executable: None,
                });
            }
        }
        return;
    }

    // 3. Recurse into subdirectories (bounded depth).
    if depth > 0 {
        for sub in subdirs {
            if !claimed_dirs.contains(&sub) {
                scan_walk(&sub, depth - 1, out, seen_ids, claimed_dirs);
            }
        }
    }

    // 4. If unclaimed and directly holds a game executable (and not inside Steam `common/`),
    //    surface it as a standalone PC game candidate.
    if !claimed_dirs.contains(dir)
        && let Some(exe) = best_exe_in_dir(dir)
        && let Some(title) = dir.file_name().and_then(|n| n.to_str())
    {
        let slug: String = title
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let id = format!("hydra:{slug}");
        if seen_ids.insert(id.clone()) {
            out.push(DiscoveredGame {
                id,
                source: "hydra".to_string(),
                external_id: slug,
                title: title.to_string(),
                install_path: dir.display().to_string(),
                executable: Some(exe.display().to_string()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_steam_epic_and_standalone_games_skipping_installers() -> Result<(), String> {
        let root = std::env::temp_dir().join(format!("atrium-scan-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);

        // Mock Steam library
        let steamapps = root.join("SteamLib/steamapps");
        fs::create_dir_all(steamapps.join("common/CoolGame")).map_err(|e| e.to_string())?;
        fs::write(
            steamapps.join("appmanifest_12345.acf"),
            "\"AppState\"\n{\n\"appid\" \"12345\"\n\"name\" \"Cool Game\"\n\"installdir\" \"CoolGame\"\n}\n",
        )
        .map_err(|e| e.to_string())?;

        // Mock Epic install
        let epic_dir = root.join("EpicGame/.egstore");
        fs::create_dir_all(&epic_dir).map_err(|e| e.to_string())?;
        fs::write(
            epic_dir.join("abc.item"),
            r#"{"AppName":"Sugar","DisplayName":"Rocket League","LaunchExecutable":"RL.exe"}"#,
        )
        .map_err(|e| e.to_string())?;

        // Mock Standalone PC game (plus unins000.exe ignored)
        let solo = root.join("SoloRPG");
        fs::create_dir_all(&solo).map_err(|e| e.to_string())?;
        fs::write(solo.join("unins000.exe"), vec![0u8; 4096]).map_err(|e| e.to_string())?;
        fs::write(solo.join("SoloRPG.exe"), vec![0u8; 1024]).map_err(|e| e.to_string())?;

        let found = scan_directory_for_games(&root);
        let _ = fs::remove_dir_all(&root);

        assert!(
            found
                .iter()
                .any(|g| g.id == "steam:12345" && g.title == "Cool Game")
        );
        assert!(
            found
                .iter()
                .any(|g| g.id == "epic:Sugar" && g.title == "Rocket League")
        );
        let solo_hit = found
            .iter()
            .find(|g| g.title == "SoloRPG")
            .ok_or_else(|| "standalone game missing".to_string())?;
        assert!(
            solo_hit
                .executable
                .as_deref()
                .is_some_and(|e| e.ends_with("SoloRPG.exe"))
        );
        Ok(())
    }
}
