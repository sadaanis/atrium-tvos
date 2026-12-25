# Atrium TVOS — Design System & Motion Specification (`DESIGN_SYSTEM.md`)

**Version:** 1.0 (V1 Baseline)  
**Identity:** Atrium Liquid Glass — Cyan-to-Violet Faceted `A`  
**Targets:** 4K Living-Room TVs (10-foot UI), Dedicated Gaming PCs, x86_64 Handhelds (7–8" 800p/1080p)

These rules are **merge-blocking** across `atrium-compositor`, `atrium-shell`, `atrium-installer`, and `atrium-tvd`.

---

## 1. Brand Identity & Color Tokens

| Token | Value | Usage |
| :--- | :--- | :--- |
| `--atrium-bg-obsidian` | `#07080D` | Root OLED window background (Layer 1 base). |
| `--atrium-bg-deep` | `#0C0F19` | Secondary panels, installer canvas, settings rail. |
| `--atrium-glass-surface` | `rgba(16, 20, 32, 0.62)` | Layer 3 Liquid Glass right sidebar & bottom quick-action pill (paired with compositor dual-Kawase blur). |
| `--atrium-glass-elevated` | `rgba(26, 32, 50, 0.72)` | Focused cards, modal sheets, dropdowns. |
| `--atrium-rim-specular` | `rgba(255, 255, 255, 0.14)` | 1px top/left directional specular glass edge. |
| `--atrium-rim-cyan` | `rgba(0, 229, 255, 0.48)` | Active focus ring highlight border. |
| `--atrium-accent-cyan` | `#00E5FF` | Primary faceted `A` start stop, active toggles, progress heads. |
| `--atrium-accent-violet` | `#7C3AED` | Primary faceted `A` end stop, secondary glows, selected pills. |
| `--atrium-text-primary` | `#F4F7FF` | Titles, body copy on dark surfaces. |
| `--atrium-text-secondary` | `#9CA8C7` | Metadata, hints, unfocused categories. |
| `--atrium-status-ok` | `#34D399` | Safe Mode Ready, EACv2 OK, Online. |
| `--atrium-status-warn` | `#FBBF24` | BitLocker/LUKS warning, thermal throttling, partial check. |
| `--atrium-status-error` | `#F43F5E` | Anti-cheat block, failed check, destructive action. |

**Existing Branding Assets:** Reused from `/usr/share/anid/branding/` (`icon.svg`, `Logo.svg`, `Bootintro.mp4`).

---

## 2. Typography & 10-Foot Scale

- **Primary Font:** `Space Grotesk` (300–700), falling back to `DejaVu Sans`, `Noto Color Emoji`, `Noto Sans Math`, `Noto Sans Symbols`, `Noto Sans Symbols 2`.
- **Automatic DPI Scaling:** Handled in `atrium-compositor` via physical screen size and resolution (`auto_scale_for_output`):
  - **4K TV (3840×2160, ~1200–1600 mm):** `2.0x` logical scale (1920×1080 logical canvas).
  - **1440p Display (2560×1440):** `1.25x–1.5x` logical scale.
  - **Handheld (1280×800 / 1920×1080, 7–8"):** `1.0x–1.25x` logical scale.
- Minimum readable body text at 10-foot viewing distance: `16px` logical (`14px` reserved for micro-badges/glyph hints).

---

## 3. Motion Primitives & Interruptible Spring Physics

All animations use **velocity-preserving analytical damped springs**. Rapid D-pad or stick input **must smoothly retarget mid-flight**—never snap or reset velocity to `0`.

| Token | Target Timing | Spring Parameters (`stiffness`, `damping`, `mass`) | Sensory Pairing | Usage |
| :--- | :--- | :--- | :--- | :--- |
| `FOCUS_SNAP` | `~120 ms` | `(520.0, 36.0, 1.0)` | Subtle glass audio tick + light haptic pulse | Focus-ring glides, toggle flips, tile hover elevation. |
| `PANEL_TRANSITION` | `~260 ms` | `(260.0, 28.0, 1.0)` | Soft air/glass whoosh | Home ↔ Store zoom, Layer 3 Overlay slide, modal sheets. |
| `AMBIENT_BACKDROP` | `~350 ms` | Ease-out `cubic-bezier(0.0, 0.0, 0.58, 1.0)` | Silent | Hero backdrop crossfades and dynamic accent color extraction. |

### Merge-Blocking Motion Rules
1. **Zero Hot-Path Layout Reflow:** Never animate `width` or `height` inside render loops. Animate strictly compositor-cheap properties: `opacity`, transforms/offsets, `BoxShadow`, and color tints. This guarantees locked 60/120 FPS on 15W handhelds.
2. **One Motion Owner Per Surface:** Every animated view owns a single transition state machine. Never attach competing animation hooks to the same element.
3. **Zero Blank Frames / Generic Spinners:** Every async image, Flathub API v2 fetch, or D-Bus query displays a soft shimmer skeleton or blurred placeholder before crossfading in.
4. **Reduced-Motion Accessibility:** When `reduced_motion = true`, replace all spatial slides and zooms with fast, orientation-preserving `opacity` crossfades (`120 ms` ease-out).
5. **Deterministic 4-Plane Layering:**
   - **Layer 0 (`Content`):** Active fullscreen game (native Wayland, XWayland, or micro-`gamescope`), Moonfin, or Steam Big Picture.
   - **Layer 1 (`Shell`):** `AtriumShell` (`gpui-ce`) or `atrium-installer`.
   - **Layer 2 (`Modal`):** `atrium-epic-checkout` (WebKitGTK), QR dialogs, system prompts.
   - **Layer 3 (`Overlay`):** Detached Liquid Glass right sidebar & optional TV bottom quick-action pill with compositor dual-Kawase blur.

---

## 4. Sensory & Audio/Haptic Tokens

- **Focus Tick:** Synthesized 18 ms high-passed sine ping (`2100 Hz -> 1400 Hz`, `-22 dBFS`), never clipping over game audio.
- **Confirm Chime:** Soft two-note harmonic fifth (`C6 -> G6`, `65 ms`, `-18 dBFS`).
- **Back / Cancel:** Low damped thud (`320 Hz -> 180 Hz`, `40 ms`, `-20 dBFS`).
- **Haptics:** `evdev` force-feedback weak rumble impulse (`12 ms` @ `0.18` magnitude) on focus snap; `28 ms` @ `0.35` on launch/confirm. Silently disabled when the device reports no FF support.

---

## 5. Rust & IPC Hygiene Policy

- **Zero `.unwrap()`, `.expect()`, or `panic!()` in runtime paths** across `atrium-ipc`, `atrium-compositor`, `atrium-tvd`, and `atrium-pam-pin` (enforced via `[workspace.lints.clippy]`).
- All privileged operations live exclusively behind typed `zbus` D-Bus interfaces:
  - `org.atrium.System`
  - `org.atrium.UserManager`
  - `org.atrium.GameLauncher`
  - `org.atrium.Media`
  - `org.atrium.Hardware`
  - `org.atrium.Compositor`
- Caller UID and PolicyKit authorization must be checked on every mutating privileged method in `atrium-tvd`.
- **Hard Auth Rule:** Steam and Epic are **never** OS login providers (`ProfileKind` makes them unrepresentable at compile time).
