//! Fused Moonfin × HolyArrs AIO Media Hub & Couch AI (`org.atrium.Media`):
//! - `atrium-media.slice` CPU/IO throttling during gameplay.
//! - Lightweight auto-starting **HolyArrs** AIO *arr backend (`127.0.0.1:6262`, `MemoryHigh=128M`,
//!   `Nice=10`) fused directly with the built-in **Moonfin** 10-foot frontend (replaces Jellyfin).
//! - Hardware decode backend selection (`vaapi` / `qsv` / `nvenc`).
//! - Legal IPTV M3U/XMLTV playlist source builder (`Free-TV/IPTV` + filtered `iptv-org`).
//! - Couch AI (PrismML `llama.cpp` + Ternary Bonsai 2) tier selection & VRAM offload rules.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use atrium_ipc::{AiTier, GpuInfo, MediaSliceState};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use zbus::interface;

pub const FREE_TV_M3U_URL: &str =
    "https://raw.githubusercontent.com/Free-TV/IPTV/master/playlist.m3u8";
pub const IPTV_ORG_COUNTRY_BASE: &str = "https://iptv-org.github.io/iptv/countries";
pub const HOLYARRS_PORT: u16 = 6262;
pub const HOLYARRS_BASE_URL: &str = "http://127.0.0.1:6262";

/// Computes `atrium-media.slice` resource limits based on whether a game is active.
#[must_use]
pub const fn media_slice_state_for_gameplay(game_active: bool) -> MediaSliceState {
    if game_active {
        MediaSliceState {
            throttled: true,
            cpu_quota_percent: 20,
            io_weight: 10,
        }
    } else {
        MediaSliceState {
            throttled: false,
            cpu_quota_percent: 100,
            io_weight: 100,
        }
    }
}

/// Generates a rootless Podman Quadlet unit for HolyArrs bound strictly to `127.0.0.1:6262`.
#[must_use]
pub fn render_holyarrs_quadlet(data_dir: &str) -> String {
    format!(
        "[Unit]
Description=Atrium HolyArrs (lightweight localhost AIO *arr backend fused with Moonfin)
After=network-online.target

[Container]
Image=ghcr.io/holyarrs/holyarrs:latest
ContainerName=atrium-holyarrs
PublishPort=127.0.0.1:{HOLYARRS_PORT}:{HOLYARRS_PORT}
Volume={data_dir}:/config:Z
Environment=HOLYARRS_METADATA_MODE=full

[Service]
Slice=atrium-media.slice
Nice=10
MemoryHigh=128M
MemoryMax=256M
Restart=on-failure

[Install]
WantedBy=default.target
"
    )
}

/// Generates a lightweight systemd unit that starts HolyArrs automatically on boot/login
/// inside `atrium-media.slice` (native binary first, rootless Podman fallback).
#[must_use]
pub fn render_holyarrs_systemd_unit(data_dir: &str) -> String {
    format!(
        "[Unit]
Description=Atrium HolyArrs AIO *arr Backend (fused with Moonfin)
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
Slice=atrium-media.slice
Nice=10
IOSchedulingClass=idle
MemoryHigh=128M
MemoryMax=256M
Environment=HOLYARRS_HOST=127.0.0.1
Environment=HOLYARRS_PORT={HOLYARRS_PORT}
Environment=HOLYARRS_METADATA_MODE=full
Environment=HOLYARRS_CONFIG_DIR={data_dir}
ExecStartPre=/usr/bin/mkdir -p {data_dir}
ExecStart=/bin/sh -c 'if [ -x /usr/bin/holyarrs ]; then exec /usr/bin/holyarrs --host 127.0.0.1 --port {HOLYARRS_PORT} --config {data_dir}; elif command -v podman >/dev/null 2>&1; then exec /usr/bin/podman run --rm --name atrium-holyarrs -p 127.0.0.1:{HOLYARRS_PORT}:{HOLYARRS_PORT} -v {data_dir}:/config:Z -e HOLYARRS_METADATA_MODE=full ghcr.io/holyarrs/holyarrs:latest; else echo \"HolyArrs binary/podman not installed yet\" >&2; exit 0; fi'
Restart=on-failure
RestartSec=10

[Install]
WantedBy=default.target
"
    )
}

/// Selects the recommended Ternary Bonsai 2 model tier based on RAM and dGPU presence.
#[must_use]
pub const fn recommend_ai_tier(total_ram_gib: u32, has_dgpu: bool) -> AiTier {
    if total_ram_gib >= 16 || has_dgpu {
        AiTier::Bonsai4bPq2Mtp
    } else {
        AiTier::Bonsai2bPq2
    }
}

/// Builds mandatory guardrail flags for PrismML `llama-server` running Ternary Bonsai 2.
#[must_use]
pub fn build_bonsai_server_args(
    tier: AiTier,
    models_dir: &str,
    context_tokens: u32,
) -> Vec<String> {
    let ctx = if context_tokens >= 32_768 {
        32_768
    } else {
        16_384
    };
    vec![
        "-m".into(),
        format!("{models_dir}/{}", tier.model_filename()),
        "--mmproj".into(),
        format!("{models_dir}/{}", tier.mmproj_filename()),
        "-c".into(),
        ctx.to_string(),
        "--cache-type-k".into(),
        "q8_0".into(),
        "--cache-type-v".into(),
        "q8_0".into(),
        "--host".into(),
        "127.0.0.1".into(),
        "--port".into(),
        "8089".into(),
    ]
}

/// Maps probed GPU capabilities to the hardware video decode backend (`vaapi`/`qsv`/`nvenc`/`none`).
#[must_use]
pub fn media_hwaccel_for_gpu(gpu: &GpuInfo) -> &'static str {
    match gpu.recommended_jellyfin_hwaccel.as_str() {
        "nvenc" => "nvenc",
        "qsv" => "qsv",
        "vaapi" => "vaapi",
        _ => "none",
    }
}

/// Builds the legal IPTV playlist URL for either `Free-TV/IPTV` default or a country code.
#[must_use]
pub fn iptv_playlist_url(country_iso2: Option<&str>) -> String {
    match country_iso2.map(str::trim).filter(|s| s.len() == 2) {
        Some(cc) => format!("{IPTV_ORG_COUNTRY_BASE}/{}.m3u", cc.to_ascii_lowercase()),
        None => FREE_TV_M3U_URL.to_string(),
    }
}

/// Filters an M3U playlist by optional case-insensitive genre/group-title substring,
/// preserving `#EXTM3U` header and matching `#EXTINF` + URL pairs.
#[must_use]
pub fn filter_m3u_playlist(raw_m3u: &str, group_filter: Option<&str>) -> String {
    let needle = group_filter
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let mut out = String::from("#EXTM3U\n");
    let mut pending_extinf: Option<&str> = None;
    for line in raw_m3u.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with("#EXTM3U") {
            continue;
        }
        if line.starts_with("#EXTINF") {
            pending_extinf = Some(line);
            continue;
        }
        if !line.starts_with('#')
            && let Some(meta) = pending_extinf.take()
        {
            let keep = match &needle {
                None => true,
                Some(n) => meta.to_ascii_lowercase().contains(n),
            };
            if keep {
                out.push_str(meta);
                out.push('\n');
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// Returns mandatory runtime environment variables for Couch AI (`BONSAI_THINKING=0`).
#[must_use]
pub fn bonsai_runtime_env() -> Vec<(&'static str, &'static str)> {
    vec![("BONSAI_THINKING", "0")]
}

/// Probes `http://127.0.0.1:6262/api/v1/health` (fallback `/`) with a 500ms timeout.
pub async fn probe_local_holyarrs() -> (bool, Option<String>) {
    for path in ["/api/v1/health", "/"] {
        let connect = tokio::time::timeout(
            Duration::from_millis(450),
            TcpStream::connect(("127.0.0.1", HOLYARRS_PORT)),
        )
        .await;
        let Ok(Ok(mut stream)) = connect else {
            return (false, None);
        };
        let req = format!(
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{HOLYARRS_PORT}\r\nConnection: close\r\n\r\n"
        );
        if tokio::time::timeout(Duration::from_millis(300), stream.write_all(req.as_bytes()))
            .await
            .is_err()
        {
            continue;
        }
        let mut buf = Vec::with_capacity(1024);
        if tokio::time::timeout(Duration::from_millis(400), stream.read_to_end(&mut buf))
            .await
            .is_err()
        {
            continue;
        }
        let raw = String::from_utf8_lossy(&buf);
        let status_line = raw.lines().next().unwrap_or_default();
        if status_line.starts_with("HTTP/1.")
            && (status_line.contains(" 200")
                || status_line.contains(" 301")
                || status_line.contains(" 302"))
        {
            let version = raw
                .split_once("\r\n\r\n")
                .and_then(|(_, body)| serde_json::from_str::<serde_json::Value>(body).ok())
                .and_then(|v| v["version"].as_str().map(ToString::to_string));
            return (true, version);
        }
    }
    (false, None)
}

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

fn holyarrs_autostart_enabled() -> bool {
    let user_unit = home_dir().join(".config/systemd/user/atrium-holyarrs.service");
    let sys_unit = PathBuf::from("/etc/systemd/system/atrium-holyarrs.service");
    user_unit.is_file() || sys_unit.is_file()
}

/// D-Bus service implementing `org.atrium.Media`.
#[derive(Debug)]
pub struct MediaService {
    slice: Mutex<MediaSliceState>,
    ai_loaded: Mutex<bool>,
}

impl Default for MediaService {
    fn default() -> Self {
        Self {
            slice: Mutex::new(media_slice_state_for_gameplay(false)),
            ai_loaded: Mutex::new(true),
        }
    }
}

impl MediaService {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

#[interface(name = "org.atrium.Media")]
impl MediaService {
    /// Throttles or restores `atrium-media.slice` and unloads Couch AI VRAM when a game launches.
    fn set_gameplay_active(&self, active: bool) -> zbus::fdo::Result<String> {
        let next = media_slice_state_for_gameplay(active);
        if let Ok(mut slice) = self.slice.lock() {
            *slice = next;
        }
        if active && let Ok(mut loaded) = self.ai_loaded.lock() {
            *loaded = false;
            tracing::info!("auto-unloaded Couch AI (Ternary Bonsai 2) VRAM for game launch");
        }
        tracing::info!(?next, "updated atrium-media.slice state");
        serde_json::to_string(&next)
            .map_err(|e| zbus::fdo::Error::Failed(format!("serialization error: {e}")))
    }

    /// Returns the recommended Couch AI tier and llama-server CLI arguments as JSON.
    fn couch_ai_config_json(&self, total_ram_gib: u32, has_dgpu: bool) -> String {
        let tier = recommend_ai_tier(total_ram_gib, has_dgpu);
        let args = build_bonsai_server_args(tier, "/var/lib/atrium/models", 16_384);
        serde_json::json!({
            "tier": tier,
            "tier_label": tier.display_label(),
            "model": tier.model_filename(),
            "mmproj": tier.mmproj_filename(),
            "thinking": 0,
            "args": args,
        })
        .to_string()
    }

    /// Returns the generated rootless localhost HolyArrs Podman Quadlet definition.
    fn holyarrs_quadlet(&self, data_dir: &str) -> String {
        render_holyarrs_quadlet(data_dir)
    }

    /// Returns the generated lightweight boot/login systemd service unit for HolyArrs.
    fn holyarrs_systemd_unit(&self, data_dir: &str) -> String {
        render_holyarrs_systemd_unit(data_dir)
    }

    /// Returns live HolyArrs AIO *arr backend status fused with Moonfin as JSON.
    async fn get_holyarrs_status_json(&self) -> String {
        let (reachable, version) = probe_local_holyarrs().await;
        let gpu = crate::hardware::probe_gpu_from_sysfs(std::path::Path::new("/sys/class/drm"));
        let slice = self
            .slice
            .lock()
            .map(|s| *s)
            .unwrap_or_else(|_| media_slice_state_for_gameplay(false));
        serde_json::json!({
            "reachable": reachable,
            "url": HOLYARRS_BASE_URL,
            "version": version,
            "autostart_enabled": holyarrs_autostart_enabled(),
            "slice": "atrium-media.slice",
            "slice_throttled": slice.throttled,
            "cpu_quota_pct": slice.cpu_quota_percent,
            "memory_high_mb": 128,
            "hwaccel": media_hwaccel_for_gpu(&gpu),
            "moonfin_fused": true,
        })
        .to_string()
    }

    /// Installs the lightweight user systemd unit (`atrium-holyarrs.service`) and starts
    /// HolyArrs on `127.0.0.1:6262` inside `atrium-media.slice`.
    fn ensure_holyarrs_running(&self) -> zbus::fdo::Result<String> {
        let home = home_dir();
        let data_dir = home.join(".local/share/atrium/holyarrs");
        let _ = fs::create_dir_all(&data_dir);
        let unit_dir = home.join(".config/systemd/user");
        let unit_path = unit_dir.join("atrium-holyarrs.service");
        if !unit_path.is_file() {
            let _ = fs::create_dir_all(&unit_dir);
            let unit = render_holyarrs_systemd_unit(&data_dir.display().to_string());
            fs::write(&unit_path, unit)
                .map_err(|e| zbus::fdo::Error::Failed(format!("failed to write unit: {e}")))?;
        }
        let _ = Command::new("systemctl")
            .args(["--user", "daemon-reload"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        let attempts: &[(&str, &[&str], &str)] = &[
            (
                "systemctl",
                &["--user", "enable", "--now", "atrium-holyarrs.service"],
                "Enabled & started HolyArrs user service (127.0.0.1:6262)",
            ),
            (
                "systemctl",
                &["enable", "--now", "atrium-holyarrs.service"],
                "Enabled & started HolyArrs system service (127.0.0.1:6262)",
            ),
            (
                "podman",
                &["start", "atrium-holyarrs"],
                "Started HolyArrs container on 127.0.0.1:6262",
            ),
        ];
        for (bin, args, ok_msg) in attempts {
            if let Ok(st) = Command::new(bin)
                .args(*args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                && st.success()
            {
                return Ok((*ok_msg).to_string());
            }
        }
        // If native `holyarrs` binary exists in PATH, spawn it directly in background.
        if Command::new("holyarrs")
            .args(["--host", "127.0.0.1", "--port", "6262", "--config"])
            .arg(&data_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok("Started HolyArrs background daemon on 127.0.0.1:6262".to_string());
        }
        Ok(
            "Registered atrium-holyarrs.service (auto-starts on boot once holyarrs or podman is installed)"
                .to_string(),
        )
    }

    /// Queries the live HolyArrs AIO library endpoint (`127.0.0.1:6262/api/v1/library`),
    /// returning `[]` cleanly when offline or empty.
    async fn query_holyarrs_library_json(&self) -> String {
        let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_millis(800))
            .build()
        else {
            return "[]".to_string();
        };
        let url = format!("{HOLYARRS_BASE_URL}/api/v1/library");
        match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                resp.text().await.unwrap_or_else(|_| "[]".to_string())
            }
            _ => "[]".to_string(),
        }
    }

    /// Returns the selected legal IPTV M3U URL (`""` selects `Free-TV/IPTV`).
    fn iptv_source_url(&self, country_iso2: &str) -> String {
        let opt = if country_iso2.is_empty() {
            None
        } else {
            Some(country_iso2)
        };
        iptv_playlist_url(opt)
    }

    /// Returns the recommended hardware video decode backend (`vaapi`/`qsv`/`nvenc`/`none`).
    fn recommended_media_hwaccel(&self) -> String {
        let gpu = crate::hardware::probe_gpu_from_sysfs(std::path::Path::new("/sys/class/drm"));
        media_hwaccel_for_gpu(&gpu).to_string()
    }

    /// Filters a raw M3U playlist by optional genre/group substring.
    fn filter_iptv_m3u(&self, raw_m3u: &str, group_filter: &str) -> String {
        let opt = if group_filter.trim().is_empty() {
            None
        } else {
            Some(group_filter)
        };
        filter_m3u_playlist(raw_m3u, opt)
    }

    /// Returns mandatory runtime env vars for Ternary Bonsai 2 (`BONSAI_THINKING=0`).
    fn couch_ai_env(&self) -> Vec<(String, String)> {
        bonsai_runtime_env()
            .into_iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttles_media_slice_during_gameplay() {
        let idle = media_slice_state_for_gameplay(false);
        assert!(!idle.throttled);
        assert_eq!(idle.cpu_quota_percent, 100);

        let gaming = media_slice_state_for_gameplay(true);
        assert!(gaming.throttled);
        assert!(gaming.cpu_quota_percent <= 25);
        assert!(gaming.io_weight <= 20);
    }

    #[test]
    fn holyarrs_binds_strictly_to_localhost_and_is_lightweight() {
        let quad = render_holyarrs_quadlet("/home/player/.local/share/holyarrs");
        assert!(quad.contains("PublishPort=127.0.0.1:6262:6262"));
        assert!(quad.contains("Slice=atrium-media.slice"));
        assert!(quad.contains("MemoryHigh=128M"));

        let unit = render_holyarrs_systemd_unit("/var/lib/atrium/holyarrs");
        assert!(unit.contains("HOLYARRS_HOST=127.0.0.1"));
        assert!(unit.contains("Nice=10"));
        assert!(unit.contains("IOSchedulingClass=idle"));
        assert!(unit.contains("MemoryMax=256M"));
    }

    #[test]
    fn selects_bonsai_tiers_and_guardrail_flags() {
        assert_eq!(recommend_ai_tier(16, false), AiTier::Bonsai4bPq2Mtp);
        assert_eq!(recommend_ai_tier(8, true), AiTier::Bonsai4bPq2Mtp);
        assert_eq!(recommend_ai_tier(8, false), AiTier::Bonsai2bPq2);

        let args = build_bonsai_server_args(AiTier::Bonsai4bPq2Mtp, "/models", 16_384);
        assert!(args.windows(2).any(|w| w == ["-c", "16384"]));
        assert!(args.windows(2).any(|w| w == ["--cache-type-k", "q8_0"]));
        assert!(args.windows(2).any(|w| w == ["--cache-type-v", "q8_0"]));
    }

    #[test]
    fn iptv_defaults_to_free_tv_or_country_filter() {
        assert_eq!(iptv_playlist_url(None), FREE_TV_M3U_URL);
        assert_eq!(
            iptv_playlist_url(Some("US")),
            "https://iptv-org.github.io/iptv/countries/us.m3u"
        );
    }

    #[test]
    fn filters_m3u_and_selects_hwaccel_and_bonsai_env() {
        let m3u = "#EXTM3U\n#EXTINF:-1 group-title=\"News\",Channel A\nhttps://a.example/live.m3u8\n#EXTINF:-1 group-title=\"Sports\",Channel B\nhttps://b.example/live.m3u8\n";
        let filtered = filter_m3u_playlist(m3u, Some("news"));
        assert!(filtered.contains("Channel A"));
        assert!(!filtered.contains("Channel B"));

        let intel = crate::hardware::classify_gpu("0x8086", "0x64a0", "xe");
        assert_eq!(media_hwaccel_for_gpu(&intel), "qsv");
        assert!(bonsai_runtime_env().contains(&("BONSAI_THINKING", "0")));
    }
}
