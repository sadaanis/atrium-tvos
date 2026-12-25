//! System-wide Flatpak helper wrapping `flatpak --system` for Flathub Store installs
//! while keeping per-user app data strictly isolated under `~/.var/app`.

/// Builds `flatpak` CLI arguments to install an app system-wide non-interactively.
#[must_use]
pub fn build_system_install_args(app_id: &str) -> Vec<String> {
    vec![
        "install".into(),
        "--system".into(),
        "--noninteractive".into(),
        "-y".into(),
        "flathub".into(),
        app_id.to_string(),
    ]
}

/// Builds `flatpak` CLI arguments to remove a system-wide app non-interactively.
#[must_use]
pub fn build_system_uninstall_args(app_id: &str) -> Vec<String> {
    vec![
        "uninstall".into(),
        "--system".into(),
        "--noninteractive".into(),
        "-y".into(),
        app_id.to_string(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_system_scope_for_shared_binaries() {
        let args = build_system_install_args("tv.kodi.Kodi");
        assert!(args.contains(&"--system".to_string()));
        assert!(args.contains(&"tv.kodi.Kodi".to_string()));
    }
}
