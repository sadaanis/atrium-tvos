//! Async D-Bus client connecting `AtriumShell` to `atrium-tvd` (`org.atrium.Tvd`).
//!
//! Automatically tries the system bus first, then the session bus (non-root dev mode),
//! and gracefully falls back to local defaults if `atrium-tvd` is not running.

use atrium_ipc::dbus::{
    BUS_TVD, IFACE_GAME_LAUNCHER, IFACE_HARDWARE, IFACE_SYSTEM, PATH_GAME_LAUNCHER, PATH_HARDWARE,
    PATH_SYSTEM,
};
use atrium_ipc::{EacDiagnostic, FeatureFlags, GpuInfo};
use zbus::Connection;

/// Lightweight async wrapper around `org.atrium.Tvd`.
#[derive(Clone)]
pub struct TvdClient {
    conn: Connection,
}

impl TvdClient {
    /// Connects to `atrium-tvd` on system bus (or session bus in dev mode).
    pub async fn connect() -> Option<Self> {
        if let Ok(conn) = Connection::system().await
            && conn
                .call_method(
                    Some(BUS_TVD),
                    PATH_SYSTEM,
                    Some(IFACE_SYSTEM),
                    "Version",
                    &(),
                )
                .await
                .is_ok()
        {
            return Some(Self { conn });
        }
        let conn = Connection::session().await.ok()?;
        Some(Self { conn })
    }

    pub async fn probe_gpu(&self) -> Option<GpuInfo> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_HARDWARE,
                Some(IFACE_HARDWARE),
                "ProbeGpuJson",
                &(),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub async fn eac_status(&self) -> Option<EacDiagnostic> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_GAME_LAUNCHER,
                Some(IFACE_GAME_LAUNCHER),
                "EacStatusJson",
                &(),
            )
            .await
            .ok()?;
        let raw: String = reply.body().deserialize().ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub async fn get_features(&self) -> FeatureFlags {
        let Ok(reply) = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "GetFeaturesJson",
                &(),
            )
            .await
        else {
            return FeatureFlags::default();
        };
        let Ok(raw) = reply.body().deserialize::<String>() else {
            return FeatureFlags::default();
        };
        parse_features_or_default(&raw)
    }

    pub async fn set_features(&self, flags: &FeatureFlags) -> Result<(), String> {
        let json = serde_json::to_string(flags).map_err(|e| format!("encode error: {e}"))?;
        self.conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "SetFeaturesJson",
                &(json,),
            )
            .await
            .map_err(|e| format!("D-Bus SetFeaturesJson failed: {e}"))?;
        Ok(())
    }

    pub async fn set_power_profile(&self, profile: &str) -> Result<String, String> {
        let reply = self
            .conn
            .call_method(
                Some(BUS_TVD),
                PATH_SYSTEM,
                Some(IFACE_SYSTEM),
                "SetPowerProfile",
                &(profile,),
            )
            .await
            .map_err(|e| format!("D-Bus SetPowerProfile failed: {e}"))?;
        reply
            .body()
            .deserialize::<String>()
            .map_err(|e| format!("decode error: {e}"))
    }
}

/// Parses feature flags JSON, falling back to Spec §4.3 recommended defaults on error.
#[must_use]
pub fn parse_features_or_default(raw: &str) -> FeatureFlags {
    serde_json::from_str(raw).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_features_or_falls_back_to_spec_defaults() {
        let fallback = parse_features_or_default("not-json");
        assert!(fallback.storefronts);
        assert!(!fallback.holyarrs);

        let custom = parse_features_or_default(
            r#"{"storefronts":true,"auto_upscaling":true,"aio_media_hub":true,"couch_ai":false,"holyarrs":true,"guided_eac_v2":false,"desktop_mode":false,"windows_mode":false,"reduced_motion":true}"#,
        );
        assert!(!custom.couch_ai);
        assert!(custom.holyarrs);
        assert!(custom.reduced_motion);
    }
}
