//! Steam storefront & Big Picture command builders (Spec §5.2).
//!
//! Keeps official `steam -silent` warm in the background, dispatches `steam://store/<appid>`
//! or `steam -gamepadui`, and strictly avoids `-steamos3` unless `steamos-session-select`
//! is mapped back to `AtriumShell`.

/// Background warm-up argv for official Steam client.
#[must_use]
pub fn steam_warmup_command() -> Vec<String> {
    vec!["steam".into(), "-silent".into()]
}

/// Opens a specific Steam store product page inside the warmed client.
#[must_use]
pub fn steam_store_command(appid: u32) -> Vec<String> {
    vec!["steam".into(), format!("steam://store/{appid}")]
}

/// Launches Steam Big Picture (`-gamepadui`).
/// Only appends `-steamos3` when `steamos_session_select_mapped` is explicitly `true`.
#[must_use]
pub fn steam_big_picture_command(steamos_session_select_mapped: bool) -> Vec<String> {
    let mut args = vec!["steam".into(), "-gamepadui".into()];
    if steamos_session_select_mapped {
        args.push("-steamos3".into());
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_warmup_and_store_uri() {
        assert_eq!(steam_warmup_command(), vec!["steam", "-silent"]);
        assert_eq!(
            steam_store_command(1091500),
            vec!["steam", "steam://store/1091500"]
        );
    }

    #[test]
    fn avoids_steamos3_unless_session_select_mapped() {
        let default_args = steam_big_picture_command(false);
        assert!(default_args.contains(&"-gamepadui".to_string()));
        assert!(!default_args.contains(&"-steamos3".to_string()));

        let mapped_args = steam_big_picture_command(true);
        assert!(mapped_args.contains(&"-gamepadui".to_string()));
        assert!(mapped_args.contains(&"-steamos3".to_string()));
    }
}
