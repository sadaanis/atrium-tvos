//! RPCS3 local trophy scanner (`TROPCONF.SFM` XML + `TROPUSR.DAT` binary unlock table).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use atrium_db::AchievementRecord;

/// Parsed trophy definition from `TROPCONF.SFM`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rpcs3TrophyDef {
    pub id: u32,
    pub title: String,
    pub description: String,
}

fn extract_tag(block: &str, tag: &str) -> String {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let Some(start) = block.find(&open) else {
        return String::new();
    };
    let rest = &block[start + open.len()..];
    let Some(end) = rest.find(&close) else {
        return String::new();
    };
    rest[..end]
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

/// Pure-Rust parser for RPCS3 `TROPCONF.SFM` trophy definition XML.
#[must_use]
pub fn parse_tropconf_sfm(xml: &str) -> Vec<Rpcs3TrophyDef> {
    let mut out = Vec::new();
    let mut cursor = xml;
    while let Some(idx) = cursor.find("<trophy ") {
        let after = &cursor[idx + "<trophy ".len()..];
        let Some(gt) = after.find('>') else {
            break;
        };
        let attrs = &after[..gt];
        let id = attrs
            .find("id=\"")
            .and_then(|p| {
                let s = &attrs[p + 4..];
                let q = s.find('"')?;
                s[..q].parse::<u32>().ok()
            })
            .unwrap_or(u32::MAX);
        let body_start = &after[gt + 1..];
        let Some(close_idx) = body_start.find("</trophy>") else {
            break;
        };
        let body = &body_start[..close_idx];
        if id != u32::MAX {
            let title = extract_tag(body, "name");
            let description = extract_tag(body, "detail");
            out.push(Rpcs3TrophyDef {
                id,
                title: if title.is_empty() {
                    format!("Trophy #{id}")
                } else {
                    title
                },
                description,
            });
        }
        cursor = &body_start[close_idx + "</trophy>".len()..];
    }
    out
}

/// Pure-Rust parser for RPCS3 `TROPUSR.DAT` binary unlock state (section type `6`).
/// Returns a map of `trophy_id -> optional_unlock_unix_secs`.
#[must_use]
pub fn parse_tropusr_dat(bytes: &[u8]) -> HashMap<u32, Option<i64>> {
    let mut unlocked = HashMap::new();
    // TROPUSR.DAT header is at least 48 bytes; magic = 0x818F54AD (big-endian).
    if bytes.len() < 48 {
        return unlocked;
    }
    let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    if magic != 0x818F_54AD {
        return unlocked;
    }
    let mut offset = 48usize;
    while offset + 16 <= bytes.len() {
        let entry_type = u32::from_be_bytes([
            bytes[offset],
            bytes[offset + 1],
            bytes[offset + 2],
            bytes[offset + 3],
        ]);
        let entry_size = u32::from_be_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        offset += 16;
        if entry_size == 0 || offset + entry_size > bytes.len() {
            break;
        }
        // Section type 6 contains unlock records (minimum 0x20 bytes each).
        if entry_type == 6 && entry_size >= 0x20 {
            let payload = &bytes[offset..offset + entry_size];
            let trophy_id = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            let state = u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]);
            if state != 0 {
                // PS3 tick timestamp stored as big-endian u64 microseconds at 0x18 if present.
                let ts = if payload.len() >= 0x20 {
                    let raw = u64::from_be_bytes([
                        payload[24],
                        payload[25],
                        payload[26],
                        payload[27],
                        payload[28],
                        payload[29],
                        payload[30],
                        payload[31],
                    ]);
                    // Convert rough Unix seconds if non-zero and in plausible epoch range.
                    let secs = i64::try_from(raw / 1_000_000).unwrap_or(0);
                    (secs > 1_000_000_000 && secs < 4_000_000_000).then_some(secs)
                } else {
                    None
                };
                unlocked.insert(trophy_id, ts);
            }
        }
        offset += entry_size;
    }
    unlocked
}

fn scan_trophy_root(root: &Path, out: &mut Vec<AchievementRecord>) {
    let Ok(homes) = fs::read_dir(root) else {
        return;
    };
    for home in homes.flatten() {
        let trophy_root = home.path().join("trophy");
        let Ok(dirs) = fs::read_dir(&trophy_root) else {
            continue;
        };
        for dir in dirs.flatten() {
            let path = dir.path();
            if !path.is_dir() {
                continue;
            }
            let conf_path = path.join("TROPCONF.SFM");
            let Ok(xml) = fs::read_to_string(&conf_path) else {
                continue;
            };
            let defs = parse_tropconf_sfm(&xml);
            if defs.is_empty() {
                continue;
            }
            let unlocked_map = fs::read(path.join("TROPUSR.DAT"))
                .map(|b| parse_tropusr_dat(&b))
                .unwrap_or_default();
            let dir_name = dir.file_name().to_string_lossy().to_string();
            let game_key = format!("rpcs3:{dir_name}");
            for def in defs {
                let ts_opt = unlocked_map.get(&def.id).copied();
                out.push(AchievementRecord {
                    game_key: game_key.clone(),
                    platform: "rpcs3".to_string(),
                    achievement_id: format!("{:03}", def.id),
                    title: def.title,
                    description: def.description,
                    unlocked: ts_opt.is_some(),
                    unlocked_at: ts_opt.flatten(),
                    icon_url: None,
                });
            }
        }
    }
}

/// Scans native and Flatpak RPCS3 trophy directories into unified achievement records.
#[must_use]
pub fn sync_rpcs3_trophies() -> Vec<AchievementRecord> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let roots = [
        home.join(".config/rpcs3/dev_hdd0/home"),
        home.join(".var/app/net.rpcs3.RPCS3/config/rpcs3/dev_hdd0/home"),
    ];
    let mut out = Vec::new();
    for root in roots {
        if root.is_dir() {
            scan_trophy_root(&root, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tropconf_and_tropusr_fixtures() {
        let sfm = r#"
        <trophyconf>
          <trophy id="000" hidden="no" ttype="B">
            <name>First Step</name>
            <detail>Complete the prologue.</detail>
          </trophy>
          <trophy id="001" hidden="no" ttype="S">
            <name>Veteran &amp; Hero</name>
            <detail>Clear chapter 5.</detail>
          </trophy>
        </trophyconf>"#;
        let defs = parse_tropconf_sfm(sfm);
        assert_eq!(defs.len(), 2);
        assert_eq!(defs[0].id, 0);
        assert_eq!(defs[0].title, "First Step");
        assert_eq!(defs[1].title, "Veteran & Hero");

        // Build synthetic TROPUSR.DAT with magic + one unlocked section type 6 record.
        let mut buf = vec![0u8; 48];
        buf[0..4].copy_from_slice(&0x818F_54ADu32.to_be_bytes());
        buf.extend_from_slice(&6u32.to_be_bytes()); // type = 6
        buf.extend_from_slice(&32u32.to_be_bytes()); // size = 32
        buf.extend_from_slice(&0u64.to_be_bytes()); // reserved
        let mut rec = vec![0u8; 32];
        rec[0..4].copy_from_slice(&1u32.to_be_bytes()); // trophy_id = 1
        rec[16..20].copy_from_slice(&1u32.to_be_bytes()); // unlocked = 1
        let ts_us: u64 = 1_700_000_000u64 * 1_000_000;
        rec[24..32].copy_from_slice(&ts_us.to_be_bytes());
        buf.extend_from_slice(&rec);

        let unlocked = parse_tropusr_dat(&buf);
        assert!(!unlocked.contains_key(&0));
        assert_eq!(unlocked.get(&1), Some(&Some(1_700_000_000)));
    }
}
