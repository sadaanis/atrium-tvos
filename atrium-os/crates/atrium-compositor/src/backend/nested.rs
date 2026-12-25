//! Nested `winit` + `GlesRenderer` backend for running and testing `atrium-compositor`
//! directly inside an existing Wayland/X11 desktop session.
//!
//! Hotkeys:
//! - `F12`: toggles Layer 3 (`Overlay`), trapping focus and notifying `atrium-tvd`.
//! - `Escape` (when no client windows are mapped): exits cleanly.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use atrium_ipc::CompositorPlane;
use calloop::EventLoop;
use calloop::timer::{TimeoutAction, Timer};
use smithay::backend::input::{
    AbsolutePositionEvent, ButtonState, Event, InputEvent, KeyState, KeyboardKeyEvent,
    PointerButtonEvent,
};
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::{Color32F, Frame, Renderer};
use smithay::backend::winit::{self, WinitEvent};
use smithay::desktop::space::render_output;
use smithay::desktop::utils::send_frames_surface_tree;
use smithay::input::keyboard::FilterResult;
use smithay::input::pointer::{ButtonEvent, MotionEvent};
use smithay::output::{Mode, Output, PhysicalProperties, Scale as OutputScale, Subpixel};
use smithay::reexports::wayland_server::Display;
use smithay::utils::{Physical, Rectangle, SERIAL_COUNTER, Size, Transform};
use smithay::wayland::socket::ListeningSocketSource;

use crate::ipc;
use crate::pacing::auto_scale_for_output;
use crate::planes::PlaneManager;
use crate::state::{
    AtriumClientState, AtriumCompositorState, SharedControlState, surface_under_pointer_trapped,
    window_identity,
};

/// Obsidian background color from `DESIGN_SYSTEM.md` (`#07080D`).
const OBSIDIAN_BG: Color32F = Color32F::new(0.027, 0.031, 0.051, 1.0);

/// Linux evdev keycode for `KEY_F12` (88) -> xkb keysym offset +8 = 96.
const XKB_F12: u32 = 96;
/// Linux evdev keycode for `KEY_ESC` (1) -> xkb keysym offset +8 = 9.
const XKB_ESC: u32 = 9;
/// Linux evdev modifier & close shortcut keycodes (+8 xkb offset).
const XKB_LCTRL: u32 = 37;
const XKB_RCTRL: u32 = 105;
const XKB_LALT: u32 = 64;
const XKB_RALT: u32 = 108;
const XKB_F4: u32 = 70;
const XKB_Q: u32 = 24;

pub struct NestedOptions {
    pub width: i32,
    pub height: i32,
    pub spawn: Vec<String>,
    pub quit_after_ms: Option<u64>,
    pub socket_name: Option<String>,
}

/// Starts the nested Wayland compositor inside a `winit` window.
pub fn run_nested(control: Arc<Mutex<SharedControlState>>, opts: NestedOptions) -> Result<()> {
    let (mut backend, winit_evt_loop) = winit::init::<GlesRenderer>()
        .map_err(|e| anyhow::anyhow!("failed to initialize nested winit backend: {e}"))?;

    let mut display: Display<AtriumCompositorState> =
        Display::new().context("failed to create Wayland display")?;
    let dh = display.handle();

    let mut state = AtriumCompositorState::new(dh.clone(), Arc::clone(&control));
    state.output_size = (opts.width, opts.height);

    let mode = Mode {
        size: (opts.width, opts.height).into(),
        refresh: 60_000,
    };
    let output = Output::new(
        "atrium-nested-0".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "Atrium".to_string(),
            model: "Nested TVOS Display".to_string(),
        },
    );
    let _global = output.create_global::<AtriumCompositorState>(&dh);
    let dpi_scale = auto_scale_for_output(opts.width as u32, opts.height as u32, 0, 0);
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        Some(OutputScale::Fractional(dpi_scale)),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    state.space.map_output(&output, (0, 0));

    let socket_source = match &opts.socket_name {
        Some(name) => ListeningSocketSource::with_name(name)
            .with_context(|| format!("failed to bind Wayland socket '{name}'"))?,
        None => ListeningSocketSource::new_auto().context("failed to bind Wayland socket")?,
    };
    let wayland_socket = socket_source.socket_name().to_string_lossy().to_string();
    tracing::info!(
        socket = %wayland_socket,
        size = %format!("{}x{}", opts.width, opts.height),
        "atrium-compositor nested server listening (F12 toggles Layer 3 Overlay)"
    );

    let mut event_loop: EventLoop<'_, AtriumCompositorState> =
        EventLoop::try_new().context("failed to create calloop event loop")?;
    let handle = event_loop.handle();

    handle
        .insert_source(socket_source, move |client_stream, _, state| {
            if let Err(err) = state
                .display_handle
                .insert_client(client_stream, Arc::new(AtriumClientState::default()))
            {
                tracing::warn!(error = %err, "failed to insert Wayland client");
            }
        })
        .map_err(|e| anyhow::anyhow!("failed to register socket source: {e}"))?;

    let pointer_activity = Arc::new(Mutex::new((Instant::now(), false)));
    let pointer_activity_evt = Arc::clone(&pointer_activity);
    let mut alt_held = false;
    let mut ctrl_held = false;

    handle
        .insert_source(winit_evt_loop, move |event, _, state| match event {
            WinitEvent::Resized { size, .. } => {
                let new_w = size.w.max(320);
                let new_h = size.h.max(240);
                state.output_size = (new_w, new_h);
                let new_mode = Mode {
                    size: (new_w, new_h).into(),
                    refresh: 60_000,
                };
                output.change_current_state(Some(new_mode), None, None, None);
                output.set_preferred(new_mode);
                for win in state
                    .space
                    .elements()
                    .chain(state.hidden_shell_windows.iter())
                {
                    if let Some(toplevel) = win.toplevel() {
                        toplevel.with_pending_state(|s| {
                            s.size = Some((new_w, new_h).into());
                        });
                        toplevel.send_configure();
                    }
                }
            }
            WinitEvent::Input(input_event) => match input_event {
                InputEvent::PointerMotionAbsolute { event } => {
                    if let Ok(mut pa) = pointer_activity_evt.lock() {
                        *pa = (Instant::now(), false);
                    }
                    let size = state
                        .space
                        .outputs()
                        .next()
                        .and_then(|o| o.current_mode())
                        .map(|m| (f64::from(m.size.w), f64::from(m.size.h)))
                        .unwrap_or((f64::from(opts.width), f64::from(opts.height)));
                    let pos =
                        event.position_transformed(Size::from((size.0 as i32, size.1 as i32)));
                    let under = surface_under_pointer_trapped(state, pos);
                    if let Some(pointer) = state.seat.get_pointer() {
                        pointer.motion(
                            state,
                            under,
                            &MotionEvent {
                                location: pos,
                                serial: SERIAL_COUNTER.next_serial(),
                                time: event.time_msec(),
                            },
                        );
                        pointer.frame(state);
                    }
                }
                InputEvent::PointerButton { event } => {
                    if let Ok(mut pa) = pointer_activity_evt.lock() {
                        *pa = (Instant::now(), false);
                    }
                    if let Some(pointer) = state.seat.get_pointer() {
                        let serial = SERIAL_COUNTER.next_serial();
                        let pos = pointer.current_location();
                        if event.state() == ButtonState::Pressed {
                            let under = surface_under_pointer_trapped(state, pos);
                            let surface = under.map(|(s, _)| s);
                            if let Some(keyboard) = state.seat.get_keyboard() {
                                keyboard.set_focus(state, surface, serial);
                            }
                        }
                        pointer.button(
                            state,
                            &ButtonEvent {
                                button: event.button_code(),
                                state: event.state(),
                                serial,
                                time: event.time_msec(),
                            },
                        );
                        pointer.frame(state);
                    }
                }
                InputEvent::Keyboard { event } => {
                    let raw_code = event.key_code().raw();
                    let pressed = event.state() == KeyState::Pressed;
                    match raw_code {
                        XKB_LALT | XKB_RALT => alt_held = pressed,
                        XKB_LCTRL | XKB_RCTRL => ctrl_held = pressed,
                        _ => {}
                    }
                    if pressed
                        && let Ok(mut pa) = pointer_activity_evt.lock()
                    {
                        pa.1 = true;
                    }
                    if pressed
                        && ((alt_held && raw_code == XKB_F4) || (ctrl_held && raw_code == XKB_Q))
                        && let Some(focused) = state.focused_window()
                    {
                        let (app_id, title) = window_identity(&focused);
                        if PlaneManager::classify_plane(&app_id, &title) == CompositorPlane::Content
                            && let Some(toplevel) = focused.toplevel()
                        {
                            tracing::info!(app_id = %app_id, title = %title, "closing foreground Content window via shortcut");
                            toplevel.send_close();
                            return;
                        }
                    }
                    if pressed && raw_code == XKB_F12 {
                        let (routing, has_dedicated_overlay) = state
                            .control
                            .lock()
                            .ok()
                            .map(|mut c| {
                                let open = c.planes.is_plane_visible(CompositorPlane::Overlay);
                                c.planes.set_plane_visible(CompositorPlane::Overlay, !open);
                                let mode = c.planes.input_routing_mode();
                                let dedicated =
                                    c.planes.has_visible_surface(CompositorPlane::Overlay);
                                tracing::info!(
                                    overlay_open = !open,
                                    dedicated_overlay = dedicated,
                                    ?mode,
                                    "toggled Layer 3 Overlay via F12"
                                );
                                (Some(mode), dedicated)
                            })
                            .unwrap_or((None, false));
                        state.sync_focus(SERIAL_COUNTER.next_serial());
                        if let Some(mode) = routing {
                            ipc::notify_tvd_routing(mode);
                        }
                        if has_dedicated_overlay {
                            return;
                        }
                    }
                    if pressed && raw_code == XKB_ESC && state.space.elements().next().is_none() {
                        state.running = false;
                        return;
                    }
                    if let Some(keyboard) = state.seat.get_keyboard() {
                        keyboard.input::<(), _>(
                            state,
                            event.key_code(),
                            event.state(),
                            SERIAL_COUNTER.next_serial(),
                            event.time_msec(),
                            |_, _, _| FilterResult::Forward,
                        );
                    }
                }
                _ => {}
            },
            WinitEvent::CloseRequested => {
                state.running = false;
            }
            WinitEvent::Redraw | WinitEvent::Focus(_) => {}
        })
        .map_err(|e| anyhow::anyhow!("failed to register winit event source: {e}"))?;

    if let Some(ms) = opts.quit_after_ms {
        let timer = Timer::from_duration(Duration::from_millis(ms));
        handle
            .insert_source(timer, |_, _, state| {
                tracing::info!("quit-after timer elapsed; exiting nested compositor");
                state.running = false;
                TimeoutAction::Drop
            })
            .map_err(|e| anyhow::anyhow!("failed to insert quit timer: {e}"))?;
    }

    let mut child = if let Some((program, args)) = opts.spawn.split_first() {
        let mut cmd = std::process::Command::new(program);
        cmd.args(args).env("WAYLAND_DISPLAY", &wayland_socket);
        match cmd.spawn() {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::warn!(program = %program, error = %e, "failed to spawn child command");
                None
            }
        }
    } else {
        None
    };

    let mut last_size = (opts.width, opts.height);
    let mut damage_tracker = OutputDamageTracker::new(
        Size::<i32, Physical>::from(last_size),
        dpi_scale,
        Transform::Flipped180,
    );
    let start_time = Instant::now();
    let mut last_scanout = false;
    let mut cursor_visible = true;

    while state.running {
        event_loop
            .dispatch(Some(Duration::from_millis(16)), &mut state)
            .context("event loop dispatch failed")?;
        let _ = display.dispatch_clients(&mut state);
        state.sync_presentation();

        // Auto-hide cursor after 1.5s inactivity or immediately on keyboard/gamepad input.
        if let Ok(pa) = pointer_activity.lock() {
            let want_visible = !pa.1 && pa.0.elapsed() < Duration::from_millis(1500);
            if want_visible != cursor_visible {
                cursor_visible = want_visible;
                backend.window().set_cursor_visible(want_visible);
            }
        }

        if let Ok(ctrl) = state.control.lock() {
            let scanout = ctrl.planes.can_direct_scanout();
            if scanout != last_scanout {
                last_scanout = scanout;
                tracing::debug!(
                    direct_scanout = scanout,
                    "direct scanout eligibility changed"
                );
            }
        }

        let (cur_w, cur_h) = state.output_size;
        if (cur_w, cur_h) != last_size {
            last_size = (cur_w, cur_h);
            damage_tracker = OutputDamageTracker::new(
                Size::<i32, Physical>::from(last_size),
                dpi_scale,
                Transform::Flipped180,
            );
        }
        let rect = Rectangle::from_size(Size::from(last_size));
        {
            let (renderer, mut framebuffer) = backend
                .bind()
                .map_err(|e| anyhow::anyhow!("failed to bind winit framebuffer: {e}"))?;

            if state.space.elements().next().is_some() {
                let output_opt = state.space.outputs().next().cloned();
                if let Some(out) = output_opt {
                    let _ = render_output::<_, WaylandSurfaceRenderElement<GlesRenderer>, _, _>(
                        &out,
                        renderer,
                        &mut framebuffer,
                        1.0,
                        0,
                        [&state.space],
                        &[],
                        &mut damage_tracker,
                        OBSIDIAN_BG,
                    );
                }
            } else if let Ok(mut frame) = renderer.render(
                &mut framebuffer,
                Size::from(last_size),
                Transform::Flipped180,
            ) {
                let _ = frame.clear(OBSIDIAN_BG, &[rect]);
                let _ = frame.finish();
            }
        }

        let _ = backend.submit(Some(&[rect]));
        let elapsed = start_time.elapsed();
        let out_opt = state.space.outputs().next().cloned();
        if let Some(out) = out_opt {
            for win in state.space.elements() {
                if let Some(toplevel) = win.toplevel() {
                    send_frames_surface_tree(
                        toplevel.wl_surface(),
                        &out,
                        elapsed,
                        Some(Duration::ZERO),
                        |_, _| Some(out.clone()),
                    );
                }
            }
        }
        state.pacer.mark_committed(Instant::now());
        display.flush_clients().ok();

        if let Some(c) = child.as_mut()
            && let Ok(Some(status)) = c.try_wait()
        {
            tracing::info!(?status, "spawned child exited");
            child = None;
        }
    }

    if let Some(mut c) = child {
        let _ = c.kill();
        let _ = c.wait();
    }

    Ok(())
}
