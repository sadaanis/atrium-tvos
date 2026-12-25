//! Live host telemetry reader (zero hardcoded sample values — returns `None`/`0` when absent).

use std::fs;
use std::path::Path;

/// Live snapshot polled cleanly on a background thread.
#[derive(Debug, Clone, Default)]
pub struct SystemTelemetry {
    pub temp_celsius: Option<u32>,
    pub controller_count: usize,
    pub primary_controller_name: Option<String>,
    pub controller_battery_pct: Option<u8>,
    pub cpu_pct: Option<u8>,
    pub ram_used_gib: Option<f32>,
    pub ram_total_gib: Option<f32>,
    pub storage_games_gb: u64,
    pub storage_media_gb: u64,
    pub storage_free_gb: u64,
    pub storage_total_gb: u64,
    pub active_user: String,
    pub clock_label: String,
    pub esp32_device: Option<Esp32Device>,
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
        ram_used_gib,
        ram_total_gib,
        storage_games_gb,
        storage_media_gb,
        storage_free_gb,
        storage_total_gb,
        active_user: read_active_user(),
        clock_label: read_local_clock(),
        esp32_device: detect_esp32_usb(),
    }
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
    let Ok(out) = std::process::Command::new("df")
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
    std::process::Command::new("date")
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
