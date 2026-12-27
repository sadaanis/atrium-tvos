//! Unified Linux compatibility runner (`umu-run`) with per-game isolated
//! `WINEPREFIX`, UMU `GAMEID` lookup, `PROTONPATH`, `gamemoderun`, `mangohud`,
//! `gamescope`, Anti-Cheat Safe Mode guard, and detached Winetricks execution.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use atrium_db::{AtriumDb, GameSettingsRecord};
use atrium_ipc::{AntiCheatReport, GpuInfo, RefreshPreset, Sharpness, UpscalingMode};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::legendary;
use crate::launcher;

/// Availability status of host Linux gaming compatibility tools.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HostCompatTools {
    pub legendary: bool,
    pub legendary_path: Option<String>,
    pub umu_run: bool,
    pub umu_run_path: Option<String>,
    pub winetricks: bool,
    pub gamemoderun: bool,
    pub mangohud: bool,
    pub gamescope: bool,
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

#[must_use]
pub fn probe_host_compat_tools() -> HostCompatTools {
    let leg = legendary::find_legendary_bin();
    let umu = find_in_path("umu-run");
    HostCompatTools {
        legendary: leg.is_some(),
        legendary_path: leg.map(|p| p.display().to_string()),
        umu_run: umu.is_some(),
        umu_run_path: umu.map(|p| p.display().to_string()),
        winetricks: find_in_path("winetricks").is_some(),
        gamemoderun: find_in_path("gamemoderun").is_some(),
        mangohud: find_in_path("mangohud").is_some(),
        gamescope: find_in_path("gamescope").is_some(),
    }
}

/// Sanitizes a game identifier for safe use as a prefix folder name.
#[must_use]
pub fn sanitize_prefix_name(game_id: &str) -> String {
    let cleaned: String = game_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "default".to_string()
    } else {
        cleaned
    }
}

#[must_use]
pub fn prefix_dir_for(game_id: &str) -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            PathBuf::from(home).join(".local/share")
        });
    data.join("atrium")
        .join("prefixes")
        .join(sanitize_prefix_name(game_id))
}

/// Looks up a UMU `GAMEID` from `atrium.db` or the public UMU API (`protonfixes`),
/// caching resolved IDs back into `games.umu_game_id`.
pub async fn resolve_umu_game_id(
    client: &reqwest::Client,
    db: Option<&AtriumDb>,
    game_key: &str,
    store: &str,
    external_id: &str,
) -> String {
    if let Some(d) = db
        && let Ok(Some(rec)) = d.get_game(game_key)
        && let Some(uid) = rec.umu_game_id
        && !uid.trim().is_empty()
    {
        return uid;
    }

    if !external_id.trim().is_empty() && store != "none" {
        let url = format!(
            "https://umu.openwinecomponents.org/umu_api.php?codename={}&store={}",
            url::form_urlencoded::byte_serialize(external_id.as_bytes()).collect::<String>(),
            url::form_urlencoded::byte_serialize(store.as_bytes()).collect::<String>(),
        );
        if let Ok(resp) = client
            .get(&url)
            .timeout(std::time::Duration::from_secs(3))
            .send()
            .await
            && resp.status().is_success()
            && let Ok(arr) = resp.json::<Vec<Value>>().await
            && let Some(uid) = arr.first().and_then(|v| v["umu_id"].as_str())
            && !uid.trim().is_empty()
        {
            let resolved = uid.to_string();
            if let Some(d) = db
                && let Ok(Some(mut rec)) = d.get_game(game_key)
            {
                rec.umu_game_id = Some(resolved.clone());
                let _ = d.upsert_game(&rec);
            }
            return resolved;
        }
    }

    "umu-default".to_string()
}

/// Request payload passed to `LaunchWithUmu`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UmuLaunchRequest {
    pub game_key: String,
    pub title: String,
    pub executable: String,
    #[serde(default)]
    pub working_dir: Option<String>,
    #[serde(default = "default_store_none")]
    pub store: String,
    #[serde(default)]
    pub external_id: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub extra_env: Vec<(String, String)>,
}

fn default_store_none() -> String {
    "none".to_string()
}

/// Fully constructed `umu-run` argv + environment specification (pure & unit-testable).
#[derive(Debug, Clone)]
pub struct UmuCommandSpec {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub working_dir: PathBuf,
    pub wineprefix: PathBuf,
}

fn parse_upscaling(mode: &str) -> UpscalingMode {
    match mode.trim().to_ascii_lowercase().as_str() {
        "fsr4" => UpscalingMode::Fsr4,
        "xess" => UpscalingMode::XeSs,
        "dlss" => UpscalingMode::Dlss,
        "off" => UpscalingMode::Off,
        _ => UpscalingMode::Auto,
    }
}

/// Builds the exact command line & environment variables for launching a Windows game via `umu-run`.
#[must_use]
pub fn build_umu_command_spec(
    req: &UmuLaunchRequest,
    gpu: &GpuInfo,
    proton_dir: Option<&Path>,
    umu_game_id: &str,
    settings: &GameSettingsRecord,
    tools: &HostCompatTools,
) -> UmuCommandSpec {
    let wineprefix = prefix_dir_for(&req.game_key);
    let working_dir = req
        .working_dir
        .as_deref()
        .map(PathBuf::from)
        .or_else(|| Path::new(&req.executable).parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));

    let ac = if settings.safe_mode {
        AntiCheatReport {
            detected: true,
            product: "User Safe Mode".to_string(),
            requires_eac_v2_kernel: false,
            safe_mode_enforced: true,
        }
    } else {
        launcher::scan_anticheat(&working_dir)
    };
    let refresh = match settings.gamescope_hz {
        120.. => RefreshPreset::Hz120,
        90..=119 => RefreshPreset::Hz90,
        _ => RefreshPreset::Hz60,
    };
    let plan = launcher::build_launch_plan(
        &req.game_key,
        gpu,
        parse_upscaling(&settings.upscaling_mode),
        false,
        Sharpness::clamped(50),
        refresh,
        ac,
        false,
        (settings.gamescope_w, settings.gamescope_h),
    );

    let mut env = vec![
        ("WINEPREFIX".to_string(), wineprefix.display().to_string()),
        ("GAMEID".to_string(), umu_game_id.to_string()),
        ("STORE".to_string(), req.store.clone()),
    ];
    if let Some(p) = proton_dir {
        env.push(("PROTONPATH".to_string(), p.display().to_string()));
    }
    for (k, v) in plan.env_vars {
        env.push((k, v));
    }
    for (k, v) in &req.extra_env {
        env.push((k.clone(), v.clone()));
    }

    let mut chain: Vec<String> = Vec::new();
    if settings.use_gamescope && tools.gamescope {
        chain.push("gamescope".to_string());
        chain.push("-W".to_string());
        chain.push(settings.gamescope_w.to_string());
        chain.push("-H".to_string());
        chain.push(settings.gamescope_h.to_string());
        chain.push("-r".to_string());
        chain.push(settings.gamescope_hz.to_string());
        chain.push("-f".to_string());
        if settings.gamescope_hdr {
            chain.push("--hdr-enabled".to_string());
        }
        chain.push("--".to_string());
    }
    if settings.use_gamemode && tools.gamemoderun {
        chain.push("gamemoderun".to_string());
    }
    if settings.use_mangohud && tools.mangohud {
        chain.push("mangohud".to_string());
    }
    chain.push("umu-run".to_string());
    chain.push(req.executable.clone());
    chain.extend(req.args.iter().cloned());
    if !settings.launch_args.trim().is_empty() {
        chain.extend(
            settings
                .launch_args
                .split_whitespace()
                .map(ToString::to_string),
        );
    }

    let program = chain.remove(0);
    UmuCommandSpec {
        program,
        args: chain,
        env,
        working_dir,
        wineprefix,
    }
}

/// Spawns a Windows game detached using `umu-run` (`Stdio::null()` so the daemon never blocks).
pub fn spawn_umu_detached(spec: &UmuCommandSpec) -> Result<u32, String> {
    let _ = fs::create_dir_all(&spec.wineprefix);
    let mut cmd = Command::new(&spec.program);
    cmd.args(&spec.args)
        .current_dir(&spec.working_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (k, v) in &spec.env {
        cmd.env(k, v);
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to launch via {}: {e}", spec.program))?;
    Ok(child.id())
}

/// Runs Winetricks inside the game's isolated `WINEPREFIX` detached.
pub fn run_winetricks(
    game_key: &str,
    proton_dir: Option<&Path>,
    verb: &str,
) -> Result<String, String> {
    if find_in_path("winetricks").is_none() {
        return Err("winetricks is not installed on this system".to_string());
    }
    let prefix = prefix_dir_for(game_key);
    let _ = fs::create_dir_all(&prefix);
    let mut cmd = Command::new("winetricks");
    cmd.env("WINEPREFIX", &prefix);
    if let Some(p) = proton_dir {
        cmd.env("PROTONPATH", p);
    }
    let trimmed = verb.trim();
    if !trimmed.is_empty() && trimmed != "gui" {
        cmd.args(["-q", trimmed]);
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to start winetricks: {e}"))?;
    Ok(if trimmed.is_empty() || trimmed == "gui" {
        "Opened Winetricks GUI".to_string()
    } else {
        format!("Running winetricks {trimmed}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::classify_gpu;

    #[test]
    fn builds_umu_spec_with_safe_mode_and_wrappers() {
        let gpu = classify_gpu("0x1002", "0x744c", "amdgpu");
        let req = UmuLaunchRequest {
            game_key: "epic:Sugar".into(),
            title: "Rocket League".into(),
            executable: "/games/rl/RocketLeague.exe".into(),
            working_dir: Some("/games/rl".into()),
            store: "egs".into(),
            external_id: "Sugar".into(),
            args: vec!["-dx11".into()],
            extra_env: vec![],
        };
        let settings = GameSettingsRecord {
            game_key: "epic:Sugar".into(),
            proton_version: Some("Proton-CachyOS".into()),
            umu_game_id: Some("umu-252950".into()),
            use_gamemode: true,
            use_mangohud: false,
            use_gamescope: true,
            gamescope_w: 2560,
            gamescope_h: 1440,
            gamescope_hz: 120,
            gamescope_hdr: true,
            upscaling_mode: "fsr4".into(),
            safe_mode: true,
            launch_args: "-novid".into(),
        };
        let tools = HostCompatTools {
            legendary: false,
            legendary_path: None,
            umu_run: true,
            umu_run_path: Some("/usr/bin/umu-run".into()),
            winetricks: true,
            gamemoderun: true,
            mangohud: false,
            gamescope: true,
        };
        let spec = build_umu_command_spec(
            &req,
            &gpu,
            Some(Path::new("/opt/proton-cachyos")),
            "umu-252950",
            &settings,
            &tools,
        );
        assert_eq!(spec.program, "gamescope");
        assert!(spec.args.contains(&"--hdr-enabled".to_string()));
        assert!(spec.args.contains(&"gamemoderun".to_string()));
        assert!(spec.args.contains(&"umu-run".to_string()));
        assert!(spec.args.contains(&"-novid".to_string()));
        assert!(spec.env.iter().any(|(k, v)| k == "STORE" && v == "egs"));
        assert!(
            spec.env
                .iter()
                .any(|(k, v)| k == "GAMEID" && v == "umu-252950")
        );
        assert!(
            spec.env
                .iter()
                .any(|(k, v)| k == "PROTONPATH" && v == "/opt/proton-cachyos")
        );
        assert!(
            spec.env
                .iter()
                .any(|(k, v)| k == "PROTON_USE_OPTISCALER" && v == "0")
        );
    }
}
