//! ROM Scanner, region tag parser, multi-disc grouper, Libretro box-art URL
//! generator, and LaunchBox / Hydra rematch search.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EmulatorsConfig {
    pub rom_root: String,
}

#[must_use]
pub fn default_rom_root() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join("Games/ROMs")
}

#[must_use]
pub fn emulators_config_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium/emulators.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config/atrium/emulators.json")
}

#[must_use]
pub fn load_rom_root() -> PathBuf {
    fs::read_to_string(emulators_config_path())
        .ok()
        .and_then(|s| serde_json::from_str::<EmulatorsConfig>(&s).ok())
        .map(|c| c.rom_root)
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(default_rom_root)
}

pub fn save_rom_root(path: &Path) -> Result<(), String> {
    let cfg_path = emulators_config_path();
    if let Some(parent) = cfg_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let body = serde_json::to_string_pretty(&EmulatorsConfig {
        rom_root: path.display().to_string(),
    })
    .map_err(|e| e.to_string())?;
    fs::write(&cfg_path, body).map_err(|e| e.to_string())?;
    Ok(())
}

/// One physical disc/file inside a grouped ROM entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscEntry {
    pub index: u32,
    pub label: String,
    pub path: String,
}

/// Grouped classic title (single or multi-disc).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedRomGroup {
    pub id: String,
    pub system: String,
    pub emulator_id: String,
    pub title: String,
    pub region: Option<String>,
    pub discs: Vec<DiscEntry>,
    pub box_art_url: String,
}

/// Parsed filename components for grouping and matching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRomName {
    pub title: String,
    pub region: Option<String>,
    pub disc: Option<u32>,
}

/// Extracts base title, `(Region)` tag, and `(Disc N)` index from a ROM filename.
#[must_use]
pub fn parse_rom_filename(filename: &str) -> ParsedRomName {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(filename);

    let mut region: Option<String> = None;
    let mut disc: Option<u32> = None;
    let mut cleaned = String::with_capacity(stem.len());

    let mut i = 0;
    let bytes = stem.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'('
            && let Some(end_rel) = stem[i + 1..].find(')')
        {
            let tag = stem[i + 1..i + 1 + end_rel].trim();
            let low = tag.to_ascii_lowercase();
            if let Some(rest) = low
                .strip_prefix("disc ")
                .or_else(|| low.strip_prefix("disk "))
                .or_else(|| low.strip_prefix("cd"))
            {
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                if let Ok(n) = digits.parse::<u32>() {
                    disc = Some(n);
                }
            } else if region.is_none()
                && [
                    "usa", "europe", "japan", "world", "eur", "jpn", "uk", "asia", "en,",
                ]
                .iter()
                .any(|k| low.contains(k))
            {
                region = Some(tag.to_string());
            }
            i = i + 1 + end_rel + 1;
            continue;
        }
        if bytes[i] == b'['
            && let Some(end_rel) = stem[i + 1..].find(']')
        {
            i = i + 1 + end_rel + 1;
            continue;
        }
        if let Some(ch) = stem[i..].chars().next() {
            cleaned.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    let title = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    ParsedRomName {
        title: if title.is_empty() {
            stem.to_string()
        } else {
            title
        },
        region,
        disc,
    }
}

/// Maps a ROM system folder name to `(emulator_id, libretro_playlist_name, valid_exts)`.
#[must_use]
pub fn system_spec(sys_dir: &str) -> Option<(&'static str, &'static str, &'static [&'static str])> {
    match sys_dir.to_ascii_lowercase().as_str() {
        "ps1" | "psx" => Some((
            "duckstation",
            "Sony - PlayStation",
            &[".cue", ".chd", ".pbp", ".iso", ".bin", ".m3u"],
        )),
        "ps2" => Some((
            "pcsx2",
            "Sony - PlayStation 2",
            &[".iso", ".chd", ".cso", ".zso", ".gz", ".cue"],
        )),
        "ps3" => Some(("rpcs3", "Sony - PlayStation 3", &[".iso", ".pkg", ".elf"])),
        "ps4" => Some(("shadps4", "Sony - PlayStation 4", &[".pkg"])),
        "psp" => Some((
            "ppsspp",
            "Sony - PlayStation Portable",
            &[".iso", ".cso", ".chd", ".pbp"],
        )),
        "gc" | "gamecube" => Some((
            "dolphin",
            "Nintendo - GameCube",
            &[".iso", ".rvz", ".gcm", ".gcz", ".ciso"],
        )),
        "wii" => Some((
            "dolphin",
            "Nintendo - Wii",
            &[".iso", ".rvz", ".wbfs", ".wad"],
        )),
        "nes" => Some((
            "retroarch",
            "Nintendo - Nintendo Entertainment System",
            &[".nes", ".zip", ".7z"],
        )),
        "snes" => Some((
            "retroarch",
            "Nintendo - Super Nintendo Entertainment System",
            &[".sfc", ".smc", ".zip", ".7z"],
        )),
        "n64" => Some((
            "retroarch",
            "Nintendo - Nintendo 64",
            &[".z64", ".n64", ".v64", ".zip"],
        )),
        "gb" => Some(("retroarch", "Nintendo - Game Boy", &[".gb", ".zip"])),
        "gbc" => Some(("retroarch", "Nintendo - Game Boy Color", &[".gbc", ".zip"])),
        "gba" => Some((
            "retroarch",
            "Nintendo - Game Boy Advance",
            &[".gba", ".zip"],
        )),
        "genesis" | "megadrive" => Some((
            "retroarch",
            "Sega - Mega Drive - Genesis",
            &[".md", ".bin", ".gen", ".zip"],
        )),
        "saturn" => Some(("retroarch", "Sega - Saturn", &[".cue", ".chd", ".iso"])),
        "dreamcast" => Some((
            "retroarch",
            "Sega - Dreamcast",
            &[".cdi", ".gdi", ".chd", ".cue"],
        )),
        _ => None,
    }
}

/// Builds a Libretro CDN Named_Boxarts thumbnail URL for a ROM title.
#[must_use]
pub fn libretro_boxart_url(system: &str, title: &str) -> String {
    let playlist = system_spec(system).map_or("Sony - PlayStation", |(_, p, _)| p);
    let sanitized: String = title
        .chars()
        .map(|c| match c {
            '&' | '*' | '/' | ':' | '`' | '<' | '>' | '?' | '\\' | '|' => '_',
            _ => c,
        })
        .collect();
    let p_enc = url::form_urlencoded::byte_serialize(playlist.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    let t_enc = url::form_urlencoded::byte_serialize(sanitized.as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    format!("https://thumbnails.libretro.com/{p_enc}/Named_Boxarts/{t_enc}.png")
}

/// Scans `root/<system>/` subdirectories and groups multi-disc titles into single entries.
#[must_use]
pub fn scan_rom_root(root: &Path) -> Vec<ScannedRomGroup> {
    let Ok(sys_entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut groups: BTreeMap<(String, String), ScannedRomGroup> = BTreeMap::new();

    for sys_entry in sys_entries.flatten() {
        let sys_dir = sys_entry.path();
        if !sys_dir.is_dir() {
            continue;
        }
        let sys_name = sys_entry.file_name().to_string_lossy().to_ascii_lowercase();
        let Some((emu_id, _, valid_exts)) = system_spec(&sys_name) else {
            continue;
        };

        let mut files = Vec::new();
        collect_files(&sys_dir, 2, &mut files);
        let cue_stems: HashSet<String> = files
            .iter()
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("cue"))
            })
            .filter_map(|p| {
                p.file_stem()
                    .and_then(|s| s.to_str())
                    .map(str::to_ascii_lowercase)
            })
            .collect();

        for file in files {
            let ext_dot = file
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| format!(".{}", e.to_ascii_lowercase()))
                .unwrap_or_default();
            if !valid_exts.contains(&ext_dot.as_str()) {
                continue;
            }
            // Skip raw `.bin` tracks when a sibling `.cue` sheet exists.
            if ext_dot == ".bin"
                && let Some(stem) = file.file_stem().and_then(|s| s.to_str())
                && cue_stems.contains(&stem.to_ascii_lowercase())
            {
                continue;
            }
            let fname = file
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            let parsed = parse_rom_filename(fname);
            let norm_key = parsed.title.to_ascii_lowercase();
            let disc_num = parsed.disc.unwrap_or(1);
            let disc_label = match parsed.disc {
                Some(n) => format!("Disc {n}"),
                None => "Disc 1".to_string(),
            };
            let slug: String = norm_key
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let group_id = format!("{sys_name}:{slug}");
            let entry = groups
                .entry((sys_name.clone(), norm_key))
                .or_insert_with(|| ScannedRomGroup {
                    id: group_id,
                    system: sys_name.clone(),
                    emulator_id: emu_id.to_string(),
                    title: parsed.title.clone(),
                    region: parsed.region.clone(),
                    discs: Vec::new(),
                    box_art_url: libretro_boxart_url(&sys_name, &parsed.title),
                });
            entry.discs.push(DiscEntry {
                index: disc_num,
                label: disc_label,
                path: file.display().to_string(),
            });
        }
    }

    let mut out: Vec<ScannedRomGroup> = groups.into_values().collect();
    for g in &mut out {
        g.discs.sort_by_key(|d| d.index);
    }
    out
}

fn collect_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            out.push(p);
        } else if p.is_dir() && depth > 0 {
            collect_files(&p, depth - 1, out);
        }
    }
}

/// Candidate match returned for `"Rematch Game"`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RomMatchCandidate {
    pub title: String,
    pub platform: String,
    pub box_art_url: String,
    pub launchbox_id: Option<String>,
}

/// Searches Hydra Catalogue / LaunchBox metadata for a ROM rematch.
pub async fn rematch_rom_search(
    client: &reqwest::Client,
    query: &str,
    system: &str,
) -> Vec<RomMatchCandidate> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let url = format!(
        "https://hydra-api-us-east-1.losbroxas.org/catalogue/search?title={}&take=6",
        url::form_urlencoded::byte_serialize(q.as_bytes()).collect::<String>()
    );
    let mut out = Vec::new();
    if let Ok(resp) = client
        .get(&url)
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        && resp.status().is_success()
        && let Ok(arr) = resp.json::<Vec<Value>>().await
    {
        for item in arr.iter().take(6) {
            let Some(title) = item["title"].as_str() else {
                continue;
            };
            let cover = item["libraryImageUrl"]
                .as_str()
                .or_else(|| item["coverImageUrl"].as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| libretro_boxart_url(system, title));
            out.push(RomMatchCandidate {
                title: title.to_string(),
                platform: system.to_ascii_uppercase(),
                box_art_url: cover,
                launchbox_id: item["objectId"].as_str().map(ToString::to_string),
            });
        }
    }
    if out.is_empty() {
        out.push(RomMatchCandidate {
            title: q.to_string(),
            platform: system.to_ascii_uppercase(),
            box_art_url: libretro_boxart_url(system, q),
            launchbox_id: None,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_region_and_groups_multidisc_roms() -> Result<(), String> {
        let p = parse_rom_filename("Final Fantasy VII (USA) (Disc 2).chd");
        assert_eq!(p.title, "Final Fantasy VII");
        assert_eq!(p.region.as_deref(), Some("USA"));
        assert_eq!(p.disc, Some(2));

        let root = std::env::temp_dir().join(format!("atrium-roms-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let ps1 = root.join("ps1");
        fs::create_dir_all(&ps1).map_err(|e| e.to_string())?;
        fs::write(ps1.join("Final Fantasy VII (USA) (Disc 3).chd"), b"3")
            .map_err(|e| e.to_string())?;
        fs::write(ps1.join("Final Fantasy VII (USA) (Disc 1).chd"), b"1")
            .map_err(|e| e.to_string())?;
        fs::write(ps1.join("Final Fantasy VII (USA) (Disc 2).chd"), b"2")
            .map_err(|e| e.to_string())?;
        fs::write(ps1.join("Crash.cue"), b"cue").map_err(|e| e.to_string())?;
        fs::write(ps1.join("Crash.bin"), b"bin").map_err(|e| e.to_string())?;

        let scanned = scan_rom_root(&root);
        let _ = fs::remove_dir_all(&root);

        assert_eq!(scanned.len(), 2);
        let ff7 = scanned
            .iter()
            .find(|g| g.title == "Final Fantasy VII")
            .ok_or_else(|| "ff7 missing".to_string())?;
        assert_eq!(ff7.discs.len(), 3);
        assert_eq!(ff7.discs[0].index, 1);
        assert_eq!(ff7.discs[2].index, 3);
        assert!(ff7.box_art_url.contains("Named_Boxarts"));
        Ok(())
    }

    #[test]
    fn generates_sanitized_libretro_boxart_url() {
        let url = libretro_boxart_url("ps2", "Ratchet & Clank: Up Your Arsenal");
        assert!(url.contains("Sony%20-%20PlayStation%202"));
        assert!(url.contains("Ratchet%20_%20Clank_%20Up%20Your%20Arsenal.png"));
    }
}
