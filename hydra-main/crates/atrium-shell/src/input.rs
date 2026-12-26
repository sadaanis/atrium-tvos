//! Reactive input-device detection, dynamic prompt glyph mapping, and non-blocking
//! Linux evdev gamepad ingestion for `AtriumShell` and `atrium-installer`.
//!
//! Switches cleanly between `KeyboardMouse`, `PlayStation`, `Xbox`, and `Nintendo`
//! glyphs on every live input event so Xbox `(A)` badges never appear when navigating
//! with a mouse, keyboard, or PlayStation controller.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Currently active input modality driving prompt glyphs and pointer hover hints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ActiveInputDevice {
    #[default]
    KeyboardMouse,
    PlayStation,
    Xbox,
    Nintendo,
}

impl ActiveInputDevice {
    /// Parses a CLI override (`kb`, `ps`, `xbox`, `nintendo`).
    #[must_use]
    pub fn parse_cli(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "kb" | "kbm" | "keyboard" | "mouse" | "keyboard_mouse" => Some(Self::KeyboardMouse),
            "ps" | "playstation" | "dualsense" | "dualshock" => Some(Self::PlayStation),
            "xbox" | "xinput" => Some(Self::Xbox),
            "nintendo" | "switch" | "joycon" => Some(Self::Nintendo),
            _ => None,
        }
    }

    /// Human-readable device family label for Settings and diagnostics.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "Keyboard & Mouse",
            Self::PlayStation => "PlayStation",
            Self::Xbox => "Xbox",
            Self::Nintendo => "Nintendo",
        }
    }

    /// Stable machine identifier for CLI/JSON diagnostics.
    #[must_use]
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::KeyboardMouse => "keyboard_mouse",
            Self::PlayStation => "playstation",
            Self::Xbox => "xbox",
            Self::Nintendo => "nintendo",
        }
    }
}

/// Semantic UI action rendered via [`ActionPrompt`] using the active device's glyphs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UiAction {
    Confirm,
    Back,
    Options,
    Search,
    PrevTab,
    NextTab,
    SwitchTabs,
    Menu,
    QuickOverlay,
    TouchpadOrExtra,
    Backspace,
    Space,
    Continue,
}

/// Declarative action prompt (`glyph` resolved dynamically at render time).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionPrompt {
    pub action: UiAction,
    pub label: &'static str,
}

impl ActionPrompt {
    #[must_use]
    pub const fn new(action: UiAction, label: &'static str) -> Self {
        Self { action, label }
    }
}

/// Resolved visual glyph specification for a [`UiAction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlyphSpec {
    pub glyph: &'static str,
    pub is_keycap: bool,
    pub is_wide: bool,
}

/// Reactive input state stored on the shell/installer view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InputState {
    pub active_device: ActiveInputDevice,
    /// When `false` (Nintendo standard), right `A` confirms and bottom `B` cancels.
    /// When `true` (Western/Xbox layout), bottom `B` confirms and right `A` cancels.
    pub nintendo_swap_confirm: bool,
}

impl InputState {
    #[must_use]
    pub const fn new(active_device: ActiveInputDevice) -> Self {
        Self {
            active_device,
            nintendo_swap_confirm: false,
        }
    }

    /// Updates the active device, returning `true` only when the modality actually changed.
    pub fn set_device(&mut self, device: ActiveInputDevice) -> bool {
        if self.active_device == device {
            false
        } else {
            self.active_device = device;
            true
        }
    }

    #[must_use]
    pub const fn is_pointer_mode(self) -> bool {
        matches!(self.active_device, ActiveInputDevice::KeyboardMouse)
    }

    /// Resolves the exact badge glyph for `action` on the currently active device.
    #[must_use]
    pub const fn glyph_for(self, action: UiAction) -> GlyphSpec {
        match self.active_device {
            ActiveInputDevice::PlayStation => match action {
                UiAction::Confirm => GlyphSpec {
                    glyph: "✕",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Back => GlyphSpec {
                    glyph: "○",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Options | UiAction::Backspace => GlyphSpec {
                    glyph: "□",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Search | UiAction::Space => GlyphSpec {
                    glyph: "△",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::PrevTab => GlyphSpec {
                    glyph: "L1",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::NextTab => GlyphSpec {
                    glyph: "R1",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::SwitchTabs => GlyphSpec {
                    glyph: "L1/R1",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::Menu | UiAction::Continue => GlyphSpec {
                    glyph: "Options",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::QuickOverlay | UiAction::TouchpadOrExtra => GlyphSpec {
                    glyph: "Touchpad",
                    is_keycap: false,
                    is_wide: true,
                },
            },
            ActiveInputDevice::Xbox => match action {
                UiAction::Confirm => GlyphSpec {
                    glyph: "A",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Back => GlyphSpec {
                    glyph: "B",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Options | UiAction::Backspace => GlyphSpec {
                    glyph: "X",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Search | UiAction::Space => GlyphSpec {
                    glyph: "Y",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::PrevTab => GlyphSpec {
                    glyph: "LB",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::NextTab => GlyphSpec {
                    glyph: "RB",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::SwitchTabs => GlyphSpec {
                    glyph: "LB/RB",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::Menu | UiAction::Continue => GlyphSpec {
                    glyph: "Menu",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::QuickOverlay | UiAction::TouchpadOrExtra => GlyphSpec {
                    glyph: "Guide",
                    is_keycap: false,
                    is_wide: true,
                },
            },
            ActiveInputDevice::Nintendo => match action {
                UiAction::Confirm => GlyphSpec {
                    glyph: if self.nintendo_swap_confirm { "B" } else { "A" },
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Back => GlyphSpec {
                    glyph: if self.nintendo_swap_confirm { "A" } else { "B" },
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Options | UiAction::Backspace => GlyphSpec {
                    glyph: "Y",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::Search | UiAction::Space => GlyphSpec {
                    glyph: "X",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::PrevTab => GlyphSpec {
                    glyph: "L",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::NextTab => GlyphSpec {
                    glyph: "R",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::SwitchTabs => GlyphSpec {
                    glyph: "L/R",
                    is_keycap: false,
                    is_wide: true,
                },
                UiAction::Menu | UiAction::Continue => GlyphSpec {
                    glyph: "+",
                    is_keycap: false,
                    is_wide: false,
                },
                UiAction::QuickOverlay | UiAction::TouchpadOrExtra => GlyphSpec {
                    glyph: "Home",
                    is_keycap: false,
                    is_wide: true,
                },
            },
            ActiveInputDevice::KeyboardMouse => match action {
                UiAction::Confirm | UiAction::Continue => GlyphSpec {
                    glyph: "Enter",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::Back => GlyphSpec {
                    glyph: "Esc",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::Options => GlyphSpec {
                    glyph: "F2",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::Search => GlyphSpec {
                    glyph: "Ctrl+K",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::PrevTab => GlyphSpec {
                    glyph: "Q",
                    is_keycap: true,
                    is_wide: false,
                },
                UiAction::NextTab => GlyphSpec {
                    glyph: "E",
                    is_keycap: true,
                    is_wide: false,
                },
                UiAction::SwitchTabs => GlyphSpec {
                    glyph: "Tab",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::Menu => GlyphSpec {
                    glyph: "M",
                    is_keycap: true,
                    is_wide: false,
                },
                UiAction::QuickOverlay | UiAction::TouchpadOrExtra => GlyphSpec {
                    glyph: "F12",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::Backspace => GlyphSpec {
                    glyph: "Bksp",
                    is_keycap: true,
                    is_wide: true,
                },
                UiAction::Space => GlyphSpec {
                    glyph: "Space",
                    is_keycap: true,
                    is_wide: true,
                },
            },
        }
    }
}

/// Classifies a connected controller by USB/Bluetooth vendor ID (hex) and device name.
#[must_use]
pub fn classify_gamepad_device(vendor_hex: Option<&str>, name: &str) -> ActiveInputDevice {
    if let Some(raw_vid) = vendor_hex {
        let vid = raw_vid
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X")
            .to_ascii_lowercase();
        match vid.as_str() {
            "054c" => return ActiveInputDevice::PlayStation,
            "057e" => return ActiveInputDevice::Nintendo,
            "045e" => return ActiveInputDevice::Xbox,
            _ => {}
        }
    }

    let low = name.trim().to_ascii_lowercase();
    if low.contains("xbox") || low.contains("x-box") || low.contains("xinput") {
        ActiveInputDevice::Xbox
    } else if low.contains("dualsense")
        || low.contains("dualshock")
        || low.contains("playstation")
        || low.contains("sony")
        || low.contains("ps5")
        || low.contains("ps4")
        || low.contains("wireless controller")
    {
        ActiveInputDevice::PlayStation
    } else if low.contains("nintendo")
        || low.contains("switch")
        || low.contains("joy-con")
        || low.contains("joycon")
        || low.contains("pro controller")
    {
        ActiveInputDevice::Nintendo
    } else {
        ActiveInputDevice::Xbox
    }
}

/// Semantic event emitted by the background evdev gamepad listener.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamepadAction {
    Up,
    Down,
    Left,
    Right,
    /// Physical `BTN_SOUTH` (Xbox `A` / PS `✕` / Switch `B`).
    South,
    /// Physical `BTN_EAST` (Xbox `B` / PS `○` / Switch `A`).
    East,
    /// Physical `BTN_WEST` (Xbox `X` / PS `□` / Switch `Y`).
    Options,
    /// Physical `BTN_NORTH` (Xbox `Y` / PS `△` / Switch `X`).
    Search,
    PrevTab,
    NextTab,
    Menu,
    Guide,
}

impl GamepadAction {
    /// Resolves whether a physical face button means Confirm or Back on the active device.
    #[must_use]
    pub const fn resolves_confirm(self, device: ActiveInputDevice, nintendo_swap: bool) -> bool {
        match (self, device, nintendo_swap) {
            (Self::East, ActiveInputDevice::Nintendo, false) => true,
            (Self::South, ActiveInputDevice::Nintendo, true) => true,
            (Self::South, ActiveInputDevice::Nintendo, false) => false,
            (Self::East, ActiveInputDevice::Nintendo, true) => false,
            (Self::South, _, _) => true,
            _ => false,
        }
    }

    #[must_use]
    pub const fn resolves_back(self, device: ActiveInputDevice, nintendo_swap: bool) -> bool {
        match (self, device, nintendo_swap) {
            (Self::South, ActiveInputDevice::Nintendo, false) => true,
            (Self::East, ActiveInputDevice::Nintendo, true) => true,
            (Self::East, ActiveInputDevice::Nintendo, false) => false,
            (Self::South, ActiveInputDevice::Nintendo, true) => false,
            (Self::East, _, _) => true,
            _ => false,
        }
    }
}

/// Gamepad event tagged with the classified physical controller family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GamepadInputEvent {
    pub device: ActiveInputDevice,
    pub action: GamepadAction,
}

// Linux input-event-codes.h constants.
const EV_KEY: u16 = 0x01;
const EV_ABS: u16 = 0x03;
const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_START: u16 = 0x13b;
const BTN_MODE: u16 = 0x13c;
const BTN_DPAD_UP: u16 = 0x220;
const BTN_DPAD_DOWN: u16 = 0x221;
const BTN_DPAD_LEFT: u16 = 0x222;
const BTN_DPAD_RIGHT: u16 = 0x223;
const ABS_HAT0X: u16 = 0x10;
const ABS_HAT0Y: u16 = 0x11;

#[repr(C)]
#[derive(Clone, Copy)]
struct RawInputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

struct OpenGamepad {
    file: File,
    device: ActiveInputDevice,
    hat_x: i32,
    hat_y: i32,
}

fn is_gamepad_sysfs_dir(event_dir: &Path, name: &str) -> bool {
    let device_dir = event_dir.join("device");
    if let Ok(entries) = fs::read_dir(&device_dir) {
        for entry in entries.flatten() {
            if let Some(fname) = entry.file_name().to_str()
                && fname.starts_with("js")
            {
                return true;
            }
        }
    }
    let low = name.to_ascii_lowercase();
    low.contains("inputplumber")
        || low.contains("dualsense")
        || low.contains("dualshock")
        || low.contains("playstation")
        || low.contains("xbox")
        || low.contains("x-box")
        || low.contains("nintendo")
        || low.contains("switch pro")
        || low.contains("joy-con")
        || low.contains("gamepad")
        || low.contains("wireless controller")
}

fn discover_gamepads(existing: &mut HashMap<PathBuf, OpenGamepad>) {
    let Ok(entries) = fs::read_dir("/sys/class/input") else {
        return;
    };
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(event_name) = fname.to_str() else {
            continue;
        };
        if !event_name.starts_with("event") {
            continue;
        }
        let dev_path = PathBuf::from("/dev/input").join(event_name);
        if existing.contains_key(&dev_path) {
            continue;
        }
        let sysfs_dir = entry.path();
        let name = fs::read_to_string(sysfs_dir.join("device/name"))
            .unwrap_or_default()
            .trim()
            .to_string();
        if !is_gamepad_sysfs_dir(&sysfs_dir, &name) {
            continue;
        }
        let vendor = fs::read_to_string(sysfs_dir.join("device/id/vendor")).ok();
        let device = classify_gamepad_device(vendor.as_deref(), &name);
        let opened = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(&dev_path);
        if let Ok(file) = opened {
            existing.insert(
                dev_path,
                OpenGamepad {
                    file,
                    device,
                    hat_x: 0,
                    hat_y: 0,
                },
            );
        }
    }
}

fn decode_raw_event(ev: &RawInputEvent, hat_x: &mut i32, hat_y: &mut i32) -> Option<GamepadAction> {
    match ev.type_ {
        EV_KEY if ev.value == 1 => match ev.code {
            BTN_SOUTH => Some(GamepadAction::South),
            BTN_EAST => Some(GamepadAction::East),
            BTN_WEST => Some(GamepadAction::Options),
            BTN_NORTH => Some(GamepadAction::Search),
            BTN_TL => Some(GamepadAction::PrevTab),
            BTN_TR => Some(GamepadAction::NextTab),
            BTN_START => Some(GamepadAction::Menu),
            BTN_MODE => Some(GamepadAction::Guide),
            BTN_DPAD_UP => Some(GamepadAction::Up),
            BTN_DPAD_DOWN => Some(GamepadAction::Down),
            BTN_DPAD_LEFT => Some(GamepadAction::Left),
            BTN_DPAD_RIGHT => Some(GamepadAction::Right),
            _ => None,
        },
        EV_ABS if ev.code == ABS_HAT0X => {
            let prev = *hat_x;
            *hat_x = ev.value;
            if ev.value != prev {
                match ev.value {
                    -1 => Some(GamepadAction::Left),
                    1 => Some(GamepadAction::Right),
                    _ => None,
                }
            } else {
                None
            }
        }
        EV_ABS if ev.code == ABS_HAT0Y => {
            let prev = *hat_y;
            *hat_y = ev.value;
            if ev.value != prev {
                match ev.value {
                    -1 => Some(GamepadAction::Up),
                    1 => Some(GamepadAction::Down),
                    _ => None,
                }
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Spawns a non-blocking background thread that listens for Linux `/dev/input/event*`
/// gamepad events (including InputPlumber virtual controllers) and forwards them over `tx`.
pub fn spawn_gamepad_listener(tx: mpsc::Sender<GamepadInputEvent>) {
    std::thread::spawn(move || {
        let mut pads: HashMap<PathBuf, OpenGamepad> = HashMap::new();
        let mut last_scan = Instant::now() - Duration::from_secs(10);
        let mut buf = [0u8; std::mem::size_of::<RawInputEvent>()];

        loop {
            if last_scan.elapsed() >= Duration::from_secs(2) {
                discover_gamepads(&mut pads);
                last_scan = Instant::now();
            }

            let mut disconnected: Vec<PathBuf> = Vec::new();
            let mut stop = false;
            for (path, pad) in &mut pads {
                loop {
                    match pad.file.read(&mut buf) {
                        Ok(n) if n == std::mem::size_of::<RawInputEvent>() => {
                            let ev = RawInputEvent {
                                tv_sec: i64::from_ne_bytes([
                                    buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
                                ]),
                                tv_usec: i64::from_ne_bytes([
                                    buf[8], buf[9], buf[10], buf[11], buf[12], buf[13], buf[14],
                                    buf[15],
                                ]),
                                type_: u16::from_ne_bytes([buf[16], buf[17]]),
                                code: u16::from_ne_bytes([buf[18], buf[19]]),
                                value: i32::from_ne_bytes([buf[20], buf[21], buf[22], buf[23]]),
                            };
                            if let Some(action) =
                                decode_raw_event(&ev, &mut pad.hat_x, &mut pad.hat_y)
                                && tx
                                    .send(GamepadInputEvent {
                                        device: pad.device,
                                        action,
                                    })
                                    .is_err()
                            {
                                stop = true;
                                break;
                            }
                        }
                        Ok(_) => break,
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                        Err(_) => {
                            disconnected.push(path.clone());
                            break;
                        }
                    }
                }
                if stop {
                    break;
                }
            }
            if stop {
                break;
            }
            for path in disconnected {
                pads.remove(&path);
            }
            std::thread::sleep(Duration::from_millis(if pads.is_empty() {
                250
            } else {
                16
            }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_vendors_and_names_accurately() {
        assert_eq!(
            classify_gamepad_device(Some("054c"), "Generic Controller"),
            ActiveInputDevice::PlayStation
        );
        assert_eq!(
            classify_gamepad_device(Some("0x057E"), "Wireless Pad"),
            ActiveInputDevice::Nintendo
        );
        assert_eq!(
            classify_gamepad_device(None, "Sony Interactive Entertainment DualSense"),
            ActiveInputDevice::PlayStation
        );
        assert_eq!(
            classify_gamepad_device(None, "DualShock 4"),
            ActiveInputDevice::PlayStation
        );
        assert_eq!(
            classify_gamepad_device(None, "Switch Pro Controller"),
            ActiveInputDevice::Nintendo
        );
        assert_eq!(
            classify_gamepad_device(Some("045e"), "Xbox Wireless Controller"),
            ActiveInputDevice::Xbox
        );
        assert_eq!(
            classify_gamepad_device(None, "InputPlumber Virtual Gamepad"),
            ActiveInputDevice::Xbox
        );
    }

    #[test]
    fn keyboard_mouse_never_emits_xbox_face_badges() {
        let state = InputState::new(ActiveInputDevice::KeyboardMouse);
        let actions = [
            UiAction::Confirm,
            UiAction::Back,
            UiAction::Options,
            UiAction::Search,
            UiAction::PrevTab,
            UiAction::NextTab,
            UiAction::SwitchTabs,
            UiAction::Menu,
            UiAction::QuickOverlay,
            UiAction::Backspace,
            UiAction::Space,
            UiAction::Continue,
        ];
        for action in actions {
            let spec = state.glyph_for(action);
            assert!(
                spec.is_keycap,
                "KB+M must render keycap for {action:?}, got {spec:?}"
            );
            assert!(
                !matches!(spec.glyph, "A" | "B" | "X" | "Y" | "LB" | "RB" | "LB/RB"),
                "KB+M leaked console glyph for {action:?}: {}",
                spec.glyph
            );
        }
        assert_eq!(state.glyph_for(UiAction::Confirm).glyph, "Enter");
        assert_eq!(state.glyph_for(UiAction::Back).glyph, "Esc");
        assert_eq!(state.glyph_for(UiAction::Search).glyph, "Ctrl+K");
    }

    #[test]
    fn playstation_and_xbox_glyphs_match_hardware() {
        let ps = InputState::new(ActiveInputDevice::PlayStation);
        assert_eq!(ps.glyph_for(UiAction::Confirm).glyph, "✕");
        assert_eq!(ps.glyph_for(UiAction::Back).glyph, "○");
        assert_eq!(ps.glyph_for(UiAction::Options).glyph, "□");
        assert_eq!(ps.glyph_for(UiAction::Search).glyph, "△");
        assert_eq!(ps.glyph_for(UiAction::PrevTab).glyph, "L1");
        assert_eq!(ps.glyph_for(UiAction::NextTab).glyph, "R1");
        assert_eq!(ps.glyph_for(UiAction::SwitchTabs).glyph, "L1/R1");
        assert_eq!(ps.glyph_for(UiAction::Menu).glyph, "Options");
        assert_eq!(ps.glyph_for(UiAction::QuickOverlay).glyph, "Touchpad");

        let xbox = InputState::new(ActiveInputDevice::Xbox);
        assert_eq!(xbox.glyph_for(UiAction::Confirm).glyph, "A");
        assert_eq!(xbox.glyph_for(UiAction::Back).glyph, "B");
        assert_eq!(xbox.glyph_for(UiAction::Options).glyph, "X");
        assert_eq!(xbox.glyph_for(UiAction::Search).glyph, "Y");
        assert_eq!(xbox.glyph_for(UiAction::PrevTab).glyph, "LB");
        assert_eq!(xbox.glyph_for(UiAction::NextTab).glyph, "RB");
    }

    #[test]
    fn nintendo_confirm_cancel_swap_toggles_cleanly() {
        let mut nt = InputState::new(ActiveInputDevice::Nintendo);
        assert_eq!(nt.glyph_for(UiAction::Confirm).glyph, "A");
        assert_eq!(nt.glyph_for(UiAction::Back).glyph, "B");
        assert!(GamepadAction::East.resolves_confirm(ActiveInputDevice::Nintendo, false));
        assert!(GamepadAction::South.resolves_back(ActiveInputDevice::Nintendo, false));

        nt.nintendo_swap_confirm = true;
        assert_eq!(nt.glyph_for(UiAction::Confirm).glyph, "B");
        assert_eq!(nt.glyph_for(UiAction::Back).glyph, "A");
        assert!(GamepadAction::South.resolves_confirm(ActiveInputDevice::Nintendo, true));
        assert!(GamepadAction::East.resolves_back(ActiveInputDevice::Nintendo, true));
    }

    #[test]
    fn cli_parser_supports_all_aliases() {
        assert_eq!(
            ActiveInputDevice::parse_cli("kb"),
            Some(ActiveInputDevice::KeyboardMouse)
        );
        assert_eq!(
            ActiveInputDevice::parse_cli("ps"),
            Some(ActiveInputDevice::PlayStation)
        );
        assert_eq!(
            ActiveInputDevice::parse_cli("xbox"),
            Some(ActiveInputDevice::Xbox)
        );
        assert_eq!(
            ActiveInputDevice::parse_cli("switch"),
            Some(ActiveInputDevice::Nintendo)
        );
        assert_eq!(ActiveInputDevice::parse_cli("unknown"), None);
    }
}
