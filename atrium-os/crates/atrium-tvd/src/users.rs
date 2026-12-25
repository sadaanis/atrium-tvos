//! Multi-user isolation manager (`org.atrium.UserManager`).
//!
//! Enforces strict 1:1 Linux user isolation per profile, rejects Steam/Epic as OS login
//! providers, separates saves/prefixes/WebViews/Flatpak data, and shares `/var/lib/atrium/games`.

use std::path::Path;

use atrium_ipc::dbus::SHARED_GAMES_DIR;
use atrium_ipc::{AtriumError, AuthMethod, ProfileKind, UserProfile, validate_username};
use pam_atrium_pin::PinStore;
use zbus::interface;

/// Builds the exact isolated paths and shared game directory for a Linux console user.
#[must_use]
pub fn build_profile_layout(
    username: &str,
    display_name: &str,
    uid: u32,
    kind: ProfileKind,
    auth_method: AuthMethod,
) -> UserProfile {
    let home = format!("/home/{username}");
    UserProfile {
        username: username.to_string(),
        display_name: display_name.to_string(),
        uid,
        kind,
        auth_method,
        prefix_dir: format!("{home}/.local/share/atrium/prefixes"),
        epic_webview_dir: format!("{home}/.local/share/atrium/epic-webview"),
        flatpak_data_dir: format!("{home}/.var/app"),
        home_dir: home,
        shared_games_dir: SHARED_GAMES_DIR.to_string(),
        nostr_pubkey: None,
        iroh_endpoint_id: None,
    }
}

/// Validates and plans a new OS profile creation without mutating the host unless executed as root.
pub fn validate_new_profile(
    username: &str,
    raw_kind: &str,
) -> Result<(String, ProfileKind), AtriumError> {
    let clean = username.trim().to_ascii_lowercase();
    validate_username(&clean)?;
    let kind = ProfileKind::parse_strict(raw_kind)?;
    Ok((clean, kind))
}

/// Generates the `useradd` argument list enforcing `gamers` group membership and `/home/<user>`.
#[must_use]
pub fn useradd_args(username: &str, display_name: &str) -> Vec<String> {
    vec![
        "-m".into(),
        "-c".into(),
        display_name.to_string(),
        "-G".into(),
        "gamers,video,audio,input".into(),
        "-s".into(),
        "/bin/bash".into(),
        username.to_string(),
    ]
}

/// D-Bus service implementing `org.atrium.UserManager`.
#[derive(Debug, Default)]
pub struct UserManagerService;

impl UserManagerService {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

#[interface(name = "org.atrium.UserManager")]
impl UserManagerService {
    /// Validates a requested OS profile kind (explicitly rejects Steam/Epic).
    fn validate_profile_request(&self, username: &str, kind: &str) -> zbus::fdo::Result<String> {
        let (clean, parsed) = validate_new_profile(username, kind)
            .map_err(|e| zbus::fdo::Error::InvalidArgs(e.to_string()))?;
        let layout = build_profile_layout(&clean, &clean, 0, parsed, AuthMethod::Passwordless);
        serde_json::to_string(&layout)
            .map_err(|e| zbus::fdo::Error::Failed(format!("serialization error: {e}")))
    }

    /// Enrolls a 4-button controller PIN for `uid` in `/etc/atrium/pins/<uid>.hash`.
    /// Caller UID is resolved from the D-Bus daemon via `GetConnectionUnixUser`.
    async fn enroll_controller_pin(
        &self,
        #[zbus(connection)] conn: &zbus::Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
        uid: u32,
        pin_tokens: &str,
    ) -> zbus::fdo::Result<()> {
        let caller_uid = crate::auth::resolve_caller_uid(conn, &header)
            .await
            .map_err(|e| zbus::fdo::Error::AccessDenied(e.to_string()))?;
        crate::auth::check_caller_uid(caller_uid, true)
            .map_err(|e| zbus::fdo::Error::AccessDenied(e.to_string()))?;
        let store = PinStore::default();
        store
            .enroll(uid, pin_tokens)
            .map_err(|e| zbus::fdo::Error::Failed(e.to_string()))
    }

    /// Returns the `useradd` argv plan for creating an isolated console Linux user.
    fn useradd_plan_json(&self, username: &str, display_name: &str) -> zbus::fdo::Result<String> {
        let (clean, _) = validate_new_profile(username, "local")
            .map_err(|e| zbus::fdo::Error::InvalidArgs(e.to_string()))?;
        let args = useradd_args(&clean, display_name);
        serde_json::to_string(&args)
            .map_err(|e| zbus::fdo::Error::Failed(format!("serialization error: {e}")))
    }

    /// Returns the shared games directory (`setgid gamers`).
    fn shared_games_dir(&self) -> String {
        SHARED_GAMES_DIR.to_string()
    }

    /// Verifies that the shared games directory exists on disk.
    fn shared_games_ready(&self) -> bool {
        Path::new(SHARED_GAMES_DIR).is_dir()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_steam_and_epic_os_logins() {
        assert!(matches!(
            validate_new_profile("alice", "steam"),
            Err(AtriumError::ForbiddenLoginProvider(_))
        ));
        assert!(matches!(
            validate_new_profile("bob", "epic"),
            Err(AtriumError::ForbiddenLoginProvider(_))
        ));
        assert!(validate_new_profile("alice", "local").is_ok());
        assert!(validate_new_profile("bob", "hydra").is_ok());
        assert!(validate_new_profile("carol", "decentralized").is_ok());
        assert!(validate_new_profile("dave", "hybrid").is_ok());
    }

    #[test]
    fn isolates_per_user_paths_while_sharing_games() {
        let p1 = build_profile_layout(
            "alice",
            "Alice",
            1001,
            ProfileKind::Local,
            AuthMethod::Passwordless,
        );
        let p2 = build_profile_layout(
            "bob",
            "Bob",
            1002,
            ProfileKind::Hydra,
            AuthMethod::ControllerPin,
        );
        assert_ne!(p1.prefix_dir, p2.prefix_dir);
        assert_ne!(p1.epic_webview_dir, p2.epic_webview_dir);
        assert_ne!(p1.flatpak_data_dir, p2.flatpak_data_dir);
        assert_eq!(p1.shared_games_dir, SHARED_GAMES_DIR);
        assert_eq!(p2.shared_games_dir, SHARED_GAMES_DIR);
    }
}
