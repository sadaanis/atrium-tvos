//! Pre-WebKit NVIDIA Wayland guards and per-user data directory isolation.

use std::path::{Path, PathBuf};

use atrium_ipc::GpuVendor;

/// Returns environment variable overrides applied before initializing WebKitGTK.
///
/// - NVIDIA: always sets `__NV_DISABLE_EXPLICIT_SYNC=1`.
/// - Fallback / retry (`force_disable_dmabuf`): additionally sets `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
#[must_use]
pub fn env_guards_for_gpu(
    vendor: GpuVendor,
    force_disable_dmabuf: bool,
) -> Vec<(&'static str, &'static str)> {
    let mut vars = Vec::new();
    if vendor == GpuVendor::Nvidia {
        vars.push(("__NV_DISABLE_EXPLICIT_SYNC", "1"));
    }
    if force_disable_dmabuf {
        vars.push(("WEBKIT_DISABLE_DMABUF_RENDERER", "1"));
    }
    vars
}

/// Computes the isolated per-user persistent WebKitGTK cookie/cache directory.
#[must_use]
pub fn epic_webview_data_dir(user_home: &Path) -> PathBuf {
    user_home
        .join(".local")
        .join("share")
        .join("atrium")
        .join("epic-webview")
}

/// Probes the primary GPU vendor from a sysfs DRM root (e.g. `/sys/class/drm`).
#[must_use]
pub fn probe_vendor(drm_root: &Path) -> GpuVendor {
    let Ok(entries) = std::fs::read_dir(drm_root) else {
        return GpuVendor::Unknown;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") || name.contains('-') {
            continue;
        }
        let vendor_path = entry.path().join("device").join("vendor");
        let Ok(raw) = std::fs::read_to_string(vendor_path) else {
            continue;
        };
        return match raw.trim().to_ascii_lowercase().as_str() {
            "0x10de" => GpuVendor::Nvidia,
            "0x1002" => GpuVendor::Amd,
            "0x8086" => GpuVendor::Intel,
            _ => GpuVendor::Unknown,
        };
    }
    GpuVendor::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn injects_nvidia_explicit_sync_and_dmabuf_fallback() {
        let nv = env_guards_for_gpu(GpuVendor::Nvidia, false);
        assert_eq!(nv, vec![("__NV_DISABLE_EXPLICIT_SYNC", "1")]);

        let nv_fb = env_guards_for_gpu(GpuVendor::Nvidia, true);
        assert_eq!(
            nv_fb,
            vec![
                ("__NV_DISABLE_EXPLICIT_SYNC", "1"),
                ("WEBKIT_DISABLE_DMABUF_RENDERER", "1"),
            ]
        );

        let intel = env_guards_for_gpu(GpuVendor::Intel, false);
        assert!(intel.is_empty());
    }

    #[test]
    fn isolates_webview_data_dir_per_user() {
        let a = epic_webview_data_dir(Path::new("/home/alice"));
        let b = epic_webview_data_dir(Path::new("/home/bob"));
        assert_ne!(a, b);
        assert!(a.ends_with(".local/share/atrium/epic-webview"));
    }
}
