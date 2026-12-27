//! Built-in PS2 Memory Card Manager (`.ps2`): inspect, create 8/16/32/64 MB
//! formatted cards with the canonical PS2 header magic, and create timestamped backups.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

pub const PS2_MEMCARD_MAGIC: &[u8] = b"Sony PS2 Memory Card Format ";
const ECC_8MB_BYTES: usize = 8_650_752;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ps2MemcardInfo {
    pub name: String,
    pub path: String,
    pub size_mb: u32,
    pub formatted: bool,
    pub modified_unix: u64,
}

#[must_use]
pub fn memcards_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
    let h = PathBuf::from(home);
    vec![
        h.join(".config/PCSX2/memcards"),
        h.join(".var/app/net.pcsx2.PCSX2/config/PCSX2/memcards"),
    ]
}

#[must_use]
pub fn primary_memcards_dir() -> PathBuf {
    let dirs = memcards_dirs();
    for d in &dirs {
        if d.is_dir() {
            return d.clone();
        }
    }
    dirs[0].clone()
}

fn inspect_memcard(path: &Path) -> Option<Ps2MemcardInfo> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mut header = [0u8; 32];
    let mut f = File::open(path).ok()?;
    let n = f.read(&mut header).ok()?;
    let formatted =
        n >= PS2_MEMCARD_MAGIC.len() && &header[..PS2_MEMCARD_MAGIC.len()] == PS2_MEMCARD_MAGIC;
    let size_mb = u32::try_from(meta.len() / (1024 * 1024))
        .unwrap_or(0)
        .max(1);
    let modified_unix = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let name = path.file_name()?.to_string_lossy().to_string();
    Some(Ps2MemcardInfo {
        name,
        path: path.display().to_string(),
        size_mb,
        formatted,
        modified_unix,
    })
}

#[must_use]
pub fn list_ps2_memcards() -> Vec<Ps2MemcardInfo> {
    let mut out = Vec::new();
    for dir in memcards_dirs() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ps2") || e.eq_ignore_ascii_case("mcd"))
                && let Some(info) = inspect_memcard(&p)
            {
                out.push(info);
            }
        }
    }
    out.sort_by_key(|c| c.name.to_lowercase());
    out
}

/// Validates and creates a PS2 `.ps2` memory card inside `target_dir`.
pub fn create_ps2_memcard_in(
    target_dir: &Path,
    name: &str,
    size_mb: u32,
) -> Result<Ps2MemcardInfo, String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err("Invalid memory card name".to_string());
    }
    let scale = match size_mb {
        8 => 1,
        16 => 2,
        32 => 4,
        64 => 8,
        _ => return Err("Supported PS2 memory card sizes are 8, 16, 32, or 64 MB".to_string()),
    };
    let filename = if trimmed.to_ascii_lowercase().ends_with(".ps2") {
        trimmed.to_string()
    } else {
        format!("{trimmed}.ps2")
    };
    fs::create_dir_all(target_dir).map_err(|e| format!("mkdir memcards: {e}"))?;
    let path = target_dir.join(&filename);
    if path.exists() {
        return Err(format!("Memory card `{filename}` already exists"));
    }

    let total_bytes = ECC_8MB_BYTES * scale;
    let mut file = File::create(&path).map_err(|e| format!("create memcard: {e}"))?;
    file.write_all(PS2_MEMCARD_MAGIC)
        .map_err(|e| format!("write memcard magic: {e}"))?;
    file.set_len(total_bytes as u64)
        .map_err(|e| format!("size memcard: {e}"))?;
    drop(file);

    inspect_memcard(&path).ok_or_else(|| "Failed to inspect newly created memory card".to_string())
}

pub fn create_ps2_memcard(name: &str, size_mb: u32) -> Result<Ps2MemcardInfo, String> {
    create_ps2_memcard_in(&primary_memcards_dir(), name, size_mb)
}

/// Copies a `.ps2` memory card into `<parent>/backups/<stem>-<unix_ts>.ps2`.
pub fn backup_ps2_memcard(card_path: &Path) -> Result<PathBuf, String> {
    if !card_path.is_file() {
        return Err("Memory card file does not exist".to_string());
    }
    let parent = card_path
        .parent()
        .ok_or_else(|| "Invalid memory card path".to_string())?;
    let backups = parent.join("backups");
    fs::create_dir_all(&backups).map_err(|e| format!("mkdir backups: {e}"))?;
    let stem = card_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("memcard");
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let dst = backups.join(format!("{stem}-{ts}.ps2"));
    fs::copy(card_path, &dst).map_err(|e| format!("backup copy failed: {e}"))?;
    Ok(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_inspects_and_backs_up_ps2_memcard() -> Result<(), String> {
        let dir = std::env::temp_dir().join(format!("atrium-mc-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let card = create_ps2_memcard_in(&dir, "MainCard", 8)?;
        assert!(card.formatted);
        assert_eq!(card.size_mb, 8);
        assert!(card.name.ends_with(".ps2"));

        assert!(create_ps2_memcard_in(&dir, "../evil", 8).is_err());
        assert!(create_ps2_memcard_in(&dir, "WeirdSize", 12).is_err());

        let backup = backup_ps2_memcard(Path::new(&card.path))?;
        assert!(backup.is_file());
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
