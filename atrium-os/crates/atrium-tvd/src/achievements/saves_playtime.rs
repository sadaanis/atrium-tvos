//! Modular save-file inspection and active session playtime tracking.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use atrium_db::AtriumDb;
use serde::{Deserialize, Serialize};

/// Per-directory save-file summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveLocationInfo {
    pub label: String,
    pub path: String,
    pub file_count: u32,
    pub total_bytes: u64,
    pub latest_modified_unix: Option<i64>,
}

/// Complete save & playtime telemetry for a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveStatsReport {
    pub game_key: String,
    pub playtime_secs: i64,
    pub last_played_unix: Option<i64>,
    pub save_file_count: u32,
    pub total_save_bytes: u64,
    pub latest_save_unix: Option<i64>,
    pub save_locations: Vec<SaveLocationInfo>,
}

/// Currently tracked active game process for automatic playtime flushing.
#[derive(Debug, Clone)]
pub struct ActivePlaySession {
    pub game_key: String,
    pub title: String,
    pub source: String,
    pub pid: u32,
    pub started_unix: i64,
}

fn dir_stats_bounded(
    dir: &Path,
    max_depth: usize,
    files: &mut u32,
    bytes: &mut u64,
    latest: &mut Option<i64>,
) {
    if max_depth == 0 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            dir_stats_bounded(&path, max_depth - 1, files, bytes, latest);
        } else if ft.is_file()
            && let Ok(meta) = entry.metadata()
        {
            *files = files.saturating_add(1);
            *bytes = bytes.saturating_add(meta.len());
            if let Ok(mtime) = meta.modified()
                && let Ok(dur) = mtime.duration_since(UNIX_EPOCH)
            {
                let ts = i64::try_from(dur.as_secs()).unwrap_or(0);
                *latest = Some(latest.map_or(ts, |prev| prev.max(ts)));
            }
        }
    }
}

/// Inspects real save directories for a game key without following symlinks.
#[must_use]
pub fn inspect_game_saves(
    db: Option<&AtriumDb>,
    game_key: &str,
    _install_path: &str,
    prefix_path: &str,
) -> SaveStatsReport {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let mut candidates: Vec<(String, PathBuf)> = Vec::new();

    if let Some(appid) = game_key.strip_prefix("steam:") {
        candidates.push((
            "Steam Compatdata".to_string(),
            home.join(format!(
                ".local/share/Steam/steamapps/compatdata/{appid}/pfx/drive_c/users/steamuser"
            )),
        ));
        let ud = home.join(".local/share/Steam/userdata");
        if let Ok(rd) = fs::read_dir(&ud) {
            for e in rd.flatten() {
                let p = e.path().join(appid);
                if p.is_dir() {
                    candidates.push(("Steam Cloud Saves".to_string(), p));
                }
            }
        }
    } else if game_key.starts_with("epic:") {
        let slug = game_key.trim_start_matches("epic:");
        candidates.push((
            "UMU Prefix Saves".to_string(),
            home.join(format!(".local/share/atrium/prefixes/{slug}/drive_c/users")),
        ));
    } else if game_key.starts_with("rom:") {
        candidates.push((
            "PCSX2 Memory Cards".to_string(),
            home.join(".config/PCSX2/memcards"),
        ));
        candidates.push((
            "RPCS3 Savedata".to_string(),
            home.join(".config/rpcs3/dev_hdd0/home/00000001/savedata"),
        ));
        candidates.push((
            "RetroArch Saves".to_string(),
            home.join(".config/retroarch/saves"),
        ));
        candidates.push((
            "PPSSPP Savedata".to_string(),
            home.join(".config/ppsspp/PSP/SAVEDATA"),
        ));
        candidates.push((
            "Dolphin Saves".to_string(),
            home.join(".local/share/dolphin-emu/GC"),
        ));
    }

    if !prefix_path.trim().is_empty() {
        let p = PathBuf::from(prefix_path.trim());
        candidates.push(("Custom Prefix".to_string(), p));
    }

    let mut save_locations = Vec::new();
    let mut total_files = 0u32;
    let mut total_bytes = 0u64;
    let mut latest_all: Option<i64> = None;

    for (label, path) in candidates {
        if !path.is_dir() {
            continue;
        }
        let mut fc = 0u32;
        let mut bc = 0u64;
        let mut lt: Option<i64> = None;
        dir_stats_bounded(&path, 5, &mut fc, &mut bc, &mut lt);
        if fc > 0 {
            total_files = total_files.saturating_add(fc);
            total_bytes = total_bytes.saturating_add(bc);
            if let Some(t) = lt {
                latest_all = Some(latest_all.map_or(t, |prev| prev.max(t)));
            }
            save_locations.push(SaveLocationInfo {
                label,
                path: path.display().to_string(),
                file_count: fc,
                total_bytes: bc,
                latest_modified_unix: lt,
            });
        }
    }

    let (playtime_secs, last_played_unix) = db
        .and_then(|s| s.get_game_playtime(game_key).ok().flatten())
        .unwrap_or((0, None));

    SaveStatsReport {
        game_key: game_key.to_string(),
        playtime_secs,
        last_played_unix,
        save_file_count: total_files,
        total_save_bytes: total_bytes,
        latest_save_unix: latest_all,
        save_locations,
    }
}

/// Checks if a process ID is currently alive on Linux via `/proc/<pid>`.
#[must_use]
pub fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Spawns a background monitor that waits for `pid` to exit and flushes session playtime to `atrium.db`.
pub fn spawn_session_monitor(
    db: Option<AtriumDb>,
    active: Arc<Mutex<Option<ActivePlaySession>>>,
    session: ActivePlaySession,
) {
    tokio::spawn(async move {
        let target_pid = session.pid;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            if !is_pid_alive(target_pid) {
                break;
            }
            let still_same = active
                .lock()
                .ok()
                .and_then(|g| g.as_ref().map(|s| s.pid == target_pid))
                .unwrap_or(false);
            if !still_same {
                return;
            }
        }
        let finished = active.lock().ok().and_then(|mut g| {
            if g.as_ref().is_some_and(|s| s.pid == target_pid) {
                g.take()
            } else {
                None
            }
        });
        if let Some(s) = finished {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(s.started_unix, |d| {
                    i64::try_from(d.as_secs()).unwrap_or(s.started_unix)
                });
            let delta = (now - s.started_unix).max(0);
            if let Some(store) = db {
                let ext = s
                    .game_key
                    .split_once(':')
                    .map_or(s.game_key.as_str(), |(_, r)| r);
                let _ =
                    store.record_playtime_delta(&s.game_key, &s.title, &s.source, ext, delta, now);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inspects_temp_save_prefix() {
        let root = std::env::temp_dir().join(format!("atrium-saves-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let sub = root.join("slot1");
        assert!(fs::create_dir_all(&sub).is_ok());
        assert!(fs::write(sub.join("save.dat"), vec![1u8; 512]).is_ok());
        let rep = inspect_game_saves(None, "custom:test", "", &root.display().to_string());
        assert_eq!(rep.save_file_count, 1);
        assert_eq!(rep.total_save_bytes, 512);
        assert_eq!(rep.save_locations.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}
