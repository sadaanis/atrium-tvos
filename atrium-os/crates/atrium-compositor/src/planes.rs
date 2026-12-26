//! Explicit 4-plane scene graph and input-trap routing for `atrium-compositor`.
//!
//! Planes (bottom to top):
//! - Layer 0 (`Content`): Fullscreen game (native Wayland, XWayland, micro-gamescope), Moonfin, Steam BPM.
//! - Layer 1 (`Shell`): `AtriumShell` (`gpui-ce`) or `atrium-installer`.
//! - Layer 2 (`Modal`): `atrium-epic-checkout` (WebKitGTK), QR dialogs, system prompts.
//! - Layer 3 (`Overlay`): Detached Liquid Glass right sidebar & optional TV bottom quick-action pill.

use atrium_ipc::{CompositorPlane, InputRoutingMode};

/// Classified surface metadata tracked per Wayland/XWayland toplevel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedSurface {
    pub id: u64,
    pub app_id: String,
    pub title: String,
    pub plane: CompositorPlane,
    pub opaque: bool,
    pub fullscreen: bool,
    pub visible: bool,
}

/// Manages plane visibility, Z-order sorting, direct-scanout eligibility, and input trapping.
#[derive(Debug, Clone)]
pub struct PlaneManager {
    surfaces: Vec<TrackedSurface>,
    shell_visible: bool,
    modal_visible: bool,
    overlay_visible: bool,
    tv_pill_visible: bool,
    spatial_shader_active: bool,
    next_id: u64,
}

impl Default for PlaneManager {
    fn default() -> Self {
        Self {
            surfaces: Vec::new(),
            shell_visible: true,
            modal_visible: false,
            overlay_visible: false,
            tv_pill_visible: false,
            spatial_shader_active: false,
            next_id: 1,
        }
    }
}

impl PlaneManager {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if at least one visible surface is registered on `plane`.
    #[must_use]
    pub fn has_visible_surface(&self, plane: CompositorPlane) -> bool {
        self.has_visible_surface_on(plane)
    }

    /// Deterministically assigns a Wayland `app_id` or window title to one of the 4 planes.
    #[must_use]
    pub fn classify_plane(app_id: &str, title: &str) -> CompositorPlane {
        let app = app_id.trim().to_ascii_lowercase();
        let ttl = title.trim().to_ascii_lowercase();

        if app == "atrium-shell-overlay"
            || app.ends_with(".overlay")
            || app == "atrium-quick-pill"
            || ttl == "atrium overlay"
        {
            return CompositorPlane::Overlay;
        }

        if app == "atrium-epic-checkout"
            || app == "atrium-modal"
            || app.starts_with("atrium-dialog")
            || ttl.contains("epic games checkout")
        {
            return CompositorPlane::Modal;
        }

        if app == "atrium-shell"
            || app == "atrium-installer"
            || app == "atrium-greeter"
            || app.contains("atrium")
            || ttl.contains("atrium")
        {
            return CompositorPlane::Shell;
        }

        CompositorPlane::Content
    }

    /// Registers a surface and returns its assigned internal identifier and plane.
    pub fn register(
        &mut self,
        app_id: impl Into<String>,
        title: impl Into<String>,
        opaque: bool,
        fullscreen: bool,
    ) -> (u64, CompositorPlane) {
        let app_id = app_id.into();
        let title = title.into();
        let plane = Self::classify_plane(&app_id, &title);
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        self.surfaces.push(TrackedSurface {
            id,
            app_id,
            title,
            plane,
            opaque,
            fullscreen,
            visible: true,
        });
        match plane {
            CompositorPlane::Shell => self.shell_visible = true,
            CompositorPlane::Modal => self.modal_visible = true,
            CompositorPlane::Overlay => self.overlay_visible = true,
            CompositorPlane::Content => {}
        }
        (id, plane)
    }

    /// Updates an existing tracked surface's `app_id` and `title` after late Wayland commits
    /// (for example when a client sets `app_id` after `xdg_surface.get_toplevel`), returning
    /// `Some((old_plane, new_plane))` if the surface existed.
    pub fn update_identity(
        &mut self,
        id: u64,
        app_id: &str,
        title: &str,
    ) -> Option<(CompositorPlane, CompositorPlane)> {
        let surface = self.surfaces.iter_mut().find(|s| s.id == id)?;
        if surface.app_id == app_id && surface.title == title {
            return Some((surface.plane, surface.plane));
        }
        let old_plane = surface.plane;
        let new_plane = Self::classify_plane(app_id, title);
        surface.app_id = app_id.to_string();
        surface.title = title.to_string();
        surface.plane = new_plane;
        match new_plane {
            CompositorPlane::Shell => self.shell_visible = true,
            CompositorPlane::Modal => self.modal_visible = true,
            CompositorPlane::Overlay => self.overlay_visible = true,
            CompositorPlane::Content => {}
        }
        if old_plane == CompositorPlane::Modal
            && !self.has_visible_surface_on(CompositorPlane::Modal)
        {
            self.modal_visible = false;
        }
        if old_plane == CompositorPlane::Overlay
            && !self.has_visible_surface_on(CompositorPlane::Overlay)
        {
            self.overlay_visible = false;
        }
        Some((old_plane, new_plane))
    }

    /// Removes a surface by ID.
    pub fn unregister(&mut self, id: u64) {
        self.surfaces.retain(|s| s.id != id);
        if !self.has_visible_surface_on(CompositorPlane::Modal) {
            self.modal_visible = false;
        }
        if !self.has_visible_surface_on(CompositorPlane::Overlay) {
            self.overlay_visible = false;
        }
    }

    /// Updates visibility for a specific compositor plane.
    pub fn set_plane_visible(&mut self, plane: CompositorPlane, visible: bool) {
        match plane {
            CompositorPlane::Shell => self.shell_visible = visible,
            CompositorPlane::Modal => self.modal_visible = visible,
            CompositorPlane::Overlay => self.overlay_visible = visible,
            CompositorPlane::Content => {
                for s in &mut self.surfaces {
                    if s.plane == CompositorPlane::Content {
                        s.visible = visible;
                    }
                }
            }
        }
    }

    pub fn set_tv_pill_visible(&mut self, visible: bool) {
        self.tv_pill_visible = visible;
    }

    #[must_use]
    pub fn tv_pill_visible(&self) -> bool {
        self.tv_pill_visible
    }

    pub fn set_spatial_shader_active(&mut self, active: bool) {
        self.spatial_shader_active = active;
    }

    #[must_use]
    pub fn is_plane_visible(&self, plane: CompositorPlane) -> bool {
        match plane {
            CompositorPlane::Content => self.has_visible_surface_on(CompositorPlane::Content),
            CompositorPlane::Shell => self.shell_visible,
            CompositorPlane::Modal => self.modal_visible,
            CompositorPlane::Overlay => self.overlay_visible || self.tv_pill_visible,
        }
    }

    /// Returns the single active plane that owns keyboard, pointer, and gamepad focus.
    /// Layer 3 (`Overlay`) always traps inputs from Layer 0–2; Layer 2 (`Modal`) traps from Layer 0–1.
    #[must_use]
    pub fn focused_plane(&self) -> CompositorPlane {
        if self.overlay_visible || self.tv_pill_visible {
            CompositorPlane::Overlay
        } else if self.modal_visible {
            CompositorPlane::Modal
        } else if self.shell_visible {
            CompositorPlane::Shell
        } else {
            CompositorPlane::Content
        }
    }

    /// Maps the currently focused plane to the corresponding `InputPlumber` routing mode.
    #[must_use]
    pub fn input_routing_mode(&self) -> InputRoutingMode {
        match self.focused_plane() {
            CompositorPlane::Overlay => InputRoutingMode::OverlayTrap,
            CompositorPlane::Modal => InputRoutingMode::MouseCaptcha,
            CompositorPlane::Shell => InputRoutingMode::Shell,
            CompositorPlane::Content => InputRoutingMode::Game,
        }
    }

    /// Returns `true` if input events should be routed to the given plane.
    /// Strictly prevents any event leak into Layer 0 (`Content`) when Modal or Overlay is active.
    #[must_use]
    pub fn allows_input_to(&self, target: CompositorPlane) -> bool {
        self.focused_plane() == target
    }

    /// Returns surfaces ordered strictly bottom-to-top (`Content` -> `Shell` -> `Modal` -> `Overlay`).
    #[must_use]
    pub fn render_order(&self) -> Vec<&TrackedSurface> {
        let mut ordered: Vec<&TrackedSurface> = self
            .surfaces
            .iter()
            .filter(|s| s.visible && self.is_plane_visible(s.plane))
            .collect();
        ordered.sort_by_key(|s| (s.plane.index(), s.id));
        ordered
    }

    /// DRM/KMS direct scanout is eligible only when a single opaque fullscreen Layer 0 surface
    /// is visible, Layers 1–3 are hidden, and no spatial shader post-processing is active.
    #[must_use]
    pub fn can_direct_scanout(&self) -> bool {
        if self.shell_visible
            || self.modal_visible
            || self.overlay_visible
            || self.tv_pill_visible
            || self.spatial_shader_active
        {
            return false;
        }
        let content: Vec<&TrackedSurface> = self
            .surfaces
            .iter()
            .filter(|s| s.plane == CompositorPlane::Content && s.visible)
            .collect();
        matches!(content.as_slice(), [surface] if surface.opaque && surface.fullscreen)
    }

    /// Returns `true` when Layer 3 blur needs to sample the scene rendered below it.
    #[must_use]
    pub fn needs_overlay_blur(&self) -> bool {
        self.overlay_visible || self.tv_pill_visible
    }

    fn has_visible_surface_on(&self, plane: CompositorPlane) -> bool {
        self.surfaces.iter().any(|s| s.plane == plane && s.visible)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_four_planes() {
        assert_eq!(
            PlaneManager::classify_plane("vkcube", "vkcube"),
            CompositorPlane::Content
        );
        assert_eq!(
            PlaneManager::classify_plane("atrium-shell", "Atrium Home"),
            CompositorPlane::Shell
        );
        assert_eq!(
            PlaneManager::classify_plane("atrium-epic-checkout", "Epic"),
            CompositorPlane::Modal
        );
        assert_eq!(
            PlaneManager::classify_plane("atrium-shell-overlay", "Overlay"),
            CompositorPlane::Overlay
        );
    }

    #[test]
    fn overlay_and_modal_strictly_trap_input_from_content() {
        let mut planes = PlaneManager::new();
        planes.set_plane_visible(CompositorPlane::Shell, false);
        let (_game_id, game_plane) = planes.register("steam_app_1091500", "Game", true, true);
        assert_eq!(game_plane, CompositorPlane::Content);
        assert_eq!(planes.focused_plane(), CompositorPlane::Content);
        assert_eq!(planes.input_routing_mode(), InputRoutingMode::Game);
        assert!(planes.allows_input_to(CompositorPlane::Content));
        assert!(planes.can_direct_scanout());

        planes.set_plane_visible(CompositorPlane::Overlay, true);
        assert_eq!(planes.focused_plane(), CompositorPlane::Overlay);
        assert_eq!(planes.input_routing_mode(), InputRoutingMode::OverlayTrap);
        assert!(!planes.allows_input_to(CompositorPlane::Content));
        assert!(!planes.can_direct_scanout());
        assert!(planes.needs_overlay_blur());

        planes.set_plane_visible(CompositorPlane::Overlay, false);
        planes.set_plane_visible(CompositorPlane::Modal, true);
        assert_eq!(planes.focused_plane(), CompositorPlane::Modal);
        assert_eq!(planes.input_routing_mode(), InputRoutingMode::MouseCaptcha);
        assert!(!planes.allows_input_to(CompositorPlane::Content));
        assert!(!planes.can_direct_scanout());
    }

    #[test]
    fn render_order_is_strictly_bottom_to_top() {
        let mut planes = PlaneManager::new();
        planes.register("atrium-shell-overlay", "Overlay", false, false);
        planes.register("steam_app_123", "Game", true, true);
        planes.register("atrium-epic-checkout", "Checkout", true, false);
        planes.register("atrium-shell", "Shell", true, true);

        let order: Vec<CompositorPlane> = planes.render_order().iter().map(|s| s.plane).collect();
        assert_eq!(
            order,
            vec![
                CompositorPlane::Content,
                CompositorPlane::Shell,
                CompositorPlane::Modal,
                CompositorPlane::Overlay,
            ]
        );
    }

    #[test]
    fn spatial_shader_disables_direct_scanout() {
        let mut planes = PlaneManager::new();
        planes.set_plane_visible(CompositorPlane::Shell, false);
        planes.register("game", "Game", true, true);
        assert!(planes.can_direct_scanout());
        planes.set_spatial_shader_active(true);
        assert!(!planes.can_direct_scanout());
    }

    #[test]
    fn update_identity_reclassifies_late_app_id_to_shell() {
        let mut planes = PlaneManager::new();
        planes.set_plane_visible(CompositorPlane::Shell, false);
        let (id, initial) = planes.register("", "", true, true);
        assert_eq!(initial, CompositorPlane::Content);
        assert!(!planes.is_plane_visible(CompositorPlane::Shell));

        let change = planes.update_identity(id, "atrium-shell", "Atrium TVOS");
        assert_eq!(
            change,
            Some((CompositorPlane::Content, CompositorPlane::Shell))
        );
        assert!(planes.is_plane_visible(CompositorPlane::Shell));
        assert_eq!(planes.focused_plane(), CompositorPlane::Shell);
    }
}
