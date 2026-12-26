//! Phase 6 — Hydra JSON Download Sources Engine, URI Handler (`hydralauncher://` & `atrium://`),
//! and Download Options Title Matcher backed by crash-safe `atrium.db`.
//!
//! Strictly local matching: source URLs and mirror links are stored only in
//! `$XDG_DATA_HOME/atrium/atrium.db` and matched against game titles locally.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use atrium_db::{AtriumDb, DownloadSourceEntryRecord, DownloadSourceRecord};
use serde::{Deserialize, Serialize};

use crate::detail_api;

/// Exact Hydra JSON download source feed schema.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HydraSourceFeed {
    pub name: String,
    #[serde(default)]
    pub downloads: Vec<HydraFeedDownload>,
}

/// One downloadable release item inside a Hydra JSON source feed.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct HydraFeedDownload {
    pub title: String,
    #[serde(rename = "fileSize", default)]
    pub file_size: Option<String>,
    #[serde(default)]
    pub uris: Vec<String>,
    #[serde(rename = "uploadDate", default)]
    pub upload_date: Option<String>,
}

/// Built-in official catalog source metadata displayed alongside user JSON feeds.
#[derive(Debug, Clone, Copy)]
pub struct BuiltinSourceInfo {
    pub name: &'static str,
    pub badge: &'static str,
    pub description: &'static str,
    pub icon_name: &'static str,
}

pub const BUILTIN_OFFICIAL_SOURCES: &[BuiltinSourceInfo] = &[
    BuiltinSourceInfo {
        name: "Steam Store",
        badge: "Official",
        description: "Featured catalog, Big Picture launch, and live manifest download polling.",
        icon_name: "steam",
    },
    BuiltinSourceInfo {
        name: "Epic Games Store",
        badge: "Official",
        description: "Live Epic storefront promotions and weekly free games catalog.",
        icon_name: "epic",
    },
    BuiltinSourceInfo {
        name: "Flathub API v2",
        badge: "Official",
        description: "Verified Flatpak applications with streaming transaction progress.",
        icon_name: "library",
    },
    BuiltinSourceInfo {
        name: "Atrium Essentials",
        badge: "Built-in",
        description: "Living-room media, controller tools, and Hydra Catalogue metadata.",
        icon_name: "store",
    },
];

/// Classified mirror protocol/hoster for UI badges and download routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MirrorProtocol {
    Torrent,
    PixelDrain,
    Gofile,
    MediaFire,
    FuckingFast,
    Rootz,
    ArchiveOrg,
    OneFichier,
    DirectHttp,
    Unsupported,
}

impl MirrorProtocol {
    #[must_use]
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::Torrent => "Torrent",
            Self::PixelDrain => "PixelDrain",
            Self::Gofile => "Gofile",
            Self::MediaFire => "MediaFire",
            Self::FuckingFast => "FuckingFast",
            Self::Rootz => "Rootz",
            Self::ArchiveOrg => "Archive.org",
            Self::OneFichier => "Debrid",
            Self::DirectHttp => "Direct HTTP",
            Self::Unsupported => "Unsupported",
        }
    }

    #[must_use]
    pub const fn is_supported(self, has_debrid: bool) -> bool {
        match self {
            Self::Unsupported => false,
            Self::OneFichier => has_debrid,
            _ => true,
        }
    }
}

/// Classifies a single URI string using the same host rules as `atrium-tvd`.
#[must_use]
pub fn classify_mirror(uri: &str) -> MirrorProtocol {
    let trimmed = uri.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("magnet:?") {
        return MirrorProtocol::Torrent;
    }
    let Ok(parsed) = reqwest::Url::parse(trimmed) else {
        return MirrorProtocol::Unsupported;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return MirrorProtocol::Unsupported;
    }
    let path_low = parsed.path().to_ascii_lowercase();
    if path_low.ends_with(".torrent") {
        return MirrorProtocol::Torrent;
    }
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    let host_is = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    if host_is("pixeldrain.com") || host_is("pixeldrain.net") {
        MirrorProtocol::PixelDrain
    } else if host_is("gofile.io") {
        MirrorProtocol::Gofile
    } else if host_is("mediafire.com") {
        MirrorProtocol::MediaFire
    } else if host_is("fuckingfast.co") || host_is("fuckingfast.net") {
        MirrorProtocol::FuckingFast
    } else if host_is("rootz.so") {
        MirrorProtocol::Rootz
    } else if host_is("archive.org") {
        MirrorProtocol::ArchiveOrg
    } else if host_is("1fichier.com") {
        MirrorProtocol::OneFichier
    } else if [
        ".7z", ".zip", ".rar", ".tar", ".gz", ".xz", ".iso", ".bin", ".exe", ".msi", ".pkg",
        ".chd", ".001",
    ]
    .iter()
    .any(|ext| path_low.ends_with(ext))
        || path_low.contains(".part")
    {
        MirrorProtocol::DirectHttp
    } else {
        MirrorProtocol::Unsupported
    }
}

/// Matched download option rendered inside Game Detail's `Download Options` modal.
#[derive(Debug, Clone)]
pub struct MatchedDownloadOption {
    pub source_name: String,
    pub release_title: String,
    pub file_size: String,
    pub upload_date: String,
    pub protocol: MirrorProtocol,
    pub hoster_badge: String,
    pub part_count: usize,
    pub uris: Vec<String>,
}

/// Validates and parses an exact Hydra JSON download source payload.
pub fn parse_hydra_source_json(raw: &str) -> Result<HydraSourceFeed, String> {
    let feed: HydraSourceFeed =
        serde_json::from_str(raw).map_err(|e| format!("Invalid Hydra source JSON: {e}"))?;
    if feed.name.trim().is_empty() {
        return Err("Download source JSON is missing a non-empty `name` field".to_string());
    }
    Ok(feed)
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3])
            && let Ok(val) = u8::from_str_radix(hex, 16)
        {
            out.push(val);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Parses `hydralauncher://install-source?urls=<u1>,<u2>` or `atrium://install-source?urls=...`
/// into a deduplicated list of HTTP(S) source URLs.
#[must_use]
pub fn parse_install_source_uri(uri: &str) -> Vec<String> {
    let trimmed = uri.trim();
    let lower = trimmed.to_ascii_lowercase();
    let is_scheme = lower.starts_with("hydralauncher://") || lower.starts_with("atrium://");
    if !is_scheme {
        return Vec::new();
    }
    let Some((_, query)) = trimmed.split_once('?') else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for pair in query.split('&') {
        let Some((k, v)) = pair.split_once('=') else {
            continue;
        };
        if k.eq_ignore_ascii_case("urls") || k.eq_ignore_ascii_case("url") {
            let decoded = percent_decode(v);
            for part in decoded.split(',') {
                let candidate = percent_decode(part.trim());
                let c_trim = candidate.trim();
                let c_low = c_trim.to_ascii_lowercase();
                if (c_low.starts_with("https://") || c_low.starts_with("http://"))
                    && seen.insert(c_trim.to_string())
                {
                    out.push(c_trim.to_string());
                }
            }
        }
    }
    out
}

/// Generates a stable short ID for a download source URL.
#[must_use]
pub fn source_id_from_url(url: &str) -> String {
    let normalized = url.trim().to_ascii_lowercase();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in normalized.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("src-{hash:016x}")
}

/// Converts a parsed `HydraSourceFeed` into `atrium_db::DownloadSourceEntryRecord` rows.
#[must_use]
pub fn feed_to_db_entries(
    source_id: &str,
    feed: &HydraSourceFeed,
) -> Vec<DownloadSourceEntryRecord> {
    let mut out = Vec::with_capacity(feed.downloads.len());
    for dl in &feed.downloads {
        let raw_title = dl.title.trim();
        if raw_title.is_empty() || dl.uris.is_empty() {
            continue;
        }
        let normalized_title = detail_api::normalize_title(raw_title);
        if normalized_title.is_empty() {
            continue;
        }
        let uris_json = serde_json::to_string(&dl.uris).unwrap_or_else(|_| "[]".to_string());
        out.push(DownloadSourceEntryRecord {
            source_id: source_id.to_string(),
            normalized_title,
            raw_title: raw_title.to_string(),
            file_size: dl.file_size.clone(),
            upload_date: dl.upload_date.clone(),
            uris_json,
        });
    }
    out
}

/// Matches a game title against enabled download sources inside `db`, filtering unsupported
/// hosters and grouping multi-part `uris[]` arrays into one unified option each.
#[must_use]
pub fn match_options_in_db(
    db: &AtriumDb,
    title: &str,
    has_debrid: bool,
) -> Vec<MatchedDownloadOption> {
    let norm = detail_api::normalize_title(title);
    if norm.is_empty() {
        return Vec::new();
    }
    let Ok(rows) = db.list_download_options_for_title(&norm) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (source_name, rec) in rows {
        let Ok(raw_uris) = serde_json::from_str::<Vec<String>>(&rec.uris_json) else {
            continue;
        };
        let supported: Vec<String> = raw_uris
            .into_iter()
            .filter(|u| classify_mirror(u).is_supported(has_debrid))
            .collect();
        if supported.is_empty() {
            continue;
        }
        let protocol = classify_mirror(&supported[0]);
        let hoster_badge = if has_debrid && matches!(protocol, MirrorProtocol::OneFichier) {
            "Debrid".to_string()
        } else {
            protocol.badge_label().to_string()
        };
        let upload_date = rec
            .upload_date
            .as_deref()
            .map(|d| d.chars().take(10).collect::<String>())
            .unwrap_or_default();
        out.push(MatchedDownloadOption {
            source_name,
            release_title: rec.raw_title,
            file_size: rec.file_size.unwrap_or_else(|| "Unknown".to_string()),
            upload_date,
            protocol,
            hoster_badge,
            part_count: supported.len(),
            uris: supported,
        });
    }
    out
}

/// Lists all persisted user download sources from `atrium.db`.
#[must_use]
pub fn list_sources() -> Vec<DownloadSourceRecord> {
    let Ok((db, _)) = AtriumDb::open_default() else {
        return Vec::new();
    };
    db.list_download_sources().unwrap_or_default()
}

/// Queries live matched download options for `title` from `atrium.db`.
#[must_use]
pub fn query_download_options(title: &str, has_debrid: bool) -> Vec<MatchedDownloadOption> {
    let Ok((db, _)) = AtriumDb::open_default() else {
        return Vec::new();
    };
    match_options_in_db(&db, title, has_debrid)
}

/// Adds (if missing) and fetches/indexes a Hydra JSON source URL into `atrium.db`.
pub async fn add_and_sync_source(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("https://") && !lower.starts_with("http://") {
        return Err("Download source URL must start with https:// or http://".to_string());
    }
    let id = source_id_from_url(trimmed);
    let (db, _) = AtriumDb::open_default().map_err(|e| e.to_string())?;
    let _ = db.upsert_download_source(&DownloadSourceRecord {
        id: id.clone(),
        name: trimmed.to_string(),
        url: trimmed.to_string(),
        enabled: true,
        status: "updating".to_string(),
        entry_count: 0,
        last_synced: None,
    });
    sync_source_into_db(&db, &id, trimmed).await
}

/// Re-syncs an existing source URL into `atrium.db`, recording `error`/`offline` on failure.
pub async fn sync_source(id: &str, url: &str) -> Result<String, String> {
    let (db, _) = AtriumDb::open_default().map_err(|e| e.to_string())?;
    let _ = db.update_download_source_status(id, "updating");
    sync_source_into_db(&db, id, url).await
}

async fn sync_source_into_db(db: &AtriumDb, id: &str, url: &str) -> Result<String, String> {
    let client = reqwest::Client::builder()
        .user_agent("AtriumTVOS/1.0")
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => {
            let _ = db.update_download_source_status(id, "offline");
            return Err(format!("Source unreachable (offline): {e}"));
        }
    };
    if !resp.status().is_success() {
        let _ = db.update_download_source_status(id, "error");
        return Err(format!("Source returned HTTP {}", resp.status()));
    }
    let raw = match resp.text().await {
        Ok(t) => t,
        Err(e) => {
            let _ = db.update_download_source_status(id, "error");
            return Err(format!("Failed to read source body: {e}"));
        }
    };
    let feed = match parse_hydra_source_json(&raw) {
        Ok(f) => f,
        Err(e) => {
            let _ = db.update_download_source_status(id, "error");
            return Err(e);
        }
    };
    let entries = feed_to_db_entries(id, &feed);
    let now = atrium_db::now_unix_secs();
    let count = entries.len();
    db.upsert_download_source(&DownloadSourceRecord {
        id: id.to_string(),
        name: feed.name.clone(),
        url: url.to_string(),
        enabled: true,
        status: "updating".to_string(),
        entry_count: i64::try_from(count).unwrap_or(0),
        last_synced: Some(now),
    })
    .map_err(|e| e.to_string())?;
    db.replace_source_entries(id, &entries, now)
        .map_err(|e| e.to_string())?;
    Ok(format!("Synced {} ({count} entries)", feed.name))
}

/// Syncs every enabled source concurrently.
pub async fn sync_all_sources() -> usize {
    let sources = list_sources();
    let mut synced = 0usize;
    for src in sources {
        if src.enabled && sync_source(&src.id, &src.url).await.is_ok() {
            synced += 1;
        }
    }
    synced
}

pub fn toggle_source(id: &str, enabled: bool) -> Result<(), String> {
    let (db, _) = AtriumDb::open_default().map_err(|e| e.to_string())?;
    db.set_download_source_enabled(id, enabled)
        .map_err(|e| e.to_string())
}

pub fn remove_source(id: &str) -> Result<(), String> {
    let (db, _) = AtriumDb::open_default().map_err(|e| e.to_string())?;
    db.delete_download_source(id).map_err(|e| e.to_string())
}

pub fn remove_all_sources() -> Result<(), String> {
    let (db, _) = AtriumDb::open_default().map_err(|e| e.to_string())?;
    db.clear_all_download_sources().map_err(|e| e.to_string())
}

/// Registers `~/.local/share/applications/atrium-shell.desktop` for `hydralauncher://` & `atrium://`.
pub fn install_user_uri_handler() -> Result<PathBuf, String> {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "/usr/bin/atrium-shell".to_string());
    let home = std::env::var("HOME").map_err(|_| "HOME not set".to_string())?;
    let apps_dir = PathBuf::from(home).join(".local/share/applications");
    fs::create_dir_all(&apps_dir).map_err(|e| e.to_string())?;
    let desktop_path = apps_dir.join("atrium-shell.desktop");
    let body = format!(
        "[Desktop Entry]\n\
         Name=Atrium TVOS Shell\n\
         Comment=Living-room console shell and Hydra Neo storefront\n\
         Exec={exe} --open-uri %u\n\
         Terminal=false\n\
         Type=Application\n\
         Categories=Game;Utility;\n\
         MimeType=x-scheme-handler/hydralauncher;x-scheme-handler/atrium;\n\
         StartupWMClass=atrium-shell\n"
    );
    fs::write(&desktop_path, body).map_err(|e| e.to_string())?;
    let _ = Command::new("xdg-mime")
        .args([
            "default",
            "atrium-shell.desktop",
            "x-scheme-handler/hydralauncher",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("xdg-mime")
        .args(["default", "atrium-shell.desktop", "x-scheme-handler/atrium"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = Command::new("update-desktop-database")
        .arg(&apps_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    Ok(desktop_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exact_hydra_json_schema_and_rejects_missing_name() {
        let valid = r#"{
            "name": "Example Feed",
            "downloads": [{
                "title": "Red Dead Redemption 2 v1.0",
                "fileSize": "6.98 GB",
                "uris": ["magnet:?xt=urn:btih:abc123", "https://pixeldrain.com/u/xyz"],
                "uploadDate": "2026-11-12T00:00:00.000Z"
            }]
        }"#;
        let feed = parse_hydra_source_json(valid);
        assert!(feed.is_ok());
        if let Ok(f) = feed {
            assert_eq!(f.name, "Example Feed");
            assert_eq!(f.downloads.len(), 1);
            assert_eq!(f.downloads[0].file_size.as_deref(), Some("6.98 GB"));
            assert_eq!(f.downloads[0].uris.len(), 2);
        }
        assert!(parse_hydra_source_json(r#"{"name":"","downloads":[]}"#).is_err());
    }

    #[test]
    fn parses_hydralauncher_and_atrium_install_source_uris() {
        let uri = "hydralauncher://install-source?urls=https%3A%2F%2Fexample.com%2Fa.json,https%3A%2F%2Fexample.com%2Fb.json,https%3A%2F%2Fexample.com%2Fa.json";
        let urls = parse_install_source_uri(uri);
        assert_eq!(
            urls,
            vec![
                "https://example.com/a.json".to_string(),
                "https://example.com/b.json".to_string()
            ]
        );
        let atrium_uri = "atrium://install-source?urls=https://example.org/feed.json";
        assert_eq!(
            parse_install_source_uri(atrium_uri),
            vec!["https://example.org/feed.json".to_string()]
        );
    }

    #[test]
    fn filters_unsupported_hosters_and_groups_multipart_options()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!("atrium_ds_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp)?;
        let (db, _) = AtriumDb::open(tmp.join("test.db"))?;
        let feed = parse_hydra_source_json(
            r#"{
                "name": "Community Feed",
                "downloads": [
                    {
                        "title": "Void Test Game v2.0",
                        "fileSize": "12.4 GB",
                        "uris": [
                            "https://pixeldrain.com/u/part1",
                            "https://pixeldrain.com/u/part2"
                        ],
                        "uploadDate": "2026-12-01T00:00:00.000Z"
                    },
                    {
                        "title": "Void Test Game Unsupported",
                        "fileSize": "12.4 GB",
                        "uris": ["https://bad-hoster.invalid/file"],
                        "uploadDate": "2026-12-01T00:00:00.000Z"
                    },
                    {
                        "title": "Void Test Game 1Fichier",
                        "fileSize": "12.4 GB",
                        "uris": ["https://1fichier.com/?abc"],
                        "uploadDate": "2026-12-01T00:00:00.000Z"
                    }
                ]
            }"#,
        )?;
        db.upsert_download_source(&DownloadSourceRecord {
            id: "src-test".into(),
            name: feed.name.clone(),
            url: "https://example.invalid/feed.json".into(),
            enabled: true,
            status: "up_to_date".into(),
            entry_count: 3,
            last_synced: Some(1),
        })?;
        let entries = feed_to_db_entries("src-test", &feed);
        db.replace_source_entries("src-test", &entries, 1)?;

        let no_debrid = match_options_in_db(&db, "Void Test Game", false);
        assert_eq!(no_debrid.len(), 1);
        assert_eq!(no_debrid[0].hoster_badge, "PixelDrain");
        assert_eq!(no_debrid[0].part_count, 2);

        let with_debrid = match_options_in_db(&db, "Void Test Game", true);
        assert_eq!(with_debrid.len(), 2);
        assert!(with_debrid.iter().any(|o| o.hoster_badge == "Debrid"));

        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }
}
