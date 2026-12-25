//! Core Smithay compositor state shared between the nested (`winit`) and DRM/KMS backends.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use atrium_ipc::{CompositorPlane, Sharpness, SpatialScaler};
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::delegate_compositor;
use smithay::delegate_data_device;
use smithay::delegate_output;
use smithay::delegate_seat;
use smithay::delegate_shm;
use smithay::delegate_xdg_shell;
use smithay::desktop::{Space, Window, WindowSurfaceType};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::reexports::wayland_server::protocol::wl_buffer;
use smithay::reexports::wayland_server::protocol::wl_seat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{
    DisplayHandle, Resource, backend::ClientData, backend::ClientId, backend::DisconnectReason,
};
use smithay::utils::{Logical, Point, Serial};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface,
    with_states,
};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::selection::data_device::{
    ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
    set_data_device_focus,
};
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    XdgToplevelSurfaceData,
};
use smithay::wayland::shm::{ShmHandler, ShmState};

use crate::pacing::{FramePacer, PresentationConfig};
use crate::planes::PlaneManager;

/// Control state synchronized between the Smithay event loop and `org.atrium.Compositor` D-Bus.
#[derive(Debug, Clone)]
pub struct SharedControlState {
    pub planes: PlaneManager,
    pub presentation: PresentationConfig,
    pub scaler: SpatialScaler,
    pub sharpness: Sharpness,
    pub quit_requested: bool,
}

impl Default for SharedControlState {
    fn default() -> Self {
        Self {
            planes: PlaneManager::new(),
            presentation: PresentationConfig::default(),
            scaler: SpatialScaler::Off,
            sharpness: Sharpness::default(),
            quit_requested: false,
        }
    }
}

/// Per-client Wayland state required by Smithay's `CompositorState`.
#[derive(Default)]
pub struct AtriumClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for AtriumClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// Main compositor state owned by the `calloop` event loop.
pub struct AtriumCompositorState {
    pub display_handle: DisplayHandle,
    pub space: Space<Window>,
    pub surface_ids: HashMap<WlSurface, u64>,
    pub hidden_shell_windows: Vec<Window>,
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub shm_state: ShmState,
    pub _output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub data_device_state: DataDeviceState,
    pub seat: Seat<Self>,
    pub control: Arc<Mutex<SharedControlState>>,
    pub pacer: FramePacer,
    pub output_size: (i32, i32),
    pub running: bool,
}

impl AtriumCompositorState {
    pub fn new(display_handle: DisplayHandle, control: Arc<Mutex<SharedControlState>>) -> Self {
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new::<Self>(&display_handle);
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&display_handle);
        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&display_handle, "atrium-seat0");
        let _ = seat.add_keyboard(Default::default(), 200, 25);
        let _ = seat.add_pointer();
        let data_device_state = DataDeviceState::new::<Self>(&display_handle);

        Self {
            display_handle,
            space: Space::default(),
            surface_ids: HashMap::new(),
            hidden_shell_windows: Vec::new(),
            compositor_state,
            xdg_shell_state,
            shm_state,
            _output_manager_state: output_manager_state,
            seat_state,
            data_device_state,
            seat,
            control,
            pacer: FramePacer::new(PresentationConfig::default()),
            output_size: (1920, 1080),
            running: true,
        }
    }

    /// Returns the window currently owning input focus strictly respecting the 4-plane trap rules.
    /// Falls back to the topmost mapped window when no dedicated surface is mapped on the target plane
    /// (for example, single-window `AtriumShell` hosting an in-process Layer 3 overlay).
    pub fn focused_window(&self) -> Option<Window> {
        let (target_plane, has_plane_surface) = self
            .control
            .lock()
            .ok()
            .map(|c| {
                let target = c.planes.focused_plane();
                let has_dedicated = c.planes.has_visible_surface(target);
                (target, has_dedicated)
            })
            .unwrap_or((CompositorPlane::Shell, false));

        if let Some(exact) = self
            .space
            .elements()
            .rev()
            .find(|win| {
                let (app_id, title) = window_identity(win);
                PlaneManager::classify_plane(&app_id, &title) == target_plane
            })
            .cloned()
        {
            return Some(exact);
        }

        if !has_plane_surface
            || matches!(
                target_plane,
                CompositorPlane::Shell | CompositorPlane::Content
            )
        {
            return self.space.elements().next_back().cloned();
        }
        None
    }

    /// Syncs Wayland keyboard & data-device focus to the highest active plane.
    pub fn sync_focus(&mut self, serial: Serial) {
        let next = self.focused_window();
        let surface = next
            .as_ref()
            .and_then(|w| w.toplevel())
            .map(|t| t.wl_surface().clone());
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, surface.clone(), serial);
        }
        if let Some(wl_surface) = surface {
            if let Ok(client) = self.display_handle.get_client(wl_surface.id()) {
                set_data_device_focus(&self.display_handle, &self.seat, Some(client));
            }
        } else {
            set_data_device_focus(&self.display_handle, &self.seat, None);
        }
    }

    /// Hides active `Shell` windows while a foreground `Content` client (game, Steam BPM,
    /// Jellyfin/Delfin) is mapped, keeping the Shell Wayland client alive for `xdg_wm_base::ping`.
    pub fn hide_shell_for_content(&mut self) {
        let shell_windows: Vec<Window> = self
            .space
            .elements()
            .filter(|win| {
                let (app_id, title) = window_identity(win);
                PlaneManager::classify_plane(&app_id, &title) == CompositorPlane::Shell
            })
            .cloned()
            .collect();
        if !shell_windows.is_empty() {
            for win in shell_windows {
                self.space.unmap_elem(&win);
                if !self
                    .hidden_shell_windows
                    .iter()
                    .any(|h| h.toplevel() == win.toplevel())
                {
                    self.hidden_shell_windows.push(win);
                }
            }
            if let Ok(mut ctrl) = self.control.lock() {
                ctrl.planes.set_plane_visible(CompositorPlane::Shell, false);
            }
        }
    }

    /// Restores any stashed `Shell` windows when no foreground `Content` window remains mapped.
    pub fn restore_shell_if_no_content(&mut self) {
        let has_content = self.space.elements().any(|win| {
            let (app_id, title) = window_identity(win);
            PlaneManager::classify_plane(&app_id, &title) == CompositorPlane::Content
        });
        if has_content {
            return;
        }
        let target_size = self.output_size;
        let restored = std::mem::take(&mut self.hidden_shell_windows);
        if !restored.is_empty() {
            for win in restored {
                if let Some(toplevel) = win.toplevel() {
                    toplevel.with_pending_state(|s| {
                        s.size = Some(target_size.into());
                        s.states.set(
                            smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Activated,
                        );
                    });
                    toplevel.send_configure();
                }
                self.space.map_element(win.clone(), (0, 0), true);
                self.space.raise_element(&win, true);
            }
            if let Ok(mut ctrl) = self.control.lock() {
                ctrl.planes.set_plane_visible(CompositorPlane::Shell, true);
            }
        }
    }

    /// Applies updated refresh / VRR / HDR / tearing settings from `SharedControlState`.
    pub fn sync_presentation(&mut self) {
        if let Ok(mut ctrl) = self.control.lock() {
            let config = ctrl.presentation;
            let scaler_active = ctrl.scaler != SpatialScaler::Off;
            ctrl.planes.set_spatial_shader_active(scaler_active);
            self.pacer.set_config(config);
            if ctrl.quit_requested {
                self.running = false;
            }
        }
    }
}

/// Extracts `(app_id, title)` from an XDG toplevel window for plane classification.
pub fn window_identity(window: &Window) -> (String, String) {
    let Some(toplevel) = window.toplevel() else {
        return (String::new(), String::new());
    };
    with_states(toplevel.wl_surface(), |states| {
        let data = states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|mutex| mutex.lock().ok());
        match data {
            Some(attrs) => (
                attrs.app_id.clone().unwrap_or_default(),
                attrs.title.clone().unwrap_or_default(),
            ),
            None => (String::new(), String::new()),
        }
    })
}

/// Returns surface under pointer on the currently focused plane (preventing click leaks).
pub fn surface_under_pointer_trapped(
    state: &AtriumCompositorState,
    location: Point<f64, Logical>,
) -> Option<(WlSurface, Point<f64, Logical>)> {
    let (target_plane, has_dedicated) = state
        .control
        .lock()
        .ok()
        .map(|c| {
            let target = c.planes.focused_plane();
            (target, c.planes.has_visible_surface(target))
        })
        .unwrap_or((CompositorPlane::Shell, false));

    let hit_exact = state.space.elements().rev().find_map(|win| {
        let (app_id, title) = window_identity(win);
        if PlaneManager::classify_plane(&app_id, &title) != target_plane {
            return None;
        }
        let loc = state.space.element_location(win)?;
        let surface_point = location - loc.to_f64();
        win.surface_under(surface_point, WindowSurfaceType::ALL)
            .map(|(s, offset)| (s, (loc + offset).to_f64()))
    });
    if hit_exact.is_some() {
        return hit_exact;
    }

    if !has_dedicated
        || matches!(
            target_plane,
            CompositorPlane::Shell | CompositorPlane::Content
        )
    {
        return state.space.elements().rev().find_map(|win| {
            let loc = state.space.element_location(win)?;
            let surface_point = location - loc.to_f64();
            win.surface_under(surface_point, WindowSurfaceType::ALL)
                .map(|(s, offset)| (s, (loc + offset).to_f64()))
        });
    }
    None
}

impl BufferHandler for AtriumCompositorState {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl CompositorHandler for AtriumCompositorState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(
        &self,
        client: &'a smithay::reexports::wayland_server::Client,
    ) -> &'a CompositorClientState {
        match client.get_data::<AtriumClientState>() {
            Some(data) => &data.compositor_state,
            None => {
                tracing::error!("missing AtriumClientState on Wayland client");
                // Fallback is unreachable when clients are inserted with AtriumClientState.
                static FALLBACK: std::sync::OnceLock<CompositorClientState> =
                    std::sync::OnceLock::new();
                FALLBACK.get_or_init(CompositorClientState::default)
            }
        }
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            let found = self
                .space
                .elements()
                .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &root))
                .cloned();
            if let Some(window) = found {
                window.on_commit();
                let (app_id, title) = window_identity(&window);
                if let Some(&id) = self.surface_ids.get(&root) {
                    let plane_change = self
                        .control
                        .lock()
                        .ok()
                        .and_then(|mut ctrl| ctrl.planes.update_identity(id, &app_id, &title));
                    if let Some((old_plane, new_plane)) = plane_change
                        && old_plane != new_plane
                    {
                        tracing::info!(
                            app_id = %app_id,
                            title = %title,
                            ?old_plane,
                            ?new_plane,
                            "reclassified surface on commit"
                        );
                        if new_plane == CompositorPlane::Content {
                            self.hide_shell_for_content();
                        } else if old_plane == CompositorPlane::Content {
                            self.restore_shell_if_no_content();
                        }
                    }
                }
                let current_focus = self.seat.get_keyboard().and_then(|kb| kb.current_focus());
                let desired = self
                    .focused_window()
                    .and_then(|w| w.toplevel().map(|t| t.wl_surface().clone()));
                if current_focus != desired {
                    self.sync_focus(smithay::utils::SERIAL_COUNTER.next_serial());
                }
            }
        }
    }
}

impl XdgShellHandler for AtriumCompositorState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let target_size = self.output_size;
        let wl_surface = surface.wl_surface().clone();
        surface.with_pending_state(|state| {
            state.size = Some(target_size.into());
            state.states.set(
                smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Activated,
            );
            state.states.set(
                smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Fullscreen,
            );
        });
        surface.send_configure();
        let window = Window::new_wayland_window(surface);
        let (app_id, title) = window_identity(&window);
        let mut plane = CompositorPlane::Content;
        if let Ok(mut ctrl) = self.control.lock() {
            let (id, assigned) = ctrl.planes.register(&app_id, &title, true, true);
            self.surface_ids.insert(wl_surface, id);
            plane = assigned;
            tracing::info!(app_id = %app_id, title = %title, ?plane, size = ?target_size, "mapped toplevel");
        }
        if plane == CompositorPlane::Content {
            self.hide_shell_for_content();
        }
        self.space.map_element(window.clone(), (0, 0), true);
        self.space.raise_element(&window, true);
        self.sync_focus(smithay::utils::SERIAL_COUNTER.next_serial());
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {}

    fn move_request(&mut self, _surface: ToplevelSurface, _seat: wl_seat::WlSeat, _serial: Serial) {
    }

    fn resize_request(
        &mut self,
        _surface: ToplevelSurface,
        _seat: wl_seat::WlSeat,
        _serial: Serial,
        _edges: smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::ResizeEdge,
    ) {
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {}

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        let wl_surface = surface.wl_surface().clone();
        if let Some(id) = self.surface_ids.remove(&wl_surface)
            && let Ok(mut ctrl) = self.control.lock()
        {
            ctrl.planes.unregister(id);
        }
        let found = self
            .space
            .elements()
            .find(|w| w.toplevel() == Some(&surface))
            .cloned();
        if let Some(window) = found {
            self.space.unmap_elem(&window);
        }
        self.hidden_shell_windows
            .retain(|w| w.toplevel() != Some(&surface));
        self.restore_shell_if_no_content();
        self.sync_focus(smithay::utils::SERIAL_COUNTER.next_serial());
    }
}

impl ShmHandler for AtriumCompositorState {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for AtriumCompositorState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let client = focused.and_then(|s| self.display_handle.get_client(s.id()).ok());
        set_data_device_focus(&self.display_handle, seat, client);
    }
}

impl OutputHandler for AtriumCompositorState {}

impl SelectionHandler for AtriumCompositorState {
    type SelectionUserData = ();
}

impl ClientDndGrabHandler for AtriumCompositorState {}
impl ServerDndGrabHandler for AtriumCompositorState {}

impl DataDeviceHandler for AtriumCompositorState {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

delegate_compositor!(AtriumCompositorState);
delegate_xdg_shell!(AtriumCompositorState);
delegate_shm!(AtriumCompositorState);
delegate_output!(AtriumCompositorState);
delegate_seat!(AtriumCompositorState);
delegate_data_device!(AtriumCompositorState);
