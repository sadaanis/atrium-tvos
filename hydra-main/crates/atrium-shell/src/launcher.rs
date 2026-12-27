//! Real process launcher, Big Picture Steam routing, and honest download/install runner.
//!
//! Fixes:
//! - Verifies binaries (`$PATH`) and Flatpaks (`flatpak info <id>`) BEFORE spawning so we never
//!   lie `"Launched flatpak"` on missing apps.
//! - Steam launches always pass `-gamepadui -tenfoot` to stay in 10-foot Big Picture mode.
//! - NEVER emits fake `"Complete"` rows for external Steam/Epic handoffs: returns
//!   `InstallDispatch::ExternalHandoff(message)` instead.
//! - `scan_active_steam_downloads()` reads real Steam `appmanifest_*.acf` `BytesDownloaded` /
//!   `BytesToDownload` so `Downloads & Storage` only shows genuine active transfers.

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use crate::library_scanner::{self, InstalledItem, SourceKind};
use crate::store_api::StoreEntry;

/// Real download progress snapshot parsed from host tools (Flatpak / Steam manifests).
#[derive(Debug, Clone)]
pub struct ActiveSteamDownload {
    pub id: String,
    pub title: String,
    pub appid: u32,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub progress: f32,
    pub is_runtime: bool,
}

/// Outcome of requesting an install from the Storefront.
#[derive(Debug, Clone)]
pub enum InstallDispatch {
    /// Background transaction with a real progress stream (`libflatpak` / `flatpak install`).
    Streaming,
    /// Handed off to an external storefront client (Steam Big Picture) — NO fake row!
    ExternalHandoff(String),
    /// Cannot start install because the required launcher/runtime is missing.
    Unavailable(String),
}

/// Progress event streamed from real background installs.
#[derive(Debug, Clone)]
pub enum InstallProgressEvent {
    Started {
        id: String,
        title: String,
        source: SourceKind,
        cover_key: Option<String>,
        is_app_icon: bool,
    },
    Update {
        id: String,
        progress: f32,
        status_label: String,
        speed_eta: String,
    },
    Finished {
        id: String,
        title: String,
        ok: bool,
        message: String,
    },
}

/// Returns `true` if `bin` exists as an executable file on `$PATH`.
#[must_use]
pub fn is_binary_in_path(bin: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| {
        let candidate = dir.join(bin);
        fs::metadata(&candidate).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
    })
}

/// Returns `true` if Flatpak `app_id` is genuinely installed (system or user).
#[must_use]
pub fn is_flatpak_installed(app_id: &str) -> bool {
    if !is_binary_in_path("flatpak") {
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

fn try_spawn_verified(candidates: &[(&str, &[&str], &str)]) -> Result<String, String> {
    for (bin, args, friendly) in candidates {
        let available = if *bin == "flatpak" {
            args.len() >= 2 && args[0] == "run" && is_flatpak_installed(args[1])
        } else {
            is_binary_in_path(bin)
        };
        if !available {
            continue;
        }
        if Command::new(bin)
            .args(*args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(format!("Launched {friendly}"));
        }
    }
    Err("Not installed".to_string())
}

/// Launches a real installed game or Flatpak application (Steam stays in Big Picture mode).
pub fn launch_installed_item(item: &InstalledItem) -> Result<String, String> {
    if let Some(appid) = item.steam_appid {
        if is_binary_in_path("steam") {
            Command::new("steam")
                .args([
                    "-gamepadui",
                    "-tenfoot",
                    &format!("steam://rungameid/{appid}"),
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Steam Big Picture launch failed: {e}"))?;
            return Ok(format!("Launching {} in Steam Big Picture", item.title));
        }
        if is_flatpak_installed("com.valvesoftware.Steam") {
            Command::new("flatpak")
                .args([
                    "run",
                    "com.valvesoftware.Steam",
                    "-gamepadui",
                    "-tenfoot",
                    &format!("steam://rungameid/{appid}"),
                ])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|e| format!("Flatpak Steam launch failed: {e}"))?;
            return Ok(format!("Launching {} in Steam Big Picture", item.title));
        }
        return Err("Steam is not installed".to_string());
    }

    if let Some(fp_id) = &item.flatpak_id {
        if !is_flatpak_installed(fp_id) {
            return Err(format!("{} is not installed", item.title));
        }
        Command::new("flatpak")
            .args(["run", fp_id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", item.title))?;
        return Ok(format!("Launched {}", item.title));
    }

    if item.source == SourceKind::Epic
        && let Some(app_name) = item.epic_app_name.as_deref()
    {
        return call_tvd_compat_launch_epic(app_name, &item.title);
    }

    if let Some(exe) = item.executable_path.as_deref()
        && exe
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("exe"))
    {
        let payload = serde_json::json!({
            "game_key": item.id,
            "title": item.title,
            "executable": exe.display().to_string(),
            "working_dir": item.install_dir.as_ref().map(|p| p.display().to_string()),
            "store": if item.source == SourceKind::Epic { "egs" } else { "none" },
            "external_id": item.epic_app_name.clone().unwrap_or_else(|| item.id.clone()),
        })
        .to_string();
        return call_tvd_compat_launch_umu(&payload);
    }

    if let Some(cmd_vec) = &item.exec_cmd
        && let Some((prog, args)) = cmd_vec.split_first()
        && is_binary_in_path(prog)
    {
        Command::new(prog)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Failed to launch {}: {e}", item.title))?;
        return Ok(format!("Launched {}", item.title));
    }

    Err(format!("No launcher installed for {}", item.title))
}

fn call_tvd_compat_launch_epic(app_name: &str, title: &str) -> Result<String, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("runtime error: {e}"))?;
    rt.block_on(async {
        let client = crate::tvd_client::TvdClient::connect()
            .await
            .ok_or_else(|| "atrium-tvd daemon is not connected".to_string())?;
        client.launch_epic_game(app_name, title).await
    })
}

fn call_tvd_compat_launch_umu(payload_json: &str) -> Result<String, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("runtime error: {e}"))?;
    rt.block_on(async {
        let client = crate::tvd_client::TvdClient::connect()
            .await
            .ok_or_else(|| "atrium-tvd daemon is not connected".to_string())?;
        client.launch_with_umu(payload_json).await
    })
}

/// Launches a Home Quick App tile directly (`moonfin`, `steam`, `epic`).
pub fn launch_quick_app(id: &str) -> Result<String, String> {
    match id {
        "moonfin" => try_spawn_verified(&[("flatpak", &["run", "io.moonfin.Moonfin"], "Moonfin")])
            .map_err(|_| "Moonfin is not installed — install from Store → Apps".to_string()),
        "steam" => try_spawn_verified(&[
            ("steam", &["-gamepadui", "-tenfoot"], "Steam Big Picture"),
            (
                "flatpak",
                &["run", "com.valvesoftware.Steam", "-gamepadui", "-tenfoot"],
                "Steam Big Picture",
            ),
        ])
        .map_err(|_| "Steam is not installed — install from Store → Apps".to_string()),
        "epic" => Ok("OPEN_EPIC_NATIVE".to_string()),
        other => Err(format!("Unknown quick app: {other}")),
    }
}

/// Starts a real Flathub streaming install OR honestly hands off Steam/Epic to their native UI.
/// NEVER creates fake `"Complete"` download records.
pub fn dispatch_store_install(
    entry: StoreEntry,
    tx: Sender<InstallProgressEvent>,
) -> InstallDispatch {
    match entry.source {
        SourceKind::Flathub => {
            let Some(app_id) = entry.flatpak_id.clone() else {
                return InstallDispatch::Unavailable("Missing Flatpak app ID".into());
            };
            if !is_binary_in_path("flatpak") {
                return InstallDispatch::Unavailable(
                    "flatpak is not installed on this system".into(),
                );
            }
            std::thread::spawn(move || {
                let _ = tx.send(InstallProgressEvent::Started {
                    id: entry.id.clone(),
                    title: entry.title.clone(),
                    source: entry.source,
                    cover_key: entry.cover_key.clone(),
                    is_app_icon: true,
                });
                let _ = tx.send(InstallProgressEvent::Update {
                    id: entry.id.clone(),
                    progress: 0.08,
                    status_label: "Resolving Flathub…".into(),
                    speed_eta: app_id.clone(),
                });
                let mut child = match Command::new("flatpak")
                    .args([
                        "install",
                        "--user",
                        "-y",
                        "--noninteractive",
                        "flathub",
                        &app_id,
                    ])
                    .stdout(Stdio::piped())
                    .stderr(Stdio::piped())
                    .spawn()
                {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = tx.send(InstallProgressEvent::Finished {
                            id: entry.id,
                            title: entry.title,
                            ok: false,
                            message: format!("flatpak failed to start: {e}"),
                        });
                        return;
                    }
                };
                if let Some(stdout) = child.stdout.take() {
                    let reader = BufReader::new(stdout);
                    let mut pct = 0.12_f32;
                    for line in reader.lines().map_while(Result::ok) {
                        if let Some(parsed) = extract_percent(&line) {
                            pct = parsed;
                        } else {
                            pct = (pct + 0.03).min(0.95);
                        }
                        let _ = tx.send(InstallProgressEvent::Update {
                            id: entry.id.clone(),
                            progress: pct,
                            status_label: "Installing".into(),
                            speed_eta: line.trim().chars().take(64).collect(),
                        });
                    }
                }
                match child.wait() {
                    Ok(st) if st.success() => {
                        let _ = tx.send(InstallProgressEvent::Finished {
                            id: entry.id,
                            title: entry.title,
                            ok: true,
                            message: "Installed from Flathub".into(),
                        });
                    }
                    Ok(st) => {
                        let _ = tx.send(InstallProgressEvent::Finished {
                            id: entry.id,
                            title: entry.title,
                            ok: false,
                            message: format!("flatpak exited with {st}"),
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(InstallProgressEvent::Finished {
                            id: entry.id,
                            title: entry.title,
                            ok: false,
                            message: format!("flatpak wait failed: {e}"),
                        });
                    }
                }
            });
            InstallDispatch::Streaming
        }
        SourceKind::Steam | SourceKind::Hydra => {
            if let Some(appid) = entry.steam_appid {
                let uri = format!("steam://install/{appid}");
                if is_binary_in_path("steam") {
                    match Command::new("steam")
                        .args(["-gamepadui", "-tenfoot", &uri])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        Ok(_) => {
                            return InstallDispatch::ExternalHandoff(format!(
                                "Opened {} in Steam Big Picture",
                                entry.title
                            ));
                        }
                        Err(e) => {
                            return InstallDispatch::Unavailable(format!(
                                "Steam launch failed: {e}"
                            ));
                        }
                    }
                }
                if is_flatpak_installed("com.valvesoftware.Steam") {
                    match Command::new("flatpak")
                        .args([
                            "run",
                            "com.valvesoftware.Steam",
                            "-gamepadui",
                            "-tenfoot",
                            &uri,
                        ])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        Ok(_) => {
                            return InstallDispatch::ExternalHandoff(format!(
                                "Opened {} in Steam Big Picture",
                                entry.title
                            ));
                        }
                        Err(e) => {
                            return InstallDispatch::Unavailable(format!(
                                "Steam launch failed: {e}"
                            ));
                        }
                    }
                }
                return InstallDispatch::Unavailable(
                    "Steam is not installed — install Steam from Store → Apps".into(),
                );
            }
            InstallDispatch::Unavailable("No Steam App ID available for this title".into())
        }
        SourceKind::Epic => {
            if is_binary_in_path("atrium-epic-checkout")
                && Command::new("atrium-epic-checkout")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .is_ok()
            {
                return InstallDispatch::ExternalHandoff(format!(
                    "Opened {} in Epic Checkout",
                    entry.title
                ));
            }
            InstallDispatch::ExternalHandoff(
                "Sign in to Epic in Settings → Accounts to install owned games natively via Legendary".into(),
            )
        }
        SourceKind::OpenSource => {
            InstallDispatch::Unavailable("Open-source package source is not configured yet".into())
        }
    }
}

/// Polls genuine in-progress Steam downloads from `appmanifest_*.acf`.
#[must_use]
pub fn scan_active_steam_downloads() -> Vec<ActiveSteamDownload> {
    let Ok(home) = std::env::var("HOME") else {
        return Vec::new();
    };
    let dirs = library_scanner::steam_library_dirs(&PathBuf::from(home));
    let mut active = Vec::new();
    for apps_dir in dirs {
        let Ok(entries) = fs::read_dir(&apps_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if !fname.starts_with("appmanifest_") || !fname.ends_with(".acf") {
                continue;
            }
            let Ok(raw) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let total = library_scanner::parse_vdf_kv(&raw, "BytesToDownload")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            let done = library_scanner::parse_vdf_kv(&raw, "BytesDownloaded")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
            if total > 0 && done < total {
                let appid = library_scanner::parse_vdf_kv(&raw, "appid")
                    .and_then(|v| v.parse::<u32>().ok())
                    .unwrap_or(0);
                let title = library_scanner::parse_vdf_kv(&raw, "name")
                    .unwrap_or_else(|| format!("Steam App {appid}"));
                let progress = (done as f64 / total as f64).clamp(0.0, 1.0) as f32;
                let is_runtime = library_scanner::is_steam_runtime_or_tool(&title, appid);
                active.push(ActiveSteamDownload {
                    id: format!("steam:{appid}"),
                    title,
                    appid,
                    downloaded_bytes: done,
                    total_bytes: total,
                    progress,
                    is_runtime,
                });
            }
        }
    }
    active
}

fn extract_percent(line: &str) -> Option<f32> {
    let idx = line.find('%')?;
    let start = line[..idx]
        .rfind(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or(0, |i| i + 1);
    let num: f32 = line[start..idx].trim().parse().ok()?;
    Some((num / 100.0).clamp(0.0, 1.0))
}

/// Applies real PipeWire / PulseAudio sink volume (`wpctl` or `pactl`) off the UI thread.
pub fn set_system_volume(volume_pct: u8) {
    let pct = volume_pct.min(100);
    std::thread::spawn(move || {
        let frac = format!("{:.2}", f32::from(pct) / 100.0);
        if Command::new("wpctl")
            .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &frac])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_err()
        {
            let _ = Command::new("pactl")
                .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{pct}%")])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
}

/// Switches the real default audio sink via `pactl set-default-sink` off the UI thread.
pub fn set_default_audio_sink(sink_name: &str) {
    let name = sink_name.to_string();
    std::thread::spawn(move || {
        let _ = Command::new("pactl")
            .args(["set-default-sink", &name])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    });
}
