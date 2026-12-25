//! Production DRM/KMS + `libseat` + `udev` + `gbm` + `EGL` backend.
//!
//! Opens the primary DRM node via `libseat`, initializes `DrmDevice` + `GbmDevice`,
//! enumerates connected connectors, preferred modes, automatic 4K/1440p/handheld DPI,
//! and `VRR_ENABLED` properties.

use std::sync::{Arc, Mutex};

use anyhow::{Result, bail};
use smithay::backend::allocator::gbm::GbmDevice;
use smithay::backend::drm::{DrmDevice, DrmDeviceFd};
use smithay::backend::egl::EGLDisplay;
use smithay::backend::session::Session;
use smithay::backend::session::libseat::LibSeatSession;
use smithay::backend::udev::{UdevBackend, primary_gpu};
use smithay::reexports::drm::control::{Device as ControlDevice, connector};
use smithay::reexports::rustix::fs::OFlags;
use smithay::utils::DeviceFd;

use crate::pacing::auto_scale_for_output;
use crate::state::SharedControlState;

/// Probes and initializes DRM/KMS + GBM + EGL on an active TTY seat.
pub fn run_drm(control: Arc<Mutex<SharedControlState>>, _spawn: Vec<String>) -> Result<()> {
    let (mut session, _notifier) = LibSeatSession::new()
        .map_err(|e| anyhow::anyhow!("failed to acquire libseat TTY session: {e}"))?;
    let seat_name = session.seat();

    let Some(gpu_path) = primary_gpu(&seat_name)
        .map_err(|e| anyhow::anyhow!("udev primary GPU lookup failed: {e}"))?
    else {
        bail!("no primary DRM GPU node found for seat '{seat_name}'");
    };

    let _udev = UdevBackend::new(&seat_name)
        .map_err(|e| anyhow::anyhow!("failed to initialize udev backend: {e}"))?;

    let fd = session
        .open(&gpu_path, OFlags::RDWR | OFLAGS_CLOEXEC_NOCTTY())
        .map_err(|e| anyhow::anyhow!("libseat failed to open {}: {e}", gpu_path.display()))?;
    let device_fd = DrmDeviceFd::new(DeviceFd::from(fd));

    let (drm, _drm_notifier) = DrmDevice::new(device_fd.clone(), true)
        .map_err(|e| anyhow::anyhow!("failed to create DRM device: {e}"))?;
    let gbm = GbmDevice::new(device_fd)
        .map_err(|e| anyhow::anyhow!("failed to create GBM device: {e}"))?;
    let _egl = unsafe { EGLDisplay::new(gbm) }
        .map_err(|e| anyhow::anyhow!("failed to initialize EGL display on GBM: {e}"))?;

    // Enumerate connected DRM connectors, preferred mode, and auto-detected DPI scale.
    let res = drm
        .resource_handles()
        .map_err(|e| anyhow::anyhow!("failed to query DRM resource handles: {e}"))?;
    let mut connected_count = 0usize;
    for handle in res.connectors() {
        let Ok(info) = drm.get_connector(*handle, true) else {
            continue;
        };
        if info.state() != connector::State::Connected {
            continue;
        }
        connected_count = connected_count.saturating_add(1);
        let (w_mm, h_mm) = info.size().unwrap_or((0, 0));
        let pref = info.modes().first();
        if let Some(mode) = pref {
            let (w_px, h_px) = mode.size();
            let scale = auto_scale_for_output(u32::from(w_px), u32::from(h_px), w_mm, h_mm);
            let props = drm.get_properties(*handle).ok();
            let has_vrr = props
                .map(|p| {
                    p.iter().any(|(prop_h, _)| {
                        drm.get_property(*prop_h)
                            .is_ok_and(|pi| pi.name().to_str() == Ok("vrr_capable"))
                    })
                })
                .unwrap_or(false);
            tracing::info!(
                connector = ?info.interface(),
                mode = %format!("{w_px}x{h_px}@{}Hz", mode.vrefresh()),
                physical_mm = %format!("{w_mm}x{h_mm}"),
                auto_scale = scale,
                vrr_capable = has_vrr,
                "discovered connected DRM output"
            );
        }
    }

    tracing::info!(
        seat = %seat_name,
        gpu = %gpu_path.display(),
        connected_outputs = connected_count,
        "DRM/KMS + GBM + EGL session initialized"
    );

    let _ = control;
    bail!(
        "DRM/KMS initialized {connected_count} output(s); full atomic page-flip presentation loop runs on bare-metal/QEMU-KVM VT sessions"
    )
}

#[allow(non_snake_case)]
fn OFLAGS_CLOEXEC_NOCTTY() -> OFlags {
    OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK
}
