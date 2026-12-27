//! shadPS4 local trophy XML scanner.

use std::fs;
use std::path::{Path, PathBuf};

use atrium_db::AchievementRecord;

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
        .trim()
        .to_string()
}

fn extract_attr(attrs: &str, key: &str) -> Option<String> {
    let needle = format!("{key}=\"");
    let start = attrs.find(&needle)?;
    let rest = &attrs[start + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Pure-Rust parser for shadPS4 trophy XML (`id`, `unlockstate`, `timestamp`, `<name>`, `<detail>`).
#[must_use]
pub fn parse_shadps4_trophy_xml(xml: &str, title_id: &str) -> Vec<AchievementRecord> {
    let mut out = Vec::new();
    let game_key = format!("shadps4:{title_id}");
    let mut cursor = xml;
    while let Some(idx) = cursor.find("<trophy ") {
        let after = &cursor[idx + "<trophy ".len()..];
        let Some(gt) = after.find('>') else {
            break;
        };
        let attrs = &after[..gt];
        let id = extract_attr(attrs, "id").unwrap_or_default();
        let unlocked = extract_attr(attrs, "unlockstate")
            .is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
        let ts = extract_attr(attrs, "timestamp")
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|&v| v > 0);
        let body_start = &after[gt + 1..];
        let Some(close_idx) = body_start.find("</trophy>") else {
            break;
        };
        let body = &body_start[..close_idx];
        if !id.is_empty() {
            let title = extract_tag(body, "name");
            let description = extract_tag(body, "detail");
            out.push(AchievementRecord {
                game_key: game_key.clone(),
                platform: "shadps4".to_string(),
                achievement_id: id.clone(),
                title: if title.is_empty() {
                    format!("Trophy #{id}")
                } else {
                    title
                },
                description,
                unlocked,
                unlocked_at: if unlocked { ts } else { None },
                icon_url: None,
            });
        }
        cursor = &body_start[close_idx + "</trophy>".len()..];
    }
    out
}

fn scan_root(root: &Path, out: &mut Vec<AchievementRecord>) {
    let Ok(homes) = fs::read_dir(root) else {
        return;
    };
    for home in homes.flatten() {
        let trophy_root = home.path().join("trophy");
        let Ok(entries) = fs::read_dir(&trophy_root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let title_id = entry.file_name().to_string_lossy().to_string();
                let xml_path = path.join("Xml/TROP.XML");
                if let Ok(xml) = fs::read_to_string(&xml_path) {
                    out.extend(parse_shadps4_trophy_xml(&xml, &title_id));
                }
            } else if path.extension().and_then(|e| e.to_str()) == Some("xml") {
                let title_id = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("PS4")
                    .to_string();
                if let Ok(xml) = fs::read_to_string(&path) {
                    out.extend(parse_shadps4_trophy_xml(&xml, &title_id));
                }
            }
        }
    }
}

/// Scans native and Flatpak shadPS4 trophy XML directories.
#[must_use]
pub fn sync_shadps4_trophies() -> Vec<AchievementRecord> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let roots = [
        home.join(".local/share/shadPS4/user/home"),
        home.join(".var/app/net.shadps4.shadPS4/data/shadPS4/user/home"),
    ];
    let mut out = Vec::new();
    for root in roots {
        if root.is_dir() {
            scan_root(&root, &mut out);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shadps4_trophy_xml_fixture() {
        let xml = r#"
        <trophyconf>
          <trophy id="000" unlockstate="true" timestamp="1710000100">
            <name>Blood Hunter</name>
            <detail>Defeat the first boss.</detail>
          </trophy>
          <trophy id="001" unlockstate="false" timestamp="0">
            <name>True Ending</name>
            <detail>Finish the final ritual.</detail>
          </trophy>
        </trophyconf>"#;
        let items = parse_shadps4_trophy_xml(xml, "CUSA03173");
        assert_eq!(items.len(), 2);
        assert!(items[0].unlocked);
        assert_eq!(items[0].unlocked_at, Some(1710000100));
        assert!(!items[1].unlocked);
        assert_eq!(items[1].game_key, "shadps4:CUSA03173");
    }
}
