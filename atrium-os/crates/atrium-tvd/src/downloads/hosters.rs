//! Hoster classification and direct-link resolution for `atrium-tvd`.
//!
//! Never bypasses CAPTCHAs or anti-bot gates: if a mirror requires an interactive
//! challenge, returns a clear error advising Debrid or another mirror.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Supported transfer protocols & file hosters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HosterKind {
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

impl HosterKind {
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
}

/// Classifies a magnet, `.torrent`, or HTTP(S) mirror URI into a [`HosterKind`].
#[must_use]
pub fn classify_uri(uri: &str) -> HosterKind {
    let trimmed = uri.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("magnet:?") {
        return HosterKind::Torrent;
    }
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return HosterKind::Unsupported;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return HosterKind::Unsupported;
    }
    let path_low = parsed.path().to_ascii_lowercase();
    if path_low.ends_with(".torrent") {
        return HosterKind::Torrent;
    }
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    if host_matches(&host, "pixeldrain.com") || host_matches(&host, "pixeldrain.net") {
        HosterKind::PixelDrain
    } else if host_matches(&host, "gofile.io") {
        HosterKind::Gofile
    } else if host_matches(&host, "mediafire.com") {
        HosterKind::MediaFire
    } else if host_matches(&host, "fuckingfast.co") || host_matches(&host, "fuckingfast.net") {
        HosterKind::FuckingFast
    } else if host_matches(&host, "rootz.so") {
        HosterKind::Rootz
    } else if host_matches(&host, "archive.org") {
        HosterKind::ArchiveOrg
    } else if host_matches(&host, "1fichier.com") {
        HosterKind::OneFichier
    } else if has_direct_file_ext(&path_low) {
        HosterKind::DirectHttp
    } else {
        HosterKind::Unsupported
    }
}

fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn has_direct_file_ext(path_low: &str) -> bool {
    [
        ".7z", ".zip", ".rar", ".tar", ".gz", ".xz", ".iso", ".bin", ".exe", ".msi", ".pkg",
        ".chd", ".001",
    ]
    .iter()
    .any(|ext| path_low.ends_with(ext))
        || path_low.contains(".part")
}

/// Resolution outcome for a mirror URL.
pub enum ResolveOutcome {
    DirectUrls(Vec<String>),
    RequiresDebrid(String),
    Failed(String),
}

/// Resolves a supported hoster URI to one or more direct download URLs.
pub async fn resolve_hoster_url(client: &reqwest::Client, uri: &str) -> ResolveOutcome {
    match classify_uri(uri) {
        HosterKind::Torrent | HosterKind::DirectHttp => {
            ResolveOutcome::DirectUrls(vec![uri.to_string()])
        }
        HosterKind::OneFichier => {
            ResolveOutcome::RequiresDebrid("1fichier requires an active Debrid token".to_string())
        }
        HosterKind::PixelDrain => match resolve_pixeldrain(client, uri).await {
            Ok(u) => ResolveOutcome::DirectUrls(vec![u]),
            Err(e) => ResolveOutcome::Failed(e),
        },
        HosterKind::Gofile => match resolve_gofile(client, uri).await {
            Ok(urls) => ResolveOutcome::DirectUrls(urls),
            Err(e) => ResolveOutcome::Failed(e),
        },
        HosterKind::MediaFire => match resolve_mediafire(client, uri).await {
            Ok(u) => ResolveOutcome::DirectUrls(vec![u]),
            Err(e) => ResolveOutcome::Failed(e),
        },
        HosterKind::Rootz => match resolve_rootz(client, uri).await {
            Ok(u) => ResolveOutcome::DirectUrls(vec![u]),
            Err(e) => ResolveOutcome::Failed(e),
        },
        HosterKind::ArchiveOrg => match resolve_archive_org(client, uri).await {
            Ok(urls) => ResolveOutcome::DirectUrls(urls),
            Err(e) => ResolveOutcome::Failed(e),
        },
        HosterKind::FuckingFast => match resolve_fuckingfast(client, uri).await {
            Ok(u) => ResolveOutcome::DirectUrls(vec![u]),
            Err(e) => ResolveOutcome::Failed(e),
        },
        HosterKind::Unsupported => ResolveOutcome::Failed(format!("Unsupported mirror URL: {uri}")),
    }
}

/// Extracts the file ID from `https://pixeldrain.com/u/<id>`.
pub fn extract_pixeldrain_id(url_str: &str) -> Result<String, String> {
    let parsed =
        url::Url::parse(url_str).map_err(|e| format!("Invalid PixelDrain URL ({url_str}): {e}"))?;
    let parts: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    match (parts.first(), parts.get(1)) {
        (Some(&"u"), Some(id)) => Ok((*id).to_string()),
        _ => Err(format!("Invalid PixelDrain URL path: {url_str}")),
    }
}

async fn resolve_pixeldrain(client: &reqwest::Client, uri: &str) -> Result<String, String> {
    let id = extract_pixeldrain_id(uri)?;
    let info_url = format!("https://pixeldrain.com/api/file/{id}/info");
    let resp = client
        .get(&info_url)
        .send()
        .await
        .map_err(|e| format!("PixelDrain info request failed: {e}"))?;
    if resp.status().as_u16() == 404 {
        return Err("PixelDrain file not found (404)".to_string());
    }
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    if body.get("can_download").and_then(Value::as_bool) == Some(false) {
        return Err("PixelDrain file is currently unavailable for download".to_string());
    }
    Ok(format!("https://pixeldrain.com/api/file/{id}?download"))
}

async fn resolve_gofile(client: &reqwest::Client, uri: &str) -> Result<Vec<String>, String> {
    let parsed = url::Url::parse(uri).map_err(|e| format!("Invalid Gofile URL: {e}"))?;
    let parts: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    let content_id = match (parts.first(), parts.get(1)) {
        (Some(&"d"), Some(id)) => (*id).to_string(),
        _ => return Err(format!("Invalid Gofile URL path: {uri}")),
    };
    let acc_resp = client
        .post("https://api.gofile.io/accounts")
        .send()
        .await
        .map_err(|e| format!("Gofile guest account request failed: {e}"))?;
    let acc_json: Value = acc_resp
        .json()
        .await
        .map_err(|e| format!("Gofile guest account parse failed: {e}"))?;
    let token = acc_json["data"]["token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "Gofile did not return a guest token".to_string())?;
    let cont_url = format!("https://api.gofile.io/contents/{content_id}");
    let cont_resp = client
        .get(&cont_url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| format!("Gofile contents request failed: {e}"))?;
    let cont_json: Value = cont_resp
        .json()
        .await
        .map_err(|e| format!("Gofile contents parse failed: {e}"))?;
    let mut links = Vec::new();
    if let Some(children) = cont_json["data"]["children"].as_object() {
        for item in children.values() {
            if item["type"].as_str() == Some("file")
                && let Some(link) = item["link"].as_str()
            {
                links.push(link.to_string());
            }
        }
    }
    if links.is_empty() {
        Err("Gofile returned no downloadable files (folder may be private or expired)".to_string())
    } else {
        Ok(links)
    }
}

/// Extracts a direct MediaFire CDN URL from file page HTML without regex dependencies.
#[must_use]
pub fn extract_mediafire_direct_url(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(idx) = rest.find("https://download") {
        let slice = &rest[idx..];
        let end = slice
            .find(['"', '\'', ' ', '>', '<'])
            .unwrap_or(slice.len());
        let candidate = &slice[..end];
        if candidate.contains(".mediafire.com/") && candidate.len() > 28 {
            return Some(candidate.to_string());
        }
        rest = &rest[idx + 16..];
    }
    None
}

async fn resolve_mediafire(client: &reqwest::Client, uri: &str) -> Result<String, String> {
    let resp = client
        .get(uri)
        .send()
        .await
        .map_err(|e| format!("MediaFire request failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("MediaFire returned HTTP {}", resp.status()));
    }
    let html = resp
        .text()
        .await
        .map_err(|e| format!("MediaFire body failed: {e}"))?;
    extract_mediafire_direct_url(&html).ok_or_else(|| {
        "MediaFire page did not expose a direct download link (try Debrid or another mirror)"
            .to_string()
    })
}

/// Extracts `"pageToken":"..."` from Rootz HTML (including JSON-escaped quotes).
#[must_use]
pub fn extract_rootz_page_token(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some(start) = rest.find("pageToken") {
        let after = rest[start + "pageToken".len()..].trim_start();
        let after = after.strip_prefix('\\').unwrap_or(after);
        let Some(after) = after.strip_prefix('"') else {
            rest = &rest[start + 1..];
            continue;
        };
        let after = after.trim_start();
        let Some(after) = after.strip_prefix(':') else {
            rest = &rest[start + 1..];
            continue;
        };
        let after = after.trim_start();
        let after = after.strip_prefix('\\').unwrap_or(after);
        let Some(after) = after.strip_prefix('"') else {
            rest = &rest[start + 1..];
            continue;
        };
        let token: String = after
            .chars()
            .take_while(|c| *c != '"' && *c != '\\')
            .collect();
        if !token.is_empty() {
            return Some(token);
        }
        rest = &rest[start + 1..];
    }
    None
}

async fn resolve_rootz(client: &reqwest::Client, uri: &str) -> Result<String, String> {
    let parsed = url::Url::parse(uri).map_err(|e| format!("Invalid Rootz URL: {e}"))?;
    let parts: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    if parts.len() < 2 || parts[0] != "d" {
        return Err(format!("Invalid Rootz URL path: {uri}"));
    }
    let id = parts[1];
    let page_url = format!("https://www.rootz.so/d/{id}");
    let page = client
        .get(&page_url)
        .header("Accept", "text/html")
        .send()
        .await
        .map_err(|e| format!("Rootz page fetch failed: {e}"))?;
    let html = page
        .text()
        .await
        .map_err(|e| format!("Rootz HTML read failed: {e}"))?;
    let token =
        extract_rootz_page_token(&html).ok_or_else(|| "Rootz page token not found".to_string())?;
    let api_url = format!("https://www.rootz.so/api/files/download-by-short?shortId={id}");
    let resp = client
        .get(&api_url)
        .header("Referer", &page_url)
        .header("X-Page-Token", token)
        .send()
        .await
        .map_err(|e| format!("Rootz API failed: {e}"))?;
    let body: Value = resp.json().await.unwrap_or(Value::Null);
    if body["success"].as_bool() == Some(true)
        && let Some(file_id) = body["data"]["fileId"].as_str()
    {
        return Ok(format!(
            "https://www.rootz.so/api/files/proxy-download/{file_id}"
        ));
    }
    Err("Rootz did not return a downloadable file ID".to_string())
}

async fn resolve_archive_org(client: &reqwest::Client, uri: &str) -> Result<Vec<String>, String> {
    let parsed = url::Url::parse(uri).map_err(|e| format!("Invalid Archive.org URL: {e}"))?;
    let parts: Vec<&str> = parsed
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();
    if parts.first() == Some(&"download") {
        return Ok(vec![uri.to_string()]);
    }
    if parts.first() == Some(&"details")
        && let Some(id) = parts.get(1)
    {
        let meta_url = format!("https://archive.org/metadata/{id}");
        let resp = client
            .get(&meta_url)
            .send()
            .await
            .map_err(|e| format!("Archive.org metadata failed: {e}"))?;
        let val: Value = resp.json().await.unwrap_or(Value::Null);
        let mut urls = Vec::new();
        if let Some(files) = val["files"].as_array() {
            for f in files {
                if let Some(name) = f["name"].as_str() {
                    let low = name.to_ascii_lowercase();
                    if has_direct_file_ext(&low) {
                        urls.push(format!("https://archive.org/download/{id}/{name}"));
                    }
                }
            }
        }
        if !urls.is_empty() {
            return Ok(urls);
        }
    }
    Err(format!(
        "Archive.org item exposed no direct archive files: {uri}"
    ))
}

async fn resolve_fuckingfast(client: &reqwest::Client, uri: &str) -> Result<String, String> {
    let resp = client
        .get(uri)
        .send()
        .await
        .map_err(|e| format!("FuckingFast request failed: {e}"))?;
    let status = resp.status().as_u16();
    if status == 403 || status == 503 {
        return Err(
            "FuckingFast is gated by an anti-bot check — configure a Debrid provider or choose another mirror"
                .to_string(),
        );
    }
    let html = resp
        .text()
        .await
        .map_err(|e| format!("FuckingFast body read failed: {e}"))?;
    if let Some(idx) = html.find("https://fuckingfast.co/dl/") {
        let slice = &html[idx..];
        let end = slice
            .find(['"', '\'', ' ', '>', '<', ')'])
            .unwrap_or(slice.len());
        let direct = &slice[..end];
        if direct.len() > 28 {
            return Ok(direct.to_string());
        }
    }
    Err(
        "FuckingFast did not expose a direct link (anti-bot gate active) — use Debrid or another mirror"
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_supported_hosters_and_rejects_unknown() {
        assert_eq!(
            classify_uri("magnet:?xt=urn:btih:0123456789abcdef"),
            HosterKind::Torrent
        );
        assert_eq!(
            classify_uri("https://pixeldrain.com/u/AbCdEf"),
            HosterKind::PixelDrain
        );
        assert_eq!(
            classify_uri("https://gofile.io/d/xyz123"),
            HosterKind::Gofile
        );
        assert_eq!(
            classify_uri("https://www.mediafire.com/file/abc/game.7z/file"),
            HosterKind::MediaFire
        );
        assert_eq!(
            classify_uri("https://fuckingfast.co/abc123#game.rar"),
            HosterKind::FuckingFast
        );
        assert_eq!(
            classify_uri("https://www.rootz.so/d/short1"),
            HosterKind::Rootz
        );
        assert_eq!(
            classify_uri("https://archive.org/download/my-item/game.zip"),
            HosterKind::ArchiveOrg
        );
        assert_eq!(
            classify_uri("https://1fichier.com/?xyz"),
            HosterKind::OneFichier
        );
        assert_eq!(
            classify_uri("https://unknown-mirror.example/page"),
            HosterKind::Unsupported
        );
    }

    #[test]
    fn extracts_pixeldrain_mediafire_and_rootz_tokens() -> Result<(), String> {
        assert_eq!(
            extract_pixeldrain_id("https://pixeldrain.com/u/Q1w2E3r4")?,
            "Q1w2E3r4"
        );
        let mf_html = r#"<a href="https://download2345.mediafire.com/token/game.7z">DL</a>"#;
        assert_eq!(
            extract_mediafire_direct_url(mf_html).as_deref(),
            Some("https://download2345.mediafire.com/token/game.7z")
        );
        let rz_html = r#"{\"pageToken\":\"tok_abc_123\"}"#;
        assert_eq!(
            extract_rootz_page_token(rz_html).as_deref(),
            Some("tok_abc_123")
        );
        Ok(())
    }
}
