//! Souvenir screenshot capture via Wayland screencopy (`grim`) and DB persistence.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use atrium_db::{AtriumDb, SouvenirRecord};

/// Resolves `$XDG_DATA_HOME/atrium/souvenirs` (fallback `~/.local/share/atrium/souvenirs`).
#[must_use]
pub fn souvenirs_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        return PathBuf::from(xdg).join("atrium/souvenirs");
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join(".local/share/atrium/souvenirs")
}

fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    out.trim_matches('_').chars().take(48).collect()
}

/// Captures a real Wayland frame screenshot via `grim` and inserts it into `atrium.db`.
pub fn capture_souvenir(
    db: Option<&AtriumDb>,
    game_key: &str,
    achievement_id: Option<&str>,
    title: &str,
) -> Result<SouvenirRecord, String> {
    let dir = souvenirs_dir();
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create souvenirs dir: {e}"))?;
    let now = atrium_db::now_unix_secs();
    let slug = slugify(if game_key.is_empty() { title } else { game_key });
    let file_name = format!(
        "{}_{}_{}.png",
        if slug.is_empty() { "atrium" } else { &slug },
        now,
        std::process::id()
    );
    let img_path = dir.join(file_name);

    let status = Command::new("grim")
        .arg(&img_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("failed to invoke grim screencopy: {e}"))?;
    if !status.success() || !img_path.is_file() {
        return Err("Wayland screencopy (grim) failed to capture a frame".to_string());
    }

    let mut rec = SouvenirRecord {
        id: None,
        game_key: game_key.to_string(),
        achievement_id: achievement_id.map(str::to_string),
        title: title.to_string(),
        image_path: img_path.display().to_string(),
        captured_at: now,
    };
    if let Some(store) = db
        && let Ok(id) = store.insert_souvenir(&rec)
    {
        rec.id = Some(id);
    }
    Ok(rec)
}
