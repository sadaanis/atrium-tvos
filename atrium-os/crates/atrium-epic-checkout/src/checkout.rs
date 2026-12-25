//! Post-purchase URL detection and `InputPlumber` / sync payload helpers.

use atrium_ipc::InputRoutingMode;
use atrium_ipc::dbus::{BUS_TVD, IFACE_HARDWARE, PATH_HARDWARE};
use serde::{Deserialize, Serialize};

/// Event emitted to trigger immediate `hydra-epic` library sync and an "Install Now" toast.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EpicPurchaseEvent {
    pub url: String,
    pub trigger_sync: bool,
    pub toast_message: String,
}

/// Detects Epic Games Store order completion / thank-you / receipt URLs.
#[must_use]
pub fn is_epic_purchase_complete_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    let is_epic_host = lower.contains("epicgames.com") || lower.contains("store.epicgames.");
    if !is_epic_host {
        return false;
    }
    lower.contains("/purchase/thank-you")
        || lower.contains("/order-confirmation")
        || lower.contains("/checkout/complete")
        || lower.contains("receipt=")
}

/// Builds a sync event payload when a completed purchase URL is observed.
#[must_use]
pub fn purchase_event_for_url(url: &str) -> Option<EpicPurchaseEvent> {
    if !is_epic_purchase_complete_url(url) {
        return None;
    }
    Some(EpicPurchaseEvent {
        url: url.to_string(),
        trigger_sync: true,
        toast_message: "Purchase complete — syncing Epic library (Install Now)".to_string(),
    })
}

/// Requests `atrium-tvd` to switch `InputPlumber` into stick-to-mouse CAPTCHA mode or restore.
pub async fn set_input_routing(mode: InputRoutingMode) {
    let mode_str = match mode {
        InputRoutingMode::MouseCaptcha => "captcha",
        InputRoutingMode::Shell => "shell",
        InputRoutingMode::OverlayTrap => "overlay",
        InputRoutingMode::Game => "game",
        InputRoutingMode::SteamBigPicture => "steam",
    };
    let Ok(conn) = zbus::Connection::system().await else {
        return;
    };
    let _ = conn
        .call_method(
            Some(BUS_TVD),
            PATH_HARDWARE,
            Some(IFACE_HARDWARE),
            "SetInputRouting",
            &(mode_str,),
        )
        .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_epic_post_purchase_urls() {
        assert!(is_epic_purchase_complete_url(
            "https://store.epicgames.com/en-US/purchase/thank-you?orderId=123"
        ));
        assert!(is_epic_purchase_complete_url(
            "https://www.epicgames.com/store/order-confirmation"
        ));
        assert!(!is_epic_purchase_complete_url(
            "https://store.epicgames.com/en-US/p/fortnite"
        ));
        assert!(!is_epic_purchase_complete_url(
            "https://example.com/purchase/thank-you"
        ));
    }
}
