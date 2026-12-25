//! `org.atrium.Compositor` D-Bus service controlling the 4 planes, spatial shaders,
//! refresh rate/VRR/HDR/tearing, and focus-trap notifications.

use std::sync::{Arc, Mutex};

use atrium_ipc::dbus::{BUS_COMPOSITOR, BUS_TVD, IFACE_HARDWARE, PATH_COMPOSITOR, PATH_HARDWARE};
use atrium_ipc::{CompositorPlane, InputRoutingMode, RefreshPreset, Sharpness, SpatialScaler};
use zbus::{connection, interface};

use crate::state::SharedControlState;

/// D-Bus object implementing `org.atrium.Compositor`.
pub struct CompositorIpc {
    control: Arc<Mutex<SharedControlState>>,
}

impl CompositorIpc {
    #[must_use]
    pub fn new(control: Arc<Mutex<SharedControlState>>) -> Self {
        Self { control }
    }
}

#[interface(name = "org.atrium.Compositor")]
impl CompositorIpc {
    /// Shows or hides one of the 4 planes (`0`=Content, `1`=Shell, `2`=Modal, `3`=Overlay).
    fn set_plane_visible(&self, plane_index: u8, visible: bool) -> zbus::fdo::Result<()> {
        let plane = match plane_index {
            0 => CompositorPlane::Content,
            1 => CompositorPlane::Shell,
            2 => CompositorPlane::Modal,
            3 => CompositorPlane::Overlay,
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "invalid plane index {other}"
                )));
            }
        };
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        ctrl.planes.set_plane_visible(plane, visible);
        tracing::info!(?plane, visible, focused = ?ctrl.planes.focused_plane(), "plane updated");
        Ok(())
    }

    /// Toggles the optional PS5-style TV bottom quick-action pill on Layer 3.
    fn set_tv_pill_visible(&self, visible: bool) -> zbus::fdo::Result<()> {
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        ctrl.planes.set_tv_pill_visible(visible);
        Ok(())
    }

    /// Configures the built-in spatial scaler (`off`/`fsr1`/`nis`/`integer`) and `0..=100` sharpness.
    fn set_spatial_scaler(&self, scaler: &str, sharpness: u8) -> zbus::fdo::Result<()> {
        let parsed = match scaler.trim().to_ascii_lowercase().as_str() {
            "off" | "none" => SpatialScaler::Off,
            "fsr" | "fsr1" => SpatialScaler::Fsr1,
            "nis" => SpatialScaler::Nis,
            "integer" => SpatialScaler::Integer,
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "unknown spatial scaler '{other}'"
                )));
            }
        };
        let validated = Sharpness::try_new(sharpness)
            .map_err(|e| zbus::fdo::Error::InvalidArgs(e.to_string()))?;
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        ctrl.scaler = parsed;
        ctrl.sharpness = validated;
        ctrl.planes
            .set_spatial_shader_active(parsed != SpatialScaler::Off);
        Ok(())
    }

    /// Sets the compositor frame pacing refresh preset (`30`/`40`/`60`/`90`/`120`).
    fn set_refresh_hz(&self, hz: u32) -> zbus::fdo::Result<()> {
        let preset = match hz {
            30 => RefreshPreset::Hz30,
            40 => RefreshPreset::Hz40,
            60 => RefreshPreset::Hz60,
            90 => RefreshPreset::Hz90,
            120 => RefreshPreset::Hz120,
            other => {
                return Err(zbus::fdo::Error::InvalidArgs(format!(
                    "unsupported refresh preset {other} Hz"
                )));
            }
        };
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        ctrl.presentation.refresh = preset;
        Ok(())
    }

    /// Updates VRR, tearing, and HDR10 toggles.
    fn set_presentation_flags(
        &self,
        vrr: bool,
        tearing: bool,
        hdr10: bool,
    ) -> zbus::fdo::Result<()> {
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        ctrl.presentation.vrr_enabled = vrr;
        ctrl.presentation.tearing_allowed = tearing;
        ctrl.presentation.hdr10.enabled = hdr10;
        Ok(())
    }

    /// Returns the currently focused plane index (`0..=3`).
    fn focused_plane(&self) -> zbus::fdo::Result<u8> {
        let ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        Ok(ctrl.planes.focused_plane().index())
    }

    /// Returns whether direct scanout is currently eligible.
    fn direct_scanout_eligible(&self) -> zbus::fdo::Result<bool> {
        let ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        Ok(ctrl.planes.can_direct_scanout())
    }

    /// Requests graceful compositor shutdown.
    fn quit(&self) -> zbus::fdo::Result<()> {
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| zbus::fdo::Error::Failed("compositor state lock poisoned".to_string()))?;
        ctrl.quit_requested = true;
        Ok(())
    }
}

/// Spawns a background thread hosting `org.atrium.Compositor` on the session bus.
pub fn spawn_ipc_server(control: Arc<Mutex<SharedControlState>>) {
    let spawned = std::thread::Builder::new()
        .name("atrium-compositor-ipc".to_string())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                tracing::warn!("failed to create Tokio runtime for compositor D-Bus IPC");
                return;
            };
            rt.block_on(async move {
                let service = CompositorIpc::new(control);
                let conn = match connection::Builder::session() {
                    Ok(builder) => builder
                        .name(BUS_COMPOSITOR)
                        .and_then(|b| b.serve_at(PATH_COMPOSITOR, service)),
                    Err(e) => {
                        tracing::warn!(error = %e, "session D-Bus unavailable; running without IPC");
                        return;
                    }
                };
                match conn {
                    Ok(builder) => match builder.build().await {
                        Ok(_connection) => {
                            tracing::info!("serving {BUS_COMPOSITOR} at {PATH_COMPOSITOR}");
                            std::future::pending::<()>().await;
                        }
                        Err(e) => {
                            tracing::warn!(error = %e, "failed to claim {BUS_COMPOSITOR} on session bus");
                        }
                    },
                    Err(e) => {
                        tracing::warn!(error = %e, "failed to register compositor D-Bus object");
                    }
                }
            });
        });

    if let Err(e) = spawned {
        tracing::warn!(error = %e, "could not spawn compositor IPC thread");
    }
}

/// Non-blocking notification asking `atrium-tvd` to switch `InputPlumber` routing mode
/// when Layer 2 (Modal) or Layer 3 (Overlay) opens or closes.
pub fn notify_tvd_routing(mode: InputRoutingMode) {
    let mode_str = match mode {
        InputRoutingMode::Game => "game",
        InputRoutingMode::Shell => "shell",
        InputRoutingMode::OverlayTrap => "overlay",
        InputRoutingMode::MouseCaptcha => "captcha",
        InputRoutingMode::SteamBigPicture => "steam",
    };
    let _ = std::thread::Builder::new()
        .name("atrium-routing-notify".to_string())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let conn = match zbus::Connection::system().await {
                    Ok(c) => c,
                    Err(_) => match zbus::Connection::session().await {
                        Ok(c) => c,
                        Err(_) => return,
                    },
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
            });
        });
}
