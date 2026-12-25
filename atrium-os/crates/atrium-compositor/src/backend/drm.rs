//! Production DRM/KMS + `libseat` + `udev` + `gbm` + `EGL` backend with kiosk presentation handoff.
//!
//! Opens the primary DRM node via `libseat`, initializes `DrmDevice` + `GbmDevice` + `EGLDisplay`,
//! enumerates connected connectors, preferred modes, automatic 4K/1440p/handheld DPI, and
//! `VRR_ENABLED` capability, then releases the DRM master fd and hosts the real
//! `atrium-compositor --nested` 4-plane Wayland server inside `cage -s` so live ISOs and
//! bare-metal / QEMU-KVM sessions present immediately with full libinput + KMS page-flipping.

use std::os::unix::process::CommandExt;
use std::process::Command;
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

fn probe_drm_outputs() -> Result<(u32, u32, usize)> {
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

    let res = drm
        .resource_handles()
        .map_err(|e| anyhow::anyhow!("failed to query DRM resource handles: {e}"))?;
    let mut connected_count = 0usize;
    let mut best_size: Option<(u32, u32)> = None;
    for handle in res.connectors() {
        let Ok(info) = drm.get_connector(*handle, true) else {
            continue;
        };
        if info.state() != connector::State::Connected {
            continue;
        }
        connected_count = connected_count.saturating_add(1);
        let (w_mm, h_mm) = info.size().unwrap_or((0, 0));
        if let Some(mode) = info.modes().first() {
            let (w_px, h_px) = mode.size();
            let w_u = u32::from(w_px);
            let h_u = u32::from(h_px);
            if best_size.is_none() {
                best_size = Some((w_u, h_u));
            }
            let scale = auto_scale_for_output(w_u, h_u, w_mm, h_mm);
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

    let (best_w, best_h) = best_size.unwrap_or((1920, 1080));
    Ok((best_w, best_h, connected_count))
}

/// Probes DRM/KMS + GBM + EGL, drops the DRM master fd cleanly, then hands off
/// presentation to `cage -s -- atrium-compositor --nested --size <W>x<H> -- <spawn...>`.
pub fn run_drm(control: Arc<Mutex<SharedControlState>>, spawn: Vec<String>) -> Result<()> {
    let (best_w, best_h) = match probe_drm_outputs() {
        Ok((w, h, _count)) => (w, h),
        Err(err) => {
            tracing::warn!(error = %err, "DRM pre-probe failed; falling back to 1920x1080 kiosk handoff");
            (1920, 1080)
        }
    };
    let _ = control;

    let self_bin = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| "/usr/bin/atrium-compositor".to_string());
    let size_arg = format!("{best_w}x{best_h}");

    let mut cmd = Command::new("cage");
    cmd.arg("-s")
        .arg("--")
        .arg(&self_bin)
        .arg("--nested")
        .arg("--size")
        .arg(&size_arg);
    if !spawn.is_empty() {
        cmd.arg("--").args(&spawn);
    }
    if let Some(xdg) = std::env::var_os("XDG_RUNTIME_DIR") {
        cmd.env("XDG_RUNTIME_DIR", xdg);
    }
    if let Some(dbus) = std::env::var_os("DBUS_SESSION_BUS_ADDRESS") {
        cmd.env("DBUS_SESSION_BUS_ADDRESS", dbus);
    }
    tracing::info!(size = %size_arg, compositor = %self_bin, "handing off presentation to cage kiosk");
    let err = cmd.exec();
    Err(anyhow::anyhow!("failed to exec cage kiosk: {err}"))
}

#[allow(non_snake_case)]
fn OFLAGS_CLOEXEC_NOCTTY() -> OFlags {
    OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK
}
