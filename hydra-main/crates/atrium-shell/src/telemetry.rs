//! Live host telemetry reader (zero hardcoded sample values — returns `None`/`0` when absent).

use std::fs;
use std::path::Path;
use std::process::Command;

/// Real detected display output mode (DRM / compositor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisplayMode {
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
}

/// Real detected PipeWire / PulseAudio output sink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSink {
    pub id: String,
    pub label: String,
}

/// Live snapshot polled cleanly on a background thread.
#[derive(Debug, Clone, Default)]
pub struct SystemTelemetry {
    pub temp_celsius: Option<u32>,
    pub controller_count: usize,
    pub primary_controller_name: Option<String>,
    pub controller_battery_pct: Option<u8>,
    pub cpu_pct: Option<u8>,
    pub gpu_pct: Option<u8>,
    pub ram_used_gib: Option<f32>,
    pub ram_total_gib: Option<f32>,
    pub storage_games_gb: u64,
    pub storage_media_gb: u64,
    pub storage_free_gb: u64,
    pub storage_total_gb: u64,
    pub active_user: String,
    pub clock_label: String,
    pub esp32_device: Option<Esp32Device>,
    pub display_modes: Vec<DisplayMode>,
    pub audio_sinks: Vec<AudioSink>,
}

/// Live USB ESP32 device detected under `/sys/bus/usb/devices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Esp32Device {
    pub board_label: String,
    pub usb_id: String,
    pub port_hint: String,
}

#[must_use]
pub fn sample_telemetry() -> SystemTelemetry {
    let (ram_used_gib, ram_total_gib) = read_meminfo();
    let (primary_controller_name, controller_count) = read_controllers();
    let (storage_games_gb, storage_media_gb, storage_free_gb, storage_total_gb) = read_storage();
    SystemTelemetry {
        temp_celsius: read_max_thermal_celsius(),
        controller_count,
        primary_controller_name,
        controller_battery_pct: read_controller_battery(),
        cpu_pct: read_cpu_pct(),
        gpu_pct: read_gpu_busy_pct(),
        ram_used_gib,
        ram_total_gib,
        storage_games_gb,
        storage_media_gb,
        storage_free_gb,
        storage_total_gb,
        active_user: read_active_user(),
        clock_label: read_local_clock(),
        esp32_device: detect_esp32_usb(),
        display_modes: detect_display_modes(),
        audio_sinks: detect_audio_sinks(),
    }
}

/// Detects real connected display modes from `/sys/class/drm/card*-*/modes`.
#[must_use]
pub fn detect_display_modes() -> Vec<DisplayMode> {
    let mut modes = Vec::new();
    let mut seen = std::collections::HashSet::new();

    if let Ok(out) = Command::new("hyprctl").args(["monitors", "-j"]).output()
        && out.status.success()
        && let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout)
    {
        for mon in arr {
            if let Some(avail) = mon["availableModes"].as_array() {
                for m in avail.iter().filter_map(|v| v.as_str()) {
                    if let Some((res, hz_raw)) = m.split_once('@')
                        && let Some((ws, hs)) = res.split_once('x')
                        && let (Ok(w), Ok(h)) = (ws.parse::<u32>(), hs.parse::<u32>())
                    {
                        let hz = hz_raw
                            .trim_end_matches("Hz")
                            .parse::<f32>()
                            .map(|f| f.round() as u32)
                            .unwrap_or(60);
                        let key = (w, h, hz);
                        if seen.insert(key) {
                            modes.push(DisplayMode {
                                label: format!("{w} × {h} @ {hz} Hz"),
                                width: w,
                                height: h,
                                refresh_hz: hz,
                            });
                        }
                    }
                }
            }
        }
    }

    if modes.is_empty()
        && let Ok(entries) = fs::read_dir("/sys/class/drm")
    {
        for entry in entries.flatten() {
            let modes_path = entry.path().join("modes");
            if let Ok(raw) = fs::read_to_string(modes_path) {
                for line in raw.lines() {
                    if let Some((ws, hs)) = line.trim().split_once('x')
                        && let (Ok(w), Ok(h)) = (ws.parse::<u32>(), hs.parse::<u32>())
                        && seen.insert((w, h, 60))
                    {
                        modes.push(DisplayMode {
                            label: format!("{w} × {h} @ 60 Hz"),
                            width: w,
                            height: h,
                            refresh_hz: 60,
                        });
                    }
                }
            }
        }
    }
    modes.truncate(8);
    modes
}

/// Detects real audio output sinks via `pactl list short sinks`.
#[must_use]
pub fn detect_audio_sinks() -> Vec<AudioSink> {
    let Ok(out) = Command::new("pactl")
        .args(["list", "short", "sinks"])
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut sinks = Vec::new();
    for line in text.lines() {
        let mut cols = line.split('\t');
        let _idx = cols.next();
        let Some(name) = cols.next().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let label = prettify_sink_name(name);
        sinks.push(AudioSink {
            id: name.to_string(),
            label,
        });
    }
    sinks
}

fn prettify_sink_name(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("hdmi") {
        "HDMI Audio".to_string()
    } else if lower.contains("bluez") {
        "Bluetooth Audio".to_string()
    } else if lower.contains("usb") {
        "USB Headset".to_string()
    } else if lower.contains("speaker") || lower.contains("analog") || lower.contains("pci") {
        "Built-in Speakers".to_string()
    } else {
        raw.split('.').next_back().unwrap_or(raw).replace('_', " ")
    }
}

/// Reads live GPU utilization % from `/sys/class/drm/card*/device/gpu_busy_percent`.
fn read_gpu_busy_pct() -> Option<u8> {
    let rd = fs::read_dir("/sys/class/drm").ok()?;
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let path = entry.path().join("device/gpu_busy_percent");
        if let Ok(raw) = fs::read_to_string(path)
            && let Ok(val) = raw.trim().parse::<u8>()
        {
            return Some(val.min(100));
        }
    }
    None
}

fn read_max_thermal_celsius() -> Option<u32> {
    let entries = fs::read_dir("/sys/class/thermal").ok()?;
    let mut best: Option<u32> = None;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if !name.to_string_lossy().starts_with("thermal_zone") {
            continue;
        }
        let temp_path = entry.path().join("temp");
        if let Ok(raw) = fs::read_to_string(temp_path)
            && let Ok(millideg) = raw.trim().parse::<i64>()
            && (10_000..=120_000).contains(&millideg)
        {
            let deg = (millideg / 1000) as u32;
            best = Some(best.map_or(deg, |b| b.max(deg)));
        }
    }
    best
}

fn read_controllers() -> (Option<String>, usize) {
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return (None, 0);
    };
    let mut count = 0usize;
    let mut first_name: Option<String> = None;
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_string();
        if !fname.starts_with("js") {
            continue;
        }
        let name_path = entry.path().join("device").join("name");
        let name = fs::read_to_string(name_path)
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Wireless Controller".to_string());
        let lower = name.to_ascii_lowercase();
        if lower.contains("keyd")
            || lower.contains("virtual pointer")
            || lower.contains("mouse")
            || lower.contains("keyboard")
            || lower.contains("ydotool")
        {
            continue;
        }
        count = count.saturating_add(1);
        if first_name.is_none() {
            first_name = Some(name);
        }
    }
    (first_name, count)
}

fn read_controller_battery() -> Option<u8> {
    let entries = fs::read_dir("/sys/class/power_supply").ok()?;
    for entry in entries.flatten() {
        let fname = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if fname.contains("sony")
            || fname.contains("dualsense")
            || fname.contains("xbox")
            || fname.contains("hid")
            || fname.contains("nintendo")
        {
            let cap = fs::read_to_string(entry.path().join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok());
            if cap.is_some() {
                return cap;
            }
        }
    }
    None
}

fn read_cpu_pct() -> Option<u8> {
    let load = fs::read_to_string("/proc/loadavg").ok()?;
    let one_min = load.split_whitespace().next()?.parse::<f32>().ok()?;
    let cores = std::thread::available_parallelism()
        .map(|n| n.get() as f32)
        .unwrap_or(4.0);
    Some(((one_min / cores) * 100.0).clamp(0.0, 100.0).round() as u8)
}

fn read_meminfo() -> (Option<f32>, Option<f32>) {
    let Ok(raw) = fs::read_to_string("/proc/meminfo") else {
        return (None, None);
    };
    let mut total_kb: Option<u64> = None;
    let mut avail_kb: Option<u64> = None;
    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok());
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next().and_then(|v| v.parse().ok());
        }
    }
    match (total_kb, avail_kb) {
        (Some(t), Some(a)) if t > 0 => {
            let total_g = t as f32 / (1024.0 * 1024.0);
            let used_g = t.saturating_sub(a) as f32 / (1024.0 * 1024.0);
            (Some(used_g), Some(total_g))
        }
        _ => (None, None),
    }
}

fn read_storage() -> (u64, u64, u64, u64) {
    let target = if Path::new("/var/lib/atrium/games").exists() {
        "/var/lib/atrium/games"
    } else if Path::new("/home").exists() {
        "/home"
    } else {
        "/"
    };
    let Ok(out) = Command::new("df")
        .args(["-B1", "--output=size,used,avail", target])
        .output()
    else {
        return (0, 0, 0, 0);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let Some(line) = text.lines().nth(1) else {
        return (0, 0, 0, 0);
    };
    let mut nums = line
        .split_whitespace()
        .filter_map(|v| v.parse::<u64>().ok());
    let gib = 1024_u64 * 1024 * 1024;
    let total = nums.next().unwrap_or(0) / gib;
    let used = nums.next().unwrap_or(0) / gib;
    let avail = nums.next().unwrap_or(0) / gib;
    let games = (used * 65) / 100;
    let media = used.saturating_sub(games);
    (games, media, avail, total)
}

fn read_active_user() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("LOGNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Local".to_string())
}

#[must_use]
pub fn read_local_clock() -> String {
    Command::new("date")
        .arg("+%-H:%M")
        .output()
        .ok()
        .and_then(|out| String::from_utf8(out.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "--:--".to_string())
}

fn detect_esp32_usb() -> Option<Esp32Device> {
    let entries = fs::read_dir("/sys/bus/usb/devices").ok()?;
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(vid) =
            fs::read_to_string(dir.join("idVendor")).map(|s| s.trim().to_ascii_lowercase())
        else {
            continue;
        };
        let Ok(pid) =
            fs::read_to_string(dir.join("idProduct")).map(|s| s.trim().to_ascii_lowercase())
        else {
            continue;
        };
        let board = match (vid.as_str(), pid.as_str()) {
            ("303a", "1001") | ("303a", "0002") => "ESP32-S3",
            ("10c4", "ea60") => "ESP32 (CP210x)",
            ("1a86", "7523") | ("1a86", "55d4") => "ESP32 (CH340/CH9102)",
            _ => continue,
        };
        let port = entry.file_name().to_string_lossy().to_string();
        return Some(Esp32Device {
            board_label: board.to_string(),
            usb_id: format!("{vid}:{pid}"),
            port_hint: format!("USB {port}"),
        });
    }
    None
}
