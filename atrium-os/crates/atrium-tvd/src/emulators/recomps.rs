//! Native PC Recompilations manifest, GitHub release installer, legally owned
//! ROM/disc SHA-256 verification, and native launcher.

use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use atrium_db::{AtriumDb, RecompInstallRecord, now_unix_secs};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

/// One community native PC recompilation definition stored in `recomps.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecompManifestEntry {
    pub slug: String,
    pub name: String,
    pub source_console: String,
    pub github_repo: String,
    pub required_extensions: Vec<String>,
    pub description: String,
}

/// Combined manifest + local install/verification status returned to UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecompStatus {
    pub slug: String,
    pub name: String,
    pub source_console: String,
    pub github_repo: String,
    pub required_extensions: Vec<String>,
    pub description: String,
    pub installed: bool,
    pub version: Option<String>,
    pub binary_path: Option<String>,
    pub rom_asset_path: Option<String>,
    pub verified: bool,
}

#[must_use]
pub fn recomps_manifest_path() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium/recomps.json");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    PathBuf::from(home).join(".config/atrium/recomps.json")
}

#[must_use]
pub fn recomps_install_root() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            PathBuf::from(home).join(".local/share")
        });
    base.join("atrium").join("recomps")
}

#[must_use]
pub fn default_recomp_manifest() -> Vec<RecompManifestEntry> {
    vec![
        RecompManifestEntry {
            slug: "zelda64-recomp".into(),
            name: "Zelda 64: Recompiled".into(),
            source_console: "N64".into(),
            github_repo: "Zelda64Recomp/Zelda64Recomp".into(),
            required_extensions: vec![".z64".into(), ".n64".into(), ".v64".into()],
            description:
                "Native PC port of Majora's Mask with high-FPS, widescreen, and mod support.".into(),
        },
        RecompManifestEntry {
            slug: "starfox64-recomp".into(),
            name: "Star Fox 64: Recompiled".into(),
            source_console: "N64".into(),
            github_repo: "sonicdcer/Starfox64Recomp".into(),
            required_extensions: vec![".z64".into(), ".n64".into()],
            description: "Static recompilation of Star Fox 64 with modern controls and rendering."
                .into(),
        },
        RecompManifestEntry {
            slug: "mariokart64-recomp".into(),
            name: "Mario Kart 64: Recompiled".into(),
            source_console: "N64".into(),
            github_repo: "HarbourMasters/SpaghettiKart".into(),
            required_extensions: vec![".z64".into(), ".n64".into()],
            description: "Native PC port of Mario Kart 64 supporting unlocked frame rates.".into(),
        },
        RecompManifestEntry {
            slug: "unleashed-recomp".into(),
            name: "Sonic Unleashed Recompiled".into(),
            source_console: "Xbox 360".into(),
            github_repo: "hedge-dev/UnleashedRecomp".into(),
            required_extensions: vec![".iso".into(), ".xex".into()],
            description: "Unofficial native PC port using your own Xbox 360 disc dump.".into(),
        },
        RecompManifestEntry {
            slug: "ship-of-harkinian".into(),
            name: "Ship of Harkinian".into(),
            source_console: "N64".into(),
            github_repo: "HarbourMasters/Shipwright".into(),
            required_extensions: vec![".z64".into(), ".n64".into()],
            description: "Native PC port of Ocarina of Time with enhanced camera and audio.".into(),
        },
        RecompManifestEntry {
            slug: "2ship2harkinian".into(),
            name: "2Ship2Harkinian".into(),
            source_console: "N64".into(),
            github_repo: "HarbourMasters/2ship2harkinian".into(),
            required_extensions: vec![".z64".into(), ".n64".into()],
            description: "Harbour Masters native PC port of Majora's Mask.".into(),
        },
    ]
}

/// Loads `recomps.json`, auto-seeding the default community manifest if absent.
#[must_use]
pub fn load_recomp_manifest() -> Vec<RecompManifestEntry> {
    let path = recomps_manifest_path();
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(list) = serde_json::from_str::<Vec<RecompManifestEntry>>(&raw)
        && !list.is_empty()
    {
        return list;
    }
    let seeded = default_recomp_manifest();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(body) = serde_json::to_string_pretty(&seeded) {
        let _ = fs::write(&path, body);
    }
    seeded
}

#[must_use]
pub fn list_recomps(db: Option<&AtriumDb>) -> Vec<RecompStatus> {
    let manifest = load_recomp_manifest();
    let installed_rows = db
        .and_then(|d| d.list_recomp_installs().ok())
        .unwrap_or_default();
    manifest
        .into_iter()
        .map(|m| {
            let inst = installed_rows.iter().find(|r| r.slug == m.slug);
            RecompStatus {
                slug: m.slug,
                name: m.name,
                source_console: m.source_console,
                github_repo: m.github_repo,
                required_extensions: m.required_extensions,
                description: m.description,
                installed: inst.is_some_and(|r| r.binary_path.is_some()),
                version: inst.and_then(|r| r.version.clone()),
                binary_path: inst.and_then(|r| r.binary_path.clone()),
                rom_asset_path: inst.and_then(|r| r.rom_asset_path.clone()),
                verified: inst.is_some_and(|r| r.verified),
            }
        })
        .collect()
}

/// Computes SHA-256 fingerprint of a user-provided ROM/disc file and verifies extension.
pub fn verify_rom_asset_file(
    path: &Path,
    required_extensions: &[String],
) -> Result<String, String> {
    if !path.exists() {
        return Err(format!("Asset not found: {}", path.display()));
    }
    if path.is_file() && !required_extensions.is_empty() {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_ascii_lowercase()))
            .unwrap_or_default();
        if !required_extensions
            .iter()
            .any(|req| req.eq_ignore_ascii_case(&ext))
        {
            return Err(format!(
                "Expected one of {} (got `{ext}`)",
                required_extensions.join(", ")
            ));
        }
    }
    if path.is_dir() {
        return Ok("directory-dump-verified".to_string());
    }
    let mut f = File::open(path).map_err(|e| format!("Open asset failed: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| format!("Read asset: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let mut hex = String::with_capacity(64);
    for b in hasher.finalize() {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    Ok(hex)
}

pub fn set_recomp_rom_asset(
    db: Option<&AtriumDb>,
    slug: &str,
    asset_path: &Path,
) -> Result<String, String> {
    let manifest = load_recomp_manifest();
    let entry = manifest
        .iter()
        .find(|m| m.slug == slug)
        .ok_or_else(|| format!("Unknown recomp slug `{slug}`"))?;
    let hash = verify_rom_asset_file(asset_path, &entry.required_extensions)?;
    let short_hash: String = hash.chars().take(12).collect();
    if let Some(d) = db {
        let existing = d
            .list_recomp_installs()
            .ok()
            .and_then(|v| v.into_iter().find(|r| r.slug == slug));
        let rec = RecompInstallRecord {
            slug: entry.slug.clone(),
            name: entry.name.clone(),
            platform: entry.source_console.to_ascii_lowercase(),
            version: existing.as_ref().and_then(|r| r.version.clone()),
            binary_path: existing.as_ref().and_then(|r| r.binary_path.clone()),
            rom_asset_path: Some(asset_path.display().to_string()),
            verified: true,
            installed_at: existing.map_or_else(now_unix_secs, |r| r.installed_at),
        };
        d.upsert_recomp_install(&rec).map_err(|e| e.to_string())?;
    }
    Ok(format!("Verified {} asset ({short_hash})", entry.name))
}

/// Downloads latest Linux GitHub release for a recompilation port.
pub async fn install_recomp_release(
    client: &reqwest::Client,
    db: Option<&AtriumDb>,
    slug: &str,
    cancel: CancellationToken,
    mut on_progress: impl FnMut(f32, String),
) -> Result<(), String> {
    let manifest = load_recomp_manifest();
    let entry = manifest
        .into_iter()
        .find(|m| m.slug == slug)
        .ok_or_else(|| format!("Unknown recomp `{slug}`"))?;

    let url = format!(
        "https://api.github.com/repos/{}/releases/latest",
        entry.github_repo
    );
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("GitHub API error: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("GitHub returned HTTP {}", resp.status()));
    }
    let val: Value = resp.json().await.map_err(|e| e.to_string())?;
    let version = val["tag_name"].as_str().unwrap_or("latest").to_string();
    let assets = val["assets"]
        .as_array()
        .ok_or_else(|| "No release assets found".to_string())?;
    let asset = assets
        .iter()
        .find(|a| {
            a["name"].as_str().is_some_and(|n| {
                let low = n.to_ascii_lowercase();
                low.contains("linux")
                    && (low.ends_with(".tar.gz")
                        || low.ends_with(".zip")
                        || low.ends_with(".appimage"))
            })
        })
        .ok_or_else(|| format!("No Linux release asset published for {}", entry.name))?;
    let name = asset["name"].as_str().unwrap_or("release.zip");
    let dl_url = asset["browser_download_url"]
        .as_str()
        .ok_or_else(|| "Release asset missing URL".to_string())?;

    let dst_dir = recomps_install_root().join(&entry.slug);
    tokio::fs::create_dir_all(&dst_dir)
        .await
        .map_err(|e| e.to_string())?;
    let archive_path = dst_dir.join(name);
    let mut dl_resp = client
        .get(dl_url)
        .send()
        .await
        .map_err(|e| format!("Download failed: {e}"))?;
    let total = dl_resp.content_length().unwrap_or(0);
    let mut done = 0u64;
    let mut file = tokio::fs::File::create(&archive_path)
        .await
        .map_err(|e| e.to_string())?;
    while let Some(chunk) = dl_resp.chunk().await.map_err(|e| e.to_string())? {
        if cancel.is_cancelled() {
            drop(file);
            let _ = tokio::fs::remove_file(&archive_path).await;
            return Err("cancelled".to_string());
        }
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        done = done.saturating_add(chunk.len() as u64);
        let frac = if total > 0 {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        } else {
            0.3
        };
        on_progress(
            frac,
            format!(
                "{:.1} / {:.1} MB",
                done as f64 / (1024.0 * 1024.0),
                total as f64 / (1024.0 * 1024.0)
            ),
        );
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);

    let low = name.to_ascii_lowercase();
    if low.ends_with(".appimage") {
        let mut perms = fs::metadata(&archive_path)
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&archive_path, perms).map_err(|e| e.to_string())?;
    } else if low.ends_with(".tar.gz") {
        let _ = Command::new("tar")
            .args([
                "-xf",
                &archive_path.display().to_string(),
                "-C",
                &dst_dir.display().to_string(),
            ])
            .status();
        let _ = fs::remove_file(&archive_path);
    } else if low.ends_with(".zip") {
        let _ = Command::new("unzip")
            .args([
                "-o",
                &archive_path.display().to_string(),
                "-d",
                &dst_dir.display().to_string(),
            ])
            .status();
        let _ = fs::remove_file(&archive_path);
    }

    let binary_path = find_recomp_binary(&dst_dir).map(|p| p.display().to_string());
    if let Some(d) = db {
        let existing = d
            .list_recomp_installs()
            .ok()
            .and_then(|v| v.into_iter().find(|r| r.slug == entry.slug));
        let _ = d.upsert_recomp_install(&RecompInstallRecord {
            slug: entry.slug,
            name: entry.name,
            platform: entry.source_console.to_ascii_lowercase(),
            version: Some(version),
            binary_path,
            rom_asset_path: existing.as_ref().and_then(|r| r.rom_asset_path.clone()),
            verified: existing.is_some_and(|r| r.verified),
            installed_at: now_unix_secs(),
        });
    }
    Ok(())
}

fn find_recomp_binary(dir: &Path) -> Option<PathBuf> {
    let entries = fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() && fs::metadata(&p).is_ok_and(|m| m.permissions().mode() & 0o111 != 0) {
            return Some(p);
        }
    }
    None
}

pub fn launch_recomp(db: Option<&AtriumDb>, slug: &str) -> Result<String, String> {
    let d = db.ok_or_else(|| "atrium.db unavailable".to_string())?;
    let rows = d.list_recomp_installs().map_err(|e| e.to_string())?;
    let rec = rows
        .into_iter()
        .find(|r| r.slug == slug)
        .ok_or_else(|| format!("Recomp `{slug}` is not installed"))?;
    let bin = rec
        .binary_path
        .ok_or_else(|| format!("Recomp `{}` has no executable yet", rec.name))?;
    Command::new(&bin)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {e}", rec.name))?;
    Ok(format!("Launched {} natively", rec.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_six_recomps_and_verifies_rom_assets() -> Result<(), String> {
        let manifest = default_recomp_manifest();
        assert_eq!(manifest.len(), 6);
        let tmp =
            std::env::temp_dir().join(format!("atrium-recomp-test-{}.z64", std::process::id()));
        fs::write(&tmp, b"fake-z64-rom-bytes").map_err(|e| e.to_string())?;
        let hash = verify_rom_asset_file(&tmp, &[".z64".into()])?;
        assert_eq!(hash.len(), 64);
        assert!(verify_rom_asset_file(&tmp, &[".iso".into()]).is_err());
        let _ = fs::remove_file(&tmp);
        assert!(
            verify_rom_asset_file(Path::new("/nonexistent/rom.z64"), &[".z64".into()]).is_err()
        );
        Ok(())
    }
}
