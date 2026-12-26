//! Persistent console profile store (`~/.local/share/atrium/profiles.json`).
//!
//! Strictly enforces the 4 OS profile kinds (`Atrium ID`, `Hydra`, `Atrium + Hydra`, `Local`).
//! Never invents fake placeholder accounts.

use std::fs;
use std::path::PathBuf;

use atrium_ipc::ProfileKind;
use serde::{Deserialize, Serialize};

/// Persisted console user profile entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConsoleProfile {
    pub username: String,
    pub display_name: String,
    pub kind: ProfileKind,
    pub has_pin: bool,
    pub pin_tokens: Vec<String>,
    pub hydra_handle: Option<String>,
    pub iroh_endpoint_id: Option<String>,
}

impl ConsoleProfile {
    #[must_use]
    pub const fn provider_pill(&self) -> &'static str {
        match self.kind {
            ProfileKind::DecentralizedAtriumId => "Atrium ID",
            ProfileKind::Hydra => "Hydra",
            ProfileKind::Hybrid => "Atrium + Hydra",
            ProfileKind::Local => "Local",
        }
    }
}

fn profiles_path() -> Option<PathBuf> {
    let home = std::env::var("HOME").ok()?;
    Some(PathBuf::from(home).join(".local/share/atrium/profiles.json"))
}

/// Loads saved profiles from disk, seeding only the real active OS user if empty.
#[must_use]
pub fn load_profiles(active_user: &str) -> Vec<ConsoleProfile> {
    if let Some(path) = profiles_path()
        && let Ok(raw) = fs::read_to_string(&path)
        && let Ok(list) = serde_json::from_str::<Vec<ConsoleProfile>>(&raw)
        && !list.is_empty()
    {
        return list;
    }
    vec![ConsoleProfile {
        username: active_user.to_string(),
        display_name: active_user.to_string(),
        kind: ProfileKind::Local,
        has_pin: false,
        pin_tokens: Vec::new(),
        hydra_handle: None,
        iroh_endpoint_id: None,
    }]
}

/// Persists profiles atomically via temporary file + rename (`~/.local/share/atrium/profiles.json`).
pub fn save_profiles(profiles: &[ConsoleProfile]) -> Result<(), String> {
    let Some(path) = profiles_path() else {
        return Err("HOME is not set".into());
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("failed to create profile dir: {e}"))?;
    }
    let json = serde_json::to_vec_pretty(profiles).map_err(|e| format!("encode error: {e}"))?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| format!("write temp error: {e}"))?;
    fs::rename(&tmp, &path).map_err(|e| format!("atomic rename error: {e}"))
}
