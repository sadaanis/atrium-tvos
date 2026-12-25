//! Real process launcher & download/install runner (zero fake toasts!).
//!
//! Launches real Steam games (`steam steam://rungameid/<id>`), Flatpaks (`flatpak run <id>`),
//! Heroic/Epic titles, Quick Apps (`Jellyfin`, `Moonfin`, `Steam -gamepadui`, `Epic`), and
//! real background installs (`flatpak install --user -y --noninteractive flathub <id>`,
//! `steam://install/<appid>`) streaming progress straight into `Downloads & Storage`.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;

use crate::library_scanner::{InstalledItem, SourceKind};
use crate::store_api::StoreEntry;

/// Progress event streamed from real background installs.
#[derive(Debug, Clone)]
pub enum InstallProgressEvent {
    Started {
        id: String,
        title: String,
        source: SourceKind,
        cover_key: Option<String>,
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

/// Launches a real installed game or Flatpak application.
pub fn launch_installed_item(item: &InstalledItem) -> Result<String, String> {
    if let Some(cmd_vec) = &item.exec_cmd
        && let Some((prog, args)) = cmd_vec.split_first()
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
    if let Some(appid) = item.steam_appid {
        Command::new("steam")
            .arg(format!("steam://rungameid/{appid}"))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Steam launch failed: {e}"))?;
        return Ok(format!("Launched {}", item.title));
    }
    if let Some(fp_id) = &item.flatpak_id {
        Command::new("flatpak")
            .args(["run", fp_id])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Flatpak launch failed: {e}"))?;
        return Ok(format!("Launched {}", item.title));
    }
    Err(format!("No launcher configured for {}", item.title))
}

fn try_spawn_any(candidates: &[(&str, &[&str])]) -> Result<String, String> {
    for (bin, args) in candidates {
        if Command::new(bin)
            .args(*args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(format!("Launched {bin}"));
        }
    }
    Err("No matching application installed".to_string())
}

/// Launches a Home Quick App tile directly (`jellyfin`, `moonfin`, `steam`, `epic`).
pub fn launch_quick_app(id: &str) -> Result<String, String> {
    match id {
        "jellyfin" => try_spawn_any(&[
            ("jellyfinmediaplayer", &[]),
            (
                "flatpak",
                &["run", "com.github.iwalton3.jellyfin-media-player"],
            ),
            ("flatpak", &["run", "cafe.avery.Delfin"]),
        ]),
        "moonfin" => try_spawn_any(&[("flatpak", &["run", "io.moonfin.Moonfin"])]),
        "steam" => try_spawn_any(&[
            ("steam", &["-gamepadui"]),
            (
                "flatpak",
                &["run", "com.valvesoftware.Steam", "-gamepadui"],
            ),
        ]),
        "epic" => try_spawn_any(&[
            ("heroic", &[]),
            ("flatpak", &["run", "com.heroicgameslauncher.hgl"]),
            ("atrium-epic-checkout", &[]),
        ]),
        other => Err(format!("Unknown quick app: {other}")),
    }
}

/// Enqueues a real install task on a background thread and streams live progress updates.
pub fn spawn_real_install(entry: StoreEntry, tx: Sender<InstallProgressEvent>) {
    std::thread::spawn(move || {
        let _ = tx.send(InstallProgressEvent::Started {
            id: entry.id.clone(),
            title: entry.title.clone(),
            source: entry.source,
            cover_key: entry.cover_key.clone(),
        });

        match entry.source {
            SourceKind::Flathub => {
                let Some(app_id) = entry.flatpak_id.clone() else {
                    let _ = tx.send(InstallProgressEvent::Finished {
                        id: entry.id,
                        title: entry.title,
                        ok: false,
                        message: "Missing Flatpak app ID".into(),
                    });
                    return;
                };
                let _ = tx.send(InstallProgressEvent::Update {
                    id: entry.id.clone(),
                    progress: 0.08,
                    status_label: "Resolving Flathub…".into(),
                    speed_eta: format!("flatpak install --user {app_id}"),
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
                            pct = (pct + 0.04).min(0.95);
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
                        let _ = tx.send(InstallProgressEvent::Update {
                            id: entry.id.clone(),
                            progress: 1.0,
                            status_label: "Installed".into(),
                            speed_eta: "Complete".into(),
                        });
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
            }
            SourceKind::Steam => {
                if let Some(appid) = entry.steam_appid {
                    let res = Command::new("steam")
                        .arg(format!("steam://install/{appid}"))
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn();
                    match res {
                        Ok(_) => {
                            let _ = tx.send(InstallProgressEvent::Update {
                                id: entry.id.clone(),
                                progress: 0.25,
                                status_label: "Sent to Steam".into(),
                                speed_eta: format!("steam://install/{appid}"),
                            });
                            let _ = tx.send(InstallProgressEvent::Finished {
                                id: entry.id,
                                title: entry.title,
                                ok: true,
                                message: "Opened install dialog in Steam".into(),
                            });
                        }
                        Err(e) => {
                            let _ = tx.send(InstallProgressEvent::Finished {
                                id: entry.id,
                                title: entry.title,
                                ok: false,
                                message: format!("Steam not available: {e}"),
                            });
                        }
                    }
                }
            }
            SourceKind::Epic | SourceKind::OpenSource | SourceKind::Hydra => {
                let res = try_spawn_any(&[
                    ("heroic", &[]),
                    ("flatpak", &["run", "com.heroicgameslauncher.hgl"]),
                    ("atrium-epic-checkout", &[]),
                ]);
                match res {
                    Ok(msg) => {
                        let _ = tx.send(InstallProgressEvent::Finished {
                            id: entry.id,
                            title: entry.title,
                            ok: true,
                            message: msg,
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(InstallProgressEvent::Finished {
                            id: entry.id,
                            title: entry.title,
                            ok: false,
                            message: e,
                        });
                    }
                }
            }
        }
    });
}

fn extract_percent(line: &str) -> Option<f32> {
    let idx = line.find('%')?;
    let start = line[..idx]
        .rfind(|c: char| !c.is_ascii_digit() && c != '.')
        .map_or(0, |i| i + 1);
    let num: f32 = line[start..idx].trim().parse().ok()?;
    Some((num / 100.0).clamp(0.0, 1.0))
}

/// Applies real PipeWire / PulseAudio sink volume (`wpctl` or `pactl`).
pub fn set_system_volume(volume_pct: u8) {
    let pct = volume_pct.min(100);
    let frac = format!("{:.2}", f32::from(pct) / 100.0);
    if Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &frac])
        .status()
        .is_err()
    {
        let _ = Command::new("pactl")
            .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{pct}%")])
            .status();
    }
}

/// Switches the real default audio sink via `pactl set-default-sink`.
pub fn set_default_audio_sink(sink_name: &str) {
    let _ = Command::new("pactl")
        .args(["set-default-sink", sink_name])
        .status();
}
