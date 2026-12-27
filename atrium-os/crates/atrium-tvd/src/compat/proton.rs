//! Built-in Proton Manager: discovers local compatibility tools, fetches GE-Proton
//! and Proton-CachyOS releases directly from GitHub API, verifies `.sha512sum`
//! checksums in pure Rust before extraction, and installs into
//! `~/.local/share/Steam/compatibilitytools.d/`.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha512};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

pub const GE_PROTON_REPO: &str = "GloriousEggroll/proton-ge-custom";
pub const CACHYOS_PROTON_REPO: &str = "CachyOS/proton-cachyos";

#[must_use]
pub fn compat_tools_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".local/share/Steam/compatibilitytools.d")
}

#[must_use]
pub fn compat_config_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("compat.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config/atrium/compat.json")
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CompatConfig {
    pub default_proton: Option<String>,
}

#[must_use]
pub fn load_compat_config() -> CompatConfig {
    let path = compat_config_path();
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_compat_config(cfg: &CompatConfig) -> Result<(), String> {
    let path = compat_config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir compat config: {e}"))?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(cfg).map_err(|e| format!("serialize compat: {e}"))?;
    fs::write(&tmp, body).map_err(|e| format!("write compat tmp: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("rename compat config: {e}"))?;
    Ok(())
}

/// Discovered local Proton installation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledProton {
    pub name: String,
    pub path: String,
    pub is_default: bool,
    pub removable: bool,
}

/// Lists installed Proton compatibility tools from user & system folders.
#[must_use]
pub fn list_installed_protons() -> Vec<InstalledProton> {
    let cfg = load_compat_config();
    let user_dir = compat_tools_dir();
    let sys_dir = PathBuf::from("/usr/share/steam/compatibilitytools.d");

    let mut out = Vec::new();
    for (dir, removable) in [(user_dir, true), (sys_dir, false)] {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_dir() {
                continue;
            }
            if !p.join("proton").is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            let is_default = cfg.default_proton.as_deref() == Some(name.as_str());
            if !out
                .iter()
                .any(|existing: &InstalledProton| existing.name == name)
            {
                out.push(InstalledProton {
                    name,
                    path: p.display().to_string(),
                    is_default,
                    removable,
                });
            }
        }
    }
    out.sort_by_key(|a| a.name.to_lowercase());
    // Mark first Proton as implicit default if none explicitly selected yet.
    if !out.is_empty() && !out.iter().any(|p| p.is_default) {
        out[0].is_default = true;
    }
    out
}

/// Resolves the active `PROTONPATH` directory for a per-game override or global default.
#[must_use]
pub fn resolve_proton_path(override_name: Option<&str>) -> Option<PathBuf> {
    let installed = list_installed_protons();
    if let Some(name) = override_name
        && !name.trim().is_empty()
        && let Some(hit) = installed.iter().find(|p| p.name == name.trim())
    {
        return Some(PathBuf::from(&hit.path));
    }
    installed
        .iter()
        .find(|p| p.is_default)
        .or_else(|| installed.first())
        .map(|p| PathBuf::from(&p.path))
}

/// GitHub release asset metadata shown in `Settings -> Compatibility -> Proton Versions`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProtonRelease {
    pub repo: String,
    pub family: String,
    pub tag: String,
    pub published_date: String,
    pub download_url: String,
    pub sha512_url: Option<String>,
    pub size_bytes: u64,
    pub installed: bool,
}

/// Pairs archive (`.tar.gz`/`.tar.xz`) and `.sha512sum` assets from a GitHub releases JSON array.
#[must_use]
pub fn parse_github_releases(
    repo: &str,
    family: &str,
    arr: &[Value],
    installed_names: &[String],
) -> Vec<ProtonRelease> {
    let mut out = Vec::new();
    for rel in arr.iter().take(6) {
        let Some(tag) = rel["tag_name"].as_str() else {
            continue;
        };
        let Some(assets) = rel["assets"].as_array() else {
            continue;
        };
        let archive = assets.iter().find(|a| {
            a["name"].as_str().is_some_and(|n| {
                (n.ends_with(".tar.gz") || n.ends_with(".tar.xz"))
                    && !n.contains("arm64")
                    && !n.contains("aarch64")
            })
        });
        let Some(archive) = archive else {
            continue;
        };
        let Some(download_url) = archive["browser_download_url"].as_str() else {
            continue;
        };
        let size_bytes = archive["size"].as_u64().unwrap_or(0);
        let archive_name = archive["name"].as_str().unwrap_or_default();
        let sha512_url = assets
            .iter()
            .find(|a| {
                a["name"].as_str().is_some_and(|n| {
                    n.ends_with(".sha512sum")
                        && (archive_name.is_empty()
                            || n.starts_with(
                                archive_name
                                    .trim_end_matches(".tar.gz")
                                    .trim_end_matches(".tar.xz"),
                            )
                            || n.contains(tag))
                })
            })
            .or_else(|| {
                assets.iter().find(|a| {
                    a["name"]
                        .as_str()
                        .is_some_and(|n| n.ends_with(".sha512sum"))
                })
            })
            .and_then(|a| a["browser_download_url"].as_str().map(ToString::to_string));
        let published_date = rel["published_at"]
            .as_str()
            .map(|d| d.chars().take(10).collect::<String>())
            .unwrap_or_default();
        let tag_low = tag.to_ascii_lowercase();
        let installed = installed_names
            .iter()
            .any(|n| n.to_ascii_lowercase().contains(&tag_low));
        out.push(ProtonRelease {
            repo: repo.to_string(),
            family: family.to_string(),
            tag: tag.to_string(),
            published_date,
            download_url: download_url.to_string(),
            sha512_url,
            size_bytes,
            installed,
        });
    }
    out
}

/// Fetches recent GE-Proton and Proton-CachyOS releases from GitHub API.
pub async fn fetch_all_proton_releases(
    client: &reqwest::Client,
) -> Result<Vec<ProtonRelease>, String> {
    let installed_names: Vec<String> = list_installed_protons()
        .into_iter()
        .map(|p| p.name)
        .collect();
    let mut all = Vec::new();
    for (repo, family) in [
        (CACHYOS_PROTON_REPO, "Proton-CachyOS"),
        (GE_PROTON_REPO, "GE-Proton"),
    ] {
        let url = format!("https://api.github.com/repos/{repo}/releases?per_page=5");
        let resp = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .await
            .map_err(|e| format!("GitHub API fetch failed for {repo}: {e}"))?;
        if !resp.status().is_success() {
            continue;
        }
        let Ok(arr) = resp.json::<Vec<Value>>().await else {
            continue;
        };
        all.extend(parse_github_releases(repo, family, &arr, &installed_names));
    }
    if all.is_empty() {
        return Err("No Proton releases returned from GitHub API".to_string());
    }
    Ok(all)
}

/// Computes SHA-512 of `archive_path` and checks it against the first hex token of `sha512_text`.
pub fn verify_sha512_file(archive_path: &Path, sha512_text: &str) -> Result<(), String> {
    let expected = sha512_text
        .split_whitespace()
        .next()
        .map(str::to_ascii_lowercase)
        .filter(|s| s.len() == 128 && s.chars().all(|c| c.is_ascii_hexdigit()))
        .ok_or_else(|| "Invalid .sha512sum checksum format".to_string())?;
    let mut file = File::open(archive_path).map_err(|e| format!("Open archive for hash: {e}"))?;
    let mut hasher = Sha512::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Read archive for hash: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut actual = String::with_capacity(128);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut actual, "{b:02x}");
    }
    if actual != expected {
        return Err("SHA-512 checksum mismatch — aborted extraction".to_string());
    }
    Ok(())
}

/// Downloads a Proton release archive, verifies `.sha512sum` when available, and extracts into
/// `~/.local/share/Steam/compatibilitytools.d/`.
pub async fn install_proton_release(
    client: &reqwest::Client,
    tag: &str,
    download_url: &str,
    sha512_url: Option<&str>,
    cancel: CancellationToken,
    mut on_progress: impl FnMut(&str, u64, u64),
) -> Result<(), String> {
    let tools_dir = compat_tools_dir();
    tokio::fs::create_dir_all(&tools_dir)
        .await
        .map_err(|e| format!("Create compatibilitytools.d failed: {e}"))?;
    let ext = if download_url.ends_with(".tar.xz") {
        "tar.xz"
    } else {
        "tar.gz"
    };
    let safe_tag: String = tag
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let tmp_archive = tools_dir.join(format!(".atrium-{safe_tag}.{ext}"));

    let mut resp = client
        .get(download_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut done: u64 = 0;
    let mut file = tokio::fs::File::create(&tmp_archive)
        .await
        .map_err(|e| format!("Create temp archive failed: {e}"))?;

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Stream error: {e}"))?
    {
        if cancel.is_cancelled() {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp_archive).await;
            return Err("cancelled".to_string());
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Write archive chunk failed: {e}"))?;
        done = done.saturating_add(chunk.len() as u64);
        on_progress("downloading", done, total);
    }
    file.flush()
        .await
        .map_err(|e| format!("Flush archive failed: {e}"))?;
    drop(file);

    if let Some(sum_url) = sha512_url
        && !sum_url.trim().is_empty()
    {
        on_progress("verifying", done, total);
        let sum_resp = client
            .get(sum_url)
            .send()
            .await
            .map_err(|e| format!("Failed to fetch .sha512sum: {e}"))?;
        if !sum_resp.status().is_success() {
            let _ = tokio::fs::remove_file(&tmp_archive).await;
            return Err(format!(
                "Failed to fetch .sha512sum (HTTP {})",
                sum_resp.status()
            ));
        }
        let sum_text = sum_resp
            .text()
            .await
            .map_err(|e| format!("Read .sha512sum failed: {e}"))?;
        let verify_path = tmp_archive.clone();
        let verify_res =
            tokio::task::spawn_blocking(move || verify_sha512_file(&verify_path, &sum_text))
                .await
                .map_err(|e| format!("Verify task panicked: {e}"))?;
        if let Err(err) = verify_res {
            let _ = tokio::fs::remove_file(&tmp_archive).await;
            return Err(err);
        }
    }

    on_progress("extracting", done, total);
    let extract_src = tmp_archive.clone();
    let extract_dst = tools_dir.clone();
    let extract_res = tokio::task::spawn_blocking(move || {
        let st = Command::new("tar")
            .args([
                "-xf",
                &extract_src.display().to_string(),
                "-C",
                &extract_dst.display().to_string(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .status()
            .map_err(|e| format!("Failed to invoke tar: {e}"))?;
        if st.success() {
            Ok(())
        } else {
            Err(format!("tar extraction exited with {st}"))
        }
    })
    .await
    .map_err(|e| format!("Extract task error: {e}"))?;
    let _ = tokio::fs::remove_file(&tmp_archive).await;
    extract_res?;
    Ok(())
}

/// Safely removes a user-installed Proton directory inside `~/.local/share/Steam/compatibilitytools.d/`.
pub fn remove_proton_version(name: &str) -> Result<(), String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err("Invalid Proton version name".to_string());
    }
    let root = compat_tools_dir();
    let target = root.join(trimmed);
    if !target.is_dir() {
        return Err(format!(
            "Proton version `{trimmed}` not found in user folder"
        ));
    }
    fs::remove_dir_all(&target).map_err(|e| format!("Failed to remove `{trimmed}`: {e}"))?;
    let mut cfg = load_compat_config();
    if cfg.default_proton.as_deref() == Some(trimmed) {
        cfg.default_proton = None;
        let _ = save_compat_config(&cfg);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn verifies_sha512_checksum_and_rejects_mismatch() -> Result<(), String> {
        let tmp = std::env::temp_dir().join(format!("atrium-sha512-test-{}", std::process::id()));
        fs::write(&tmp, b"atrium-proton-test-payload").map_err(|e| e.to_string())?;
        let mut h = Sha512::new();
        h.update(b"atrium-proton-test-payload");
        let mut good_hex = String::new();
        for b in h.finalize() {
            use std::fmt::Write;
            let _ = write!(&mut good_hex, "{b:02x}");
        }
        verify_sha512_file(&tmp, &format!("{good_hex}  GE-Proton.tar.gz\n"))?;
        let bad = "0".repeat(128);
        assert!(verify_sha512_file(&tmp, &format!("{bad}  GE-Proton.tar.gz\n")).is_err());
        let _ = fs::remove_file(&tmp);
        Ok(())
    }

    #[test]
    fn pairs_github_release_tarball_and_sha512sum() {
        let arr = vec![json!({
            "tag_name": "GE-Proton10-1",
            "published_at": "2026-12-01T12:00:00Z",
            "assets": [
                {
                    "name": "GE-Proton10-1.tar.gz",
                    "browser_download_url": "https://example.invalid/GE-Proton10-1.tar.gz",
                    "size": 500_000_000u64
                },
                {
                    "name": "GE-Proton10-1.sha512sum",
                    "browser_download_url": "https://example.invalid/GE-Proton10-1.sha512sum",
                    "size": 140u64
                }
            ]
        })];
        let parsed = parse_github_releases(GE_PROTON_REPO, "GE-Proton", &arr, &[]);
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].tag, "GE-Proton10-1");
        assert_eq!(parsed[0].published_date, "2026-12-01");
        assert!(parsed[0].sha512_url.is_some());
        assert!(!parsed[0].installed);
    }
}
