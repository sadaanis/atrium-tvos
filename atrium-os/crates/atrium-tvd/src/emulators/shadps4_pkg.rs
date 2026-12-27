//! Guided shadPS4 `.pkg` Base + Update/Patch inspector and installer.

use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use atrium_db::{AtriumDb, RomEntryRecord};
use serde::{Deserialize, Serialize};

use super::registry::emulators_dir;

pub const PS4_PKG_MAGIC: &[u8] = b"\x7fCNT";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ps4PkgInfo {
    pub path: String,
    pub content_id: String,
    pub title_id: String,
    pub is_update: bool,
    pub size_bytes: u64,
}

/// Parses the PS4 PKG header (`\x7fCNT` magic + Content ID at offset `0x40`).
pub fn inspect_ps4_pkg(path: &Path) -> Result<Ps4PkgInfo, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot read PKG file: {e}"))?;
    if !meta.is_file() {
        return Err("PKG path is not a regular file".to_string());
    }
    let mut f = File::open(path).map_err(|e| format!("Open PKG failed: {e}"))?;
    let mut magic = [0u8; 4];
    f.read_exact(&mut magic)
        .map_err(|_| "File is too small to be a PS4 PKG".to_string())?;
    if magic != PS4_PKG_MAGIC {
        return Err("Invalid PS4 PKG header (expected 0x7FCNT magic)".to_string());
    }
    let mut content_buf = [0u8; 36];
    let content_id =
        if f.seek(SeekFrom::Start(0x40)).is_ok() && f.read_exact(&mut content_buf).is_ok() {
            String::from_utf8_lossy(&content_buf)
                .trim_matches(char::from(0))
                .trim()
                .to_string()
        } else {
            String::new()
        };
    let title_id = extract_title_id(&content_id).unwrap_or_else(|| "UNKNOWN".to_string());
    let fname_low = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let is_update = fname_low.contains("update")
        || fname_low.contains("patch")
        || content_id.to_ascii_uppercase().contains("-A");

    Ok(Ps4PkgInfo {
        path: path.display().to_string(),
        content_id,
        title_id,
        is_update,
        size_bytes: meta.len(),
    })
}

fn extract_title_id(content_id: &str) -> Option<String> {
    let parts: Vec<&str> = content_id.split('-').collect();
    if parts.len() >= 2 {
        let mid = parts[1].split('_').next()?;
        if mid.len() >= 9 {
            return Some(mid.to_ascii_uppercase());
        }
    }
    None
}

/// Validates that an optional Update/Patch `.pkg` matches the Base game's Title ID.
pub fn validate_base_and_update(
    base: &Ps4PkgInfo,
    update: Option<&Ps4PkgInfo>,
) -> Result<(), String> {
    if let Some(upd) = update
        && base.title_id != "UNKNOWN"
        && upd.title_id != "UNKNOWN"
        && base.title_id != upd.title_id
    {
        return Err(format!(
            "Update Title ID ({}) does not match Base game Title ID ({})",
            upd.title_id, base.title_id
        ));
    }
    Ok(())
}

/// Stages validated Base + optional Update `.pkg` under shadPS4 games dir and registers in `atrium.db`.
pub fn stage_ps4_pkg_install(
    db: Option<&AtriumDb>,
    base_path: &Path,
    update_path: Option<&Path>,
) -> Result<String, String> {
    let base = inspect_ps4_pkg(base_path)?;
    let upd = match update_path {
        Some(p) if !p.as_os_str().is_empty() => Some(inspect_ps4_pkg(p)?),
        _ => None,
    };
    validate_base_and_update(&base, upd.as_ref())?;

    let target_dir = emulators_dir()
        .join("shadps4")
        .join("games")
        .join(&base.title_id);
    fs::create_dir_all(&target_dir).map_err(|e| format!("mkdir shadps4 game dir: {e}"))?;
    let base_dst = target_dir.join(
        base_path
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("base.pkg")),
    );
    if base_dst != base_path {
        fs::copy(base_path, &base_dst).map_err(|e| format!("copy base PKG: {e}"))?;
    }
    if let Some(up) = update_path
        && !up.as_os_str().is_empty()
    {
        let upd_dst = target_dir.join(
            up.file_name()
                .unwrap_or_else(|| std::ffi::OsStr::new("update.pkg")),
        );
        if upd_dst != up {
            fs::copy(up, &upd_dst).map_err(|e| format!("copy update PKG: {e}"))?;
        }
    }

    if let Some(d) = db {
        let discs_json = serde_json::json!([{
            "index": 1,
            "label": "PS4 Base PKG",
            "path": base_dst.display().to_string(),
        }])
        .to_string();
        let _ = d.upsert_rom_entry(&RomEntryRecord {
            id: format!("ps4:{}", base.title_id.to_ascii_lowercase()),
            system: "ps4".to_string(),
            emulator_id: "shadps4".to_string(),
            title: base.title_id.clone(),
            matched_title: None,
            region: None,
            discs_json,
            active_disc_idx: 0,
            box_art_url: None,
            ps2_memcard: None,
            launchbox_id: None,
        });
    }
    Ok(format!(
        "Staged {} {} for shadPS4",
        base.title_id,
        if upd.is_some() {
            "(Base + Update)"
        } else {
            "(Base)"
        }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_fake_pkg(path: &Path, content_id: &str) -> Result<(), String> {
        let mut buf = vec![0u8; 0x80];
        buf[0..4].copy_from_slice(PS4_PKG_MAGIC);
        let bytes = content_id.as_bytes();
        buf[0x40..0x40 + bytes.len().min(36)].copy_from_slice(&bytes[..bytes.len().min(36)]);
        let mut f = File::create(path).map_err(|e| e.to_string())?;
        f.write_all(&buf).map_err(|e| e.to_string())
    }

    #[test]
    fn validates_ps4_pkg_magic_and_title_id_matching() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("atrium-pkg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

        let base_p = dir.join("game.pkg");
        let good_u = dir.join("game-update.pkg");
        let bad_u = dir.join("other-update.pkg");
        let fake_p = dir.join("notapkg.bin");

        write_fake_pkg(&base_p, "EP9000-CUSA00900_00-BLOODBORNE0000EU")?;
        write_fake_pkg(&good_u, "EP9000-CUSA00900_00-BLOODBORNE0000EU")?;
        write_fake_pkg(&bad_u, "EP9000-CUSA99999_00-OTHERGAME00000EU")?;
        fs::write(&fake_p, b"NOPE").map_err(|e| e.to_string())?;

        let b = inspect_ps4_pkg(&base_p)?;
        assert_eq!(b.title_id, "CUSA00900");
        assert!(validate_base_and_update(&b, Some(&inspect_ps4_pkg(&good_u)?)).is_ok());
        assert!(validate_base_and_update(&b, Some(&inspect_ps4_pkg(&bad_u)?)).is_err());
        assert!(inspect_ps4_pkg(&fake_p).is_err());
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
