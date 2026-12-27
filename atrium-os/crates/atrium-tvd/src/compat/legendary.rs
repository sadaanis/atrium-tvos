//! Isolated per-user Legendary (Epic Games) integration for `atrium-tvd`.
//!
//! Every `legendary` invocation sets `LEGENDARY_CONFIG_PATH` to
//! `$XDG_CONFIG_HOME/atrium/legendary` (fallback `$HOME/.config/atrium/legendary`)
//! so multiple console user profiles stay completely isolated.

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

#[must_use]
pub const fn epic_oauth_login_url() -> &'static str {
    "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode"
}

/// Resolves the isolated per-user Legendary config directory.
#[must_use]
pub fn legendary_config_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("legendary");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config/atrium/legendary")
}

/// Resolves the managed venv root used when installing `legendary-gl` on demand.
#[must_use]
pub fn legendary_venv_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg)
            .join("atrium")
            .join("legendary")
            .join("venv");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/share/atrium/legendary/venv")
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
}

/// Finds `legendary` without modifying the system environment.
#[must_use]
pub fn find_legendary_bin() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("ATRIUM_LEGENDARY_BIN") {
        let p = PathBuf::from(explicit);
        if is_executable(&p) {
            return Some(p);
        }
    }
    let venv_bin = legendary_venv_dir().join("bin").join("legendary");
    if is_executable(&venv_bin) {
        return Some(venv_bin);
    }
    if let Some(home) = std::env::var_os("HOME") {
        let user_local = PathBuf::from(home).join(".local/bin/legendary");
        if is_executable(&user_local) {
            return Some(user_local);
        }
    }
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join("legendary");
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// Builds a `Command` pinned to this user's isolated `LEGENDARY_CONFIG_PATH`.
fn legendary_cmd(bin: &Path) -> Command {
    let cfg = legendary_config_dir();
    let _ = fs::create_dir_all(&cfg);
    let mut cmd = Command::new(bin);
    cmd.env("LEGENDARY_CONFIG_PATH", &cfg);
    cmd.env("PYTHONUNBUFFERED", "1");
    cmd
}

/// Accepts either a raw Epic authorization code or the pasted redirect JSON payload.
pub fn parse_auth_code(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Authorization code cannot be empty".to_string());
    }
    let code = if trimmed.starts_with('{') {
        let val: Value = serde_json::from_str(trimmed)
            .map_err(|e| format!("Invalid Epic redirect JSON: {e}"))?;
        val["authorizationCode"]
            .as_str()
            .map(str::trim)
            .ok_or_else(|| "JSON payload is missing `authorizationCode`".to_string())?
            .to_string()
    } else {
        trimmed.to_string()
    };
    if code.len() < 12 || code.len() > 512 {
        return Err("Authorization code length looks invalid".to_string());
    }
    if !code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err("Authorization code contains unexpected characters".to_string());
    }
    Ok(code)
}

/// Live Epic authentication & Legendary availability snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpicAuthStatus {
    pub legendary_installed: bool,
    pub legendary_path: Option<String>,
    pub config_dir: String,
    pub authenticated: bool,
    pub display_name: Option<String>,
    pub account_id: Option<String>,
    pub login_url: String,
}

/// Reads `user.json` directly so status polling never spawns a slow Python subprocess.
#[must_use]
pub fn get_auth_status() -> EpicAuthStatus {
    let cfg_dir = legendary_config_dir();
    let bin = find_legendary_bin();
    let user_file = cfg_dir.join("user.json");
    let (authenticated, display_name, account_id) = fs::read_to_string(&user_file)
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        .map_or((false, None, None), |v| {
            let disp = v["displayName"].as_str().map(ToString::to_string);
            let acct = v["account_id"].as_str().map(ToString::to_string);
            let has_tok = v["access_token"]
                .as_str()
                .is_some_and(|s| !s.trim().is_empty())
                || v["refresh_token"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty());
            (has_tok, disp, acct)
        });
    EpicAuthStatus {
        legendary_installed: bin.is_some(),
        legendary_path: bin.map(|p| p.display().to_string()),
        config_dir: cfg_dir.display().to_string(),
        authenticated,
        display_name,
        account_id,
        login_url: epic_oauth_login_url().to_string(),
    }
}

/// Installs `legendary-gl` into an isolated user venv without touching system Python.
pub fn install_legendary_venv() -> Result<PathBuf, String> {
    if let Some(existing) = find_legendary_bin() {
        return Ok(existing);
    }
    let venv = legendary_venv_dir();
    if let Some(parent) = venv.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create Legendary data directory: {e}"))?;
    }
    let st = Command::new("python3")
        .args(["-m", "venv", &venv.display().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .status()
        .map_err(|e| format!("Failed to run python3 -m venv: {e}"))?;
    if !st.success() {
        return Err("Could not create isolated Python venv for Legendary".to_string());
    }
    let pip = venv.join("bin").join("pip");
    let out = Command::new(&pip)
        .args(["install", "--upgrade", "--no-input", "legendary-gl"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to run pip install legendary-gl: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "pip install legendary-gl failed: {}",
            stderr.trim().chars().take(240).collect::<String>()
        ));
    }
    let bin = venv.join("bin").join("legendary");
    if is_executable(&bin) {
        Ok(bin)
    } else {
        Err("legendary binary missing after venv installation".to_string())
    }
}

/// Authenticates the isolated Legendary config using an Epic authorization code.
pub fn authenticate_with_code(raw_code: &str) -> Result<EpicAuthStatus, String> {
    let code = parse_auth_code(raw_code)?;
    let bin = find_legendary_bin().ok_or_else(|| {
        "Legendary CLI is not installed yet — click Install Legendary".to_string()
    })?;
    let out = legendary_cmd(&bin)
        .args(["auth", "--code", &code])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to execute legendary auth: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        let msg = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(format!(
            "Epic authentication failed: {}",
            msg.chars().take(220).collect::<String>()
        ));
    }
    let status = get_auth_status();
    if !status.authenticated {
        return Err("Epic sign-in completed without storing a session token".to_string());
    }
    Ok(status)
}

/// Clears the isolated Legendary session (`user.json`).
pub fn sign_out() -> Result<(), String> {
    if let Some(bin) = find_legendary_bin() {
        let _ = legendary_cmd(&bin)
            .args(["auth", "--delete"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let user_file = legendary_config_dir().join("user.json");
    if user_file.is_file() {
        let _ = fs::remove_file(&user_file);
    }
    Ok(())
}

/// Serializable Epic library item returned by `SyncEpicLibraryJson`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpicGameInfo {
    pub app_name: String,
    pub title: String,
    pub installed: bool,
    pub install_path: Option<String>,
    pub install_size: u64,
    pub version: Option<String>,
    pub update_available: bool,
    pub executable: Option<String>,
    pub cover_url: Option<String>,
}

/// Parses Legendary's `installed.json` into a map keyed by `app_name`.
#[must_use]
pub fn parse_installed_json(raw: &str) -> Vec<EpicGameInfo> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let Some(map) = val.as_object() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(map.len());
    for (app_name, entry) in map {
        let title = entry["title"].as_str().unwrap_or(app_name).to_string();
        out.push(EpicGameInfo {
            app_name: app_name.clone(),
            title,
            installed: true,
            install_path: entry["install_path"].as_str().map(ToString::to_string),
            install_size: entry["install_size"].as_u64().unwrap_or(0),
            version: entry["version"].as_str().map(ToString::to_string),
            update_available: false,
            executable: entry["executable"].as_str().map(ToString::to_string),
            cover_url: None,
        });
    }
    out
}

/// Merges `installed.json` with live `legendary list --json` when available.
pub fn list_epic_library() -> Result<Vec<EpicGameInfo>, String> {
    let cfg = legendary_config_dir();
    let installed_raw = fs::read_to_string(cfg.join("installed.json")).unwrap_or_default();
    let mut installed_list = parse_installed_json(&installed_raw);

    let Some(bin) = find_legendary_bin() else {
        return Ok(installed_list);
    };
    let status = get_auth_status();
    if !status.authenticated {
        return Ok(installed_list);
    }

    let out = legendary_cmd(&bin)
        .args(["list", "--json"])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Failed to run legendary list --json: {e}"))?;
    if !out.status.success() {
        if !installed_list.is_empty() {
            return Ok(installed_list);
        }
        let err_txt = String::from_utf8_lossy(&out.stderr);
        return Err(format!(
            "legendary list failed: {}",
            err_txt.trim().chars().take(200).collect::<String>()
        ));
    }
    let arr: Vec<Value> = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("Could not parse legendary list JSON: {e}"))?;

    let mut merged = Vec::with_capacity(arr.len());
    for entry in arr {
        let Some(app_name) = entry["app_name"].as_str() else {
            continue;
        };
        let title = entry["app_title"].as_str().unwrap_or(app_name).to_string();
        let inst = installed_list.iter().find(|i| i.app_name == app_name);
        let remote_ver = entry["asset_infos"]["Windows"]["build_version"]
            .as_str()
            .map(ToString::to_string);
        let update_available = match (
            inst.and_then(|i| i.version.as_deref()),
            remote_ver.as_deref(),
        ) {
            (Some(local), Some(remote)) => local != remote,
            _ => false,
        };
        let cover_url = entry["metadata"]["keyImages"].as_array().and_then(|imgs| {
            imgs.iter()
                .find(|img| {
                    matches!(
                        img["type"].as_str(),
                        Some("DieselGameBox" | "OfferImageWide" | "DieselGameBoxWide")
                    )
                })
                .or_else(|| imgs.first())
                .and_then(|img| img["url"].as_str().map(ToString::to_string))
        });
        merged.push(EpicGameInfo {
            app_name: app_name.to_string(),
            title,
            installed: inst.is_some(),
            install_path: inst.and_then(|i| i.install_path.clone()),
            install_size: inst.map_or(0, |i| i.install_size),
            version: inst.and_then(|i| i.version.clone()).or(remote_ver),
            update_available,
            executable: inst.and_then(|i| i.executable.clone()),
            cover_url,
        });
    }
    // Include any installed entries omitted by `legendary list` (e.g. offline/imported).
    for inst in installed_list.drain(..) {
        if !merged.iter().any(|m| m.app_name == inst.app_name) {
            merged.push(inst);
        }
    }
    Ok(merged)
}

/// Parses Legendary download/verify log lines into `(progress_0_to_1, summary)`.
#[must_use]
pub fn parse_legendary_progress_line(line: &str) -> Option<(f32, String)> {
    if let Some(idx) = line.find("Progress:") {
        let rest = line[idx + "Progress:".len()..].trim();
        let pct_tok = rest.split('%').next()?.trim();
        if let Ok(pct) = pct_tok.parse::<f32>() {
            let summary = rest
                .split(',')
                .skip(1)
                .map(str::trim)
                .collect::<Vec<_>>()
                .join(" • ");
            return Some(((pct / 100.0).clamp(0.0, 1.0), summary));
        }
    }
    if line.contains("Download -") {
        let after = line.split("Download -").nth(1)?.trim();
        return Some((0.0, after.to_string()));
    }
    None
}

/// Runs `legendary install -y --base-path <dir> <app_name>` streaming progress lines.
pub fn install_or_update_epic_game(
    app_name: &str,
    base_dir: &Path,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(f32, String),
) -> Result<(), String> {
    let bin = find_legendary_bin().ok_or_else(|| {
        "Legendary CLI is not installed — open Settings → Compatibility".to_string()
    })?;
    let _ = fs::create_dir_all(base_dir);
    let mut child = legendary_cmd(&bin)
        .args([
            "install",
            "-y",
            "--base-path",
            &base_dir.display().to_string(),
            app_name,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start legendary install: {e}"))?;

    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.is_cancelled() {
                let _ = child.kill();
                return Err("cancelled".to_string());
            }
            if let Some((pct, summary)) = parse_legendary_progress_line(&line) {
                on_progress(pct, summary);
            }
        }
    }
    let st = child
        .wait()
        .map_err(|e| format!("legendary install wait failed: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("legendary install exited with {st}"))
    }
}

/// Runs `legendary verify-game <app_name>` streaming progress lines.
pub fn verify_epic_game(
    app_name: &str,
    cancel: &CancellationToken,
    mut on_progress: impl FnMut(f32, String),
) -> Result<(), String> {
    let bin = find_legendary_bin().ok_or_else(|| "Legendary CLI is not installed".to_string())?;
    let mut child = legendary_cmd(&bin)
        .args(["verify-game", app_name])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to start legendary verify-game: {e}"))?;

    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if cancel.is_cancelled() {
                let _ = child.kill();
                return Err("cancelled".to_string());
            }
            if let Some((pct, summary)) = parse_legendary_progress_line(&line) {
                on_progress(pct, summary);
            }
        }
    }
    let st = child
        .wait()
        .map_err(|e| format!("legendary verify-game wait failed: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("legendary verify-game exited with {st}"))
    }
}

/// Runs `legendary uninstall -y <app_name>`.
pub fn uninstall_epic_game(app_name: &str) -> Result<(), String> {
    let bin = find_legendary_bin().ok_or_else(|| "Legendary CLI is not installed".to_string())?;
    let st = legendary_cmd(&bin)
        .args(["uninstall", "-y", app_name])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Failed to run legendary uninstall: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("legendary uninstall exited with {st}"))
    }
}

/// Imports an existing Epic install folder into Legendary.
pub fn import_epic_game(app_name: &str, install_path: &Path) -> Result<(), String> {
    let bin = find_legendary_bin().ok_or_else(|| "Legendary CLI is not installed".to_string())?;
    let st = legendary_cmd(&bin)
        .args(["import", app_name, &install_path.display().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("Failed to run legendary import: {e}"))?;
    if st.success() {
        Ok(())
    } else {
        Err(format!("legendary import exited with {st}"))
    }
}

/// Resolved launch target produced from Legendary metadata.
#[derive(Debug, Clone)]
pub struct EpicLaunchTarget {
    pub executable: PathBuf,
    pub working_dir: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

/// Resolves executable, cwd, args, and env for launching an Epic game via `umu-run`.
pub fn resolve_epic_launch_params(app_name: &str) -> Result<EpicLaunchTarget, String> {
    if let Some(bin) = find_legendary_bin()
        && let Ok(out) = legendary_cmd(&bin)
            .args(["launch", "--json", app_name])
            .stdin(Stdio::null())
            .output()
        && out.status.success()
        && let Ok(val) = serde_json::from_slice::<Value>(&out.stdout)
        && let (Some(dir), Some(exe)) = (
            val["game_directory"].as_str(),
            val["game_executable"].as_str(),
        )
    {
        let dir_path = PathBuf::from(dir);
        let exe_path = dir_path.join(exe.replace('\\', "/"));
        let working_dir = val["working_directory"]
            .as_str()
            .map(PathBuf::from)
            .unwrap_or_else(|| dir_path.clone());
        let mut args = Vec::new();
        for field in ["game_parameters", "user_parameters", "egl_parameters"] {
            if let Some(arr) = val[field].as_array() {
                for a in arr {
                    if let Some(s) = a.as_str() {
                        args.push(s.to_string());
                    }
                }
            }
        }
        let mut env = Vec::new();
        if let Some(map) = val["environment"].as_object() {
            for (k, v) in map {
                if let Some(s) = v.as_str() {
                    env.push((k.clone(), s.to_string()));
                }
            }
        }
        return Ok(EpicLaunchTarget {
            executable: exe_path,
            working_dir,
            args,
            env,
        });
    }

    // Fallback to installed.json directly (works offline without Epic token refresh).
    let cfg = legendary_config_dir();
    let installed_raw = fs::read_to_string(cfg.join("installed.json"))
        .or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_default();
            fs::read_to_string(PathBuf::from(home).join(".config/legendary/installed.json"))
        })
        .map_err(|_| "Epic installed.json not found for this user".to_string())?;
    let games = parse_installed_json(&installed_raw);
    let game = games
        .into_iter()
        .find(|g| g.app_name == app_name)
        .ok_or_else(|| format!("Epic game `{app_name}` is not installed"))?;
    let dir = game
        .install_path
        .map(PathBuf::from)
        .ok_or_else(|| "Installed Epic game is missing install_path".to_string())?;
    let exe_rel = game
        .executable
        .ok_or_else(|| "Installed Epic game is missing executable path".to_string())?;
    let executable = dir.join(exe_rel.replace('\\', "/"));
    Ok(EpicLaunchTarget {
        executable,
        working_dir: dir,
        args: Vec::new(),
        env: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_raw_and_json_epic_auth_codes() -> Result<(), String> {
        let code = parse_auth_code("  abcdef1234567890_XYZ  ")?;
        assert_eq!(code, "abcdef1234567890_XYZ");
        let from_json =
            parse_auth_code(r#"{"redirectUrl":"x","authorizationCode":"0123456789abcdef1234"}"#)?;
        assert_eq!(from_json, "0123456789abcdef1234");
        assert!(parse_auth_code("short").is_err());
        assert!(parse_auth_code(r#"{"foo":"bar"}"#).is_err());
        Ok(())
    }

    #[test]
    fn parses_legendary_progress_and_installed_json() -> Result<(), String> {
        let line = "[DLManager] INFO: = Progress: 42.3% (1234/2915 MiB), Running for 00:01:02, ETA: 00:04:12";
        let (pct, summary) =
            parse_legendary_progress_line(line).ok_or_else(|| "no progress match".to_string())?;
        assert!((pct - 0.423).abs() < 0.01);
        assert!(summary.contains("ETA: 00:04:12"));

        let sample = r#"{
            "Sugar": {
                "title": "Rocket League",
                "install_path": "/games/rocketleague",
                "install_size": 25000000000,
                "version": "1.2.3",
                "executable": "Binaries/Win64/RocketLeague.exe"
            }
        }"#;
        let items = parse_installed_json(sample);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].app_name, "Sugar");
        assert_eq!(items[0].title, "Rocket League");
        Ok(())
    }
}
