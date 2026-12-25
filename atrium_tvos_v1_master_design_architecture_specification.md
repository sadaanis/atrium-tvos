# Atrium TVOS V1 — Master Design & Architecture Specification

**Version:** 1.0 (V1 Baseline)  
**Target Form Factors:** Living-Room HTPCs (4K TVs), Dedicated Gaming PCs, and x86_64 Handhelds (7–8" 800p/1080p)  
**Design Language:** Atrium Liquid Glass (Cyan-to-Violet Faceted `A` Identity)  
**Core Stack:** Custom Arch Linux Base + Selective CachyOS Components + 100% Native Rust OS Layer (`Smithay`, `gpui-ce`, `atrium-tvd`, `Tauri`, `iroh`, `nostr-sdk`)

---

## 1. Executive Vision & Core Philosophy

**Atrium TVOS** is a zero-bloat, console-grade, all-in-one (AIO) gaming and living-room media operating system. It delivers the immediate, tactile polish of a PS5/Xbox/Switch while preserving the openness of PC gaming and self-hosted media.

### Non-Negotiable Architectural Principles
1. **No Base ISO Forking:** Atrium TVOS is **not** built on top of the CachyOS ISO. It is assembled from scratch using a custom `archiso` / `mkosi` profile on a clean Arch Linux base, selectively pulling **only** the required CachyOS packages (kernels, schedulers, Proton builds, EACv2 signing chain, and microarchitecture-optimized libraries) from CachyOS repositories.
2. **No Kernel Forking:** Atrium TVOS uses upstream CachyOS kernels (`linux-cachyos` and `linux-cachyos-eac`) unmodified so it inherits CachyOS's Epic-trusted **EAC Linux v2** signing chain and zero-maintenance kernel updates.
3. **Zero Electron Overhead:** The compositor (`atrium-compositor`), shell (`AtriumShell`), system daemon (`atrium-tvd`), and installer are written in native **Rust**. Web-heavy checkout/OAuth flows use lightweight **Tauri (WebKitGTK)** windows.
4. **Zero Mandatory Self-Hosted Servers (V1):** Every V1 feature works with zero central user database. Packages and ISOs live on static object storage (**Cloudflare R2** / **GitHub Releases**), while social identity, DMs, and P2P voice use decentralized **Nostr + `iroh`**.
5. **Everything Just Works:** From the controller-navigable live ISO installer to hardware-detected upscaling, wake-on-controller, and one-click optional modes, users never need to touch a terminal to use the console.

---

## 2. Base OS & Selective CachyOS Component Assembly

Atrium TVOS is built from scratch using a custom `archiso` recipe (`atrium-iso-builder`). It configures `pacman.conf` to enable Arch core/extra alongside CachyOS's `cachyos` (and auto-detected `cachyos-v3` / `cachyos-v4` / `cachyos-znver4`) repositories, installing **only** the exact components needed:

| Component Category | Exact Packages Pulled | Purpose |
| :--- | :--- | :--- |
| **Kernels** | `linux-cachyos`, `linux-cachyos-headers` (default); `linux-cachyos-eac` (on-demand EACv2) | Low-latency BORE scheduler, NTSYNC, and Epic-trusted EACv2 signing chain. |
| **Schedulers & Tuning** | `scx-scheds` (`scx_lavd` / `scx_bpfland`), `ananicy-cpp`, `cachyos-ananicy-rules` | Frame-time stability and automatic process priority tuning for games vs. background tasks. |
| **Bootloader & Recovery** | `systemd-boot` (default), `systemd-boot-cachyos-signed`, `cachyos-eac-signing-key`, `sbctl` | Mandatory for EACv2 measured-boot attestation (no GRUB/Limine). |
| **Gaming Runtime** | `proton-cachyos`, `proton-cachyos-slr`, `gamescope`, `mangohud`, `gamemode`, `steam` | Native OptiScaler/FSR4/DLSS env wiring, Steam Linux Runtime isolation, and spatial scaling fallback. |
| **Filesystem** | `btrfs-progs` (subvolumes: `@`, `@home`, `@var_games`, `@snapshots`) | Atomic snapshots, compression (`zstd:1`), and clean rollback. |
| **Atrium Packages** | `atrium-compositor`, `atrium-shell`, `atrium-tvd`, `atrium-installer`, `inputplumber` | Served from Atrium's signed **Cloudflare R2 Pacman repository**. |

---

## 3. Custom Wayland Compositor (`atrium-compositor` via Smithay)

Instead of bolting a desktop WM onto a TV or relying solely on a nested Gamescope session for the entire UI, Atrium TVOS ships a **purpose-built 10-foot Wayland compositor written from scratch in Rust using `smithay`**.

### Core Responsibilities
* **DRM/KMS Direct Scanout & Zero-Copy Presentation:** Renders directly to the display via `smithay::backend::drm` + `gbm` + `EGL`/`wgpu`. Supports **VRR (Adaptive Sync)**, **HDR10 metadata**, **tearing (`wp_tearing_control_v1`)**, and automatic 4K/1440p/handheld DPI scaling.
* **True Native Layering (Solves Overlay Transparency Bugs):** Manages four explicit compositor planes:
  1. **Layer 0 (Content Plane):** Active fullscreen game (native Wayland, XWayland via `smithay::xwayland`, or micro-`gamescope` sandbox when resolution spoofing is active), Moonfin, or Steam Big Picture.
  2. **Layer 1 (Shell Plane):** `AtriumShell` (`gpui-ce`) Home, Store, Settings, and Greeter.
  3. **Layer 2 (Modal Plane):** Tauri (WebKitGTK) Epic Checkout windows, QR dialogs, and system prompts.
  4. **Layer 3 (Overlay Plane):** Detached Liquid Glass right sidebar and optional TV bottom quick-action pill. Rendered natively by the compositor with hardware-accelerated blur—completely eliminating Gamescope's NVIDIA overlay transparency bugs.
* **Built-In Spatial Scaling & Frame Pacing:** Integrates lightweight **FSR 1.0 / NIS / Integer** fragment shaders directly in the compositor for older titles and anti-cheat Safe Mode, plus per-game refresh rate/FPS limiting (`30`, `40`, `60`, `90`, `120` Hz).
* **Window Focus & Input Routing:** Cooperates with `InputPlumber` and `atrium-tvd` over D-Bus so opening Layer 3 (Overlay) immediately traps all gamepad/keyboard events without leaking inputs to Layer 0 (Game).

---

## 4. End-to-End Seamless User Experience

### 4.1 Custom Live ISO Installer (`atrium-installer`)
Booting the Atrium TVOS ISO launches `atrium-compositor` + a stripped-down `gpui-ce` installer navigable 100% by **gamepad, TV remote, or keyboard/mouse**:
1. **Hardware & Network Auto-Probe:** Detects GPU vendor (AMD/NVIDIA/Intel), handheld vs. desktop form factor, Wi-Fi/Ethernet, and UEFI/TPM/IOMMU status.
2. **Simple Disk Selection:** Offers *"Erase Disk & Install Atrium TVOS (Btrfs + systemd-boot)"* or *"Advanced Partitioning"*. Automatically sets up `/boot` (FAT32, 2 GB for multiple signed kernels) and Btrfs subvolumes.
3. **Zero-Friction Provisioning:** Pulls/installs the base system, auto-installs the correct GPU drivers (`mesa`/`radv`, `nvidia-open` or `580xx`, `vulkan-intel`), configures `systemd-boot` and `greetd`, and reboots straight into Onboarding.

### 4.2 Custom Console Greeter & Multi-User Isolation
`greetd` launches `atrium-compositor --greeter` hosting `AtriumShell --greeter`.
* **Allowed OS Profile Types (Strictly Enforced):**
  1. **Local Profile:** 100% offline, zero cloud accounts.
  2. **Hydra Account:** Syncs upstream Hydra profile and library lists.
  3. **Decentralized Atrium ID:** Local `secp256k1` (`nostr-sdk`) + `Ed25519` (`iroh`) keypair generated on-device with QR/USB backup prompt.
  4. **Hybrid (Hydra + Decentralized Atrium ID):** Binds both to one console profile.
  * **Hard Rule:** **Steam and Epic are NEVER OS login providers** and never appear on the greeter.
* **Auth Methods:** Passwordless couch login, 4-button controller PIN (custom PAM module), or standard password.
* **1:1 Linux User Isolation:** Every profile maps to a real Linux user (`UID` + `/home/<user>`), created via `atrium-tvd`'s privileged `org.atrium.UserManager` D-Bus interface:
  * **Isolated Per User:** Game saves, Wine/Proton prefixes (`~/.local/share/atrium/prefixes`), Steam client state (`~/.steam`), Epic Tauri WebView cookies (`~/.local/share/atrium/epic-webview`), Flatpak app data (`~/.var/app`), and encrypted identity tokens.
  * **Shared Across Console:** Installed game binaries (`/var/lib/atrium/games`, `setgid gamers`) and system-wide Flatpak binaries (`flatpak --system`) so users never download the same 100 GB game twice.

### 4.3 Modular First-Boot Onboarding Wizard
Every major subsystem is presented as a clean, controller-friendly toggle card with a **"Use Recommended Defaults"** fast path. **Every single toggle can be installed, enabled, or removed later** from *Settings → Extensions & Features*:

| Feature Card | Default | Behavior |
| :--- | :--- | :--- |
| **Storefronts** (Steam Big Picture + Epic Tauri Checkout) | **ON** | Configures `steam -silent` background warm-up and Epic Tauri checkout. |
| **Auto Upscaling & Safe Mode** | **ON** | Hardware-detects GPU, enables `proton-cachyos` + OptiScaler defaults and anti-cheat guard. |
| **AIO Media Hub** (Jellyfin + Moonfin + Legal IPTV) | **ON** | Auto-configures hardware transcoding (VA-API/QSV/NVENC) and lets user pick `Free-TV/IPTV` or country-filtered `iptv-org` lists. |
| **Couch AI (Hermes + Ternary Bonsai 2)** | **ON** | Auto-suggests **4B PQ2_0-MTP** (16 GB+ RAM / dGPU) or **2B PQ2_0/PTQ1_0** (handhelds/8 GB RAM), both with `Q8_0` `mmproj`. |
| **Media Automation (`HolyArrs`)** | **OFF** | 1-click opt-in rootless localhost Podman container. |
| **Guided EAC Linux v2** | **OFF** | Hardware pre-check (`eac-status`) + guided 1-click provisioning. |
| **Desktop Mode (`atrium-desktop`)** | **OFF** | 1-click installable Hyprland + Quickshell couch-friendly desktop. |
| **Windows Mode (4K DRM VFIO)** | **OFF** | 1-click guided Win11 KVM + VFIO + matching Atrium `.exe` shell. |
| **Atrium Bridge (ESP32)** | **Auto** | Silent until an ESP32 is plugged into USB, then auto-prompts `espflash` module picker. |

---

## 5. `AtriumShell` (`gpui-ce` Fork of Hydra Neo v5.0)

All primary TVOS interfaces run inside **one single pure-Rust `gpui-ce` binary** (`atrium-shell`), pinned to a stable Hydra Neo `v5.0` tag to isolate upstream rebases.

### 5.1 The "Fake App" View Architecture
`AtriumShell` wraps Hydra Neo's UI inside a top-level state router (`ShellRoute`):
* **`Home` (Default Boot View):** PS5/Xbox-style 10-foot dashboard with a full-bleed reactive hero banner and a unified horizontal carousel mixing pinned games, media apps (Jellyfin/Moonfin), one-click mode tiles (Desktop/Windows), and the **Atrium Store** tile.
* **`Store` ("Fake App" Launch):** Clicking the **Atrium Store** tile triggers a 260 ms damped-spring zoom transition and mounts Hydra Neo's catalog/library layout internally—zero process spawn, zero focus handoff. Includes three sub-tabs:
  1. **Games:** Steam, Epic, Hydra catalog, SteamGridDB art, and BYO sources.
  2. **Apps (Flathub API v2):** Direct integration with `https://flathub.org/api/v2` (icons, screenshots, verified badges, brand-color Liquid Glass tinting). Leads with a curated **"TV & Controller Ready"** shelf (Kodi, Stremio, Moonfin, RetroArch, Vesktop, Spotify) using AppStream `gamepad`/`tv-remote` metadata, backed by `libflatpak` (`FlatpakTransaction`) in `atrium-tvd`.
  3. **Atrium Essentials:** Curated prebuilt binaries from Atrium's Cloudflare R2 Pacman repo (`atrium-desktop`, Windows Mode, system utilities).
* **`Settings`:** Console-native two-column `gpui-ce` interface (large icon categories left, oversized D-pad controls right) talking to `atrium-tvd` over D-Bus. Tucks Hydra's native library/source preferences into *Library & Sources*.
* **`Overlay`:** Detached Liquid Glass **right sidebar** (Performance & Upscaling, Audio & Display, Controllers/TV Control, Party Voice, Power) plus an optional PS5-style **bottom quick-action pill** on TVs (Home, App Switcher, Hold-to-Talk Hermes, Screenshot/Record).

### 5.2 Storefront Checkout & Execution
* **Steam:** Keeps official `steam -silent` warm in the background. Clicking **Buy on Steam** or opening Steam fires `steam://store/<appid>` or `steam -gamepadui` (avoiding `-steamos3` unless `steamos-session-select` is mapped back to `AtriumShell`). `InputPlumber` passes quick Guide taps to Steam while focused and reserves long-press Guide / `Guide + Start` to return to Atrium.
* **Epic Games (Tauri WebKitGTK):** Opens `store.epicgames.com` in a dedicated per-user Tauri window with:
  * Automatic NVIDIA Wayland guards (`__NV_DISABLE_EXPLICIT_SYNC=1`, fallback `WEBKIT_DISABLE_DMABUF_RENDERER=1`).
  * Persistent per-user `data_directory` and `NewWindow` modal handling for PayPal/3DS popups.
  * Automatic `InputPlumber` stick-to-mouse mode for CAPTCHAs + a pinned **"Finish on Phone" QR code** in the window header.
  * Post-purchase URL hook triggering immediate Hydra Epic library sync and an *"Install Now"* toast.

---

## 6. Graphics, Upscaling, Weak Hardware & EAC Linux v2

### 6.1 Hardware-Aware Upscaling & Frame Gen Picker
Exposed globally in Settings and per-game in the Overlay, defaulting to **Auto**:
* **DLSS (NVIDIA RTX 20–50):** `PROTON_DLSS_UPGRADE=1` + `DXVK_NVAPI_DRS_SETTINGS`.
* **FSR 4 / 3.1 (AMD RDNA 2–4 / Universal):** `PROTON_FSR4_UPGRADE=1` (silently applies `DXIL_SPIRV_CONFIG=wmma_rdna3_workaround` on RDNA 3) via `proton-cachyos` + OptiScaler.
* **Intel XeSS / XeFG (Universal Fallback):** `PROTON_USE_OPTISCALER=1` with `Upscalers.Dx12Upscaler=xess` and `dlssg-to-xefg`.
* **Apex Neural Rendering (ANR):** User-imported plugin slot (no bundled binaries due to Apex's redistribution restriction). When selected, `atrium-tvd` disables `PROTON_USE_OPTISCALER` and symlinks the user's ANR + OptiScaler pack cleanly per-game, removing symlinks on switch-back.

### 6.2 Anti-Cheat Safe Mode (Zero-Ban Guard)
Before launching any game, `atrium-tvd` scans for EAC, BattlEye, or known anti-cheat binaries. If detected:
1. Hard-blocks all DLL injection (OptiScaler, ANR, `dlssg-to-xefg`, `lsfg-vk`).
2. Forces `proton-cachyos-slr` (Steam Linux Runtime isolation).
3. Locks upscaling to **In-Game Native** first, then **Compositor / Gamescope Spatial (`-F fsr` / `-F nis`)** at conservative `85%` / `77%` render scales (with inverted CLI sharpness normalized to a `0–100%` slider).

### 6.3 Weak Hardware & Handheld Optimizations
* **Half-Rate Shading (Forced VRS):** Exposes `RADV_FORCE_VRS=2x2` (AMD RDNA 2+ only; auto-hidden on NVIDIA/Intel/older AMD).
* **Frame Pacing:** Native `40 Hz` / `30 FPS` compositor pacing presets.
* **Low-Res Spatial Scaling:** 720p/900p (TV) or 540p/600p (handheld) scaled cleanly via FSR 1.0 or Integer scaling.

### 6.4 Guided One-Click EAC Linux v2 & `BootNext` Auto-Switch
* **Pre-Check:** Wraps `eac-status` to verify TPM 2.0, IOMMU (desktops/laptops), and Secure Boot. Warns BitLocker/LUKS users before key enrollment.
* **Guided BIOS Jump:** If UEFI Setup Mode / TPM / IOMMU is disabled, shows a 3-step checklist + **"Reboot to BIOS"** (`systemctl reboot --firmware-setup`).
* **One-Click Provisioning:** Wraps `eac-setup` to enroll `cachyos-eac-signing-key` + Microsoft + local `sbctl` keys, install `linux-cachyos-eac` + `systemd-boot-cachyos-signed` + signed NVIDIA modules, and create the locked-down EAC boot entry.
* **Auto-Switch ("EAC Mode"):** Launching an EACv2 title from the regular kernel prompts *"Reboot into EACv2 and launch automatically?"*, writes a pending-launch flag, runs `eac-setup boot` (UEFI `BootNext`), boots into `linux-cachyos-eac`, and auto-launches the game. Subsequent reboots return to the standard kernel automatically.

---

## 7. AIO Media Hub, Couch AI & Hardware Interop

### 7.1 Unified Media Hub (`atrium-media.slice`)
* **Jellyfin + Moonfin (`moonfin-bin` + `Moonbase`):** Single 10-foot client for VOD, Watch Parties, Live TV, and DVR. `atrium-tvd` auto-configures VA-API, QSV, or NVENC on first boot.
* **Legal Free IPTV:** Routed directly into Jellyfin's M3U tuner + XMLTV EPG (no separate IPTV app). A daily systemd timer caches playlists locally (`/var/lib/atrium/iptv/channels.m3u`) to prevent remote-fetch dropouts. Defaults to **`Free-TV/IPTV`**, plus country/genre-filtered **`iptv-org`**, optional FAST presets, and custom M3U/XMLTV URLs.
* **HolyArrs (Opt-In):** Rootless Podman container bound strictly to `127.0.0.1:6262` (AGPL-3.0 isolation), zero preconfigured indexers/downloaders (BYO only), using its free zero-key default metadata server (`full` mode) with Settings fields for optional user TMDB/TVDB/OMDb keys (`own`/fallback mode).
* **Gameplay Throttling:** Jellyfin, HolyArrs, and download clients live inside `atrium-media.slice`. The moment a game launches, `atrium-tvd` throttles CPU quota and disk I/O weight so background scans never cause frame-time stutters.

### 7.2 Couch AI (Debloated Hermes + Ternary Bonsai 2)
* **Single Runtime:** PrismML's `llama.cpp` fork (`prism-b10776-d00e252` or newer).
* **Tiers (Both with `mmproj-Q8_0.gguf`):**
  * *Higher Tier:* `Ternary-Bonsai-2-4B-PQ2_0-MTP-Q8_0.gguf` (1.27 GB + 0.37 GB vision).
  * *Lower Tier:* `Ternary-Bonsai-2-2B-PQ2_0.gguf` (0.52 GB, faster prompt processing) or `PTQ1_0` (0.43 GB) + 0.36 GB vision.
* **Mandatory Runtime Guardrails:** Cap context (`-c 16384` or `32768`) with `--cache-type-k q8_0 --cache-type-v q8_0`; default to `BONSAI_THINKING=0` for instant couch tool calls; **automatically unload from VRAM** the instant a game launches (overridable in Settings).

### 7.3 Hardware Interop, Wake-on-Controller & TV Control
* **Wake-on-Controller:** `udev` rules enable `power/wakeup` on gamepads, 2.4 GHz dongles, and `btusb`; `atrium-tvd` sets BlueZ `WakeAllowed=true` on paired controllers; prefers `s2idle` where supported; includes a pre-suspend disconnect guard to prevent 2.4 GHz dongle false-wakes.
* **ESP32 "Atrium Bridge":** USB plug-in auto-triggers built-in `espflash` UI pulling a static `manifest.json` + `.bin` firmware from GitHub Releases (spare-HDMI-port CEC + Wi-Fi WoL, IR receiver/blaster with NVS learning wizard, and community modules).
* **Software LAN TV Control (`TvControlBackend` Trait in `atrium-tvd`):** Zero-ESP32 IP control via SSDP/mDNS discovery for **Samsung Tizen** (`8002` TLS + WoL), **LG webOS** (SSAP `3000/3001` + HDMI switch + WoL), **Roku ECP** (`8060`), **Android TV / Sony Bravia**, and PC monitors via **DDC/CI** (`ddcutil`).

### 7.4 Decentralized Social (V1) & V2 Scope Boundary
* **V1 Decentralized Stack:** `nostr-sdk` (`NIP-17` metadata-private E2EE offline DMs, profiles, friend lists, *"Playing [Game]"* presence across 3–5 public Nostr relays) paired with **`iroh` 1.0 + Opus** for direct QUIC P2P party voice (capped at 6–8 peers, mutual friends only by default, *"Hide My IP (Force Relay)"* toggle, automatic failover across optional community `iroh-relay` and `n0` public relays).
* **Explicitly Deferred to V2:** Centralized **Atrium Portal**, device-to-device **`iroh-blobs`** save sync, and the self-hostable **`atrium-syncd`** container.

### 7.5 One-Click Optional Modes
* **Desktop Mode (`atrium-desktop`):** Downloaded on demand from Atrium's R2 Pacman repo. Uses a one-shot `greetd` session switch (zero reboot) into a couch-friendly floating-window, auto-scaled Hyprland + Quickshell profile (including the full **Atrium AUR Store**). Rebooting returns safely to TV Mode.
* **Windows Mode (4K DRM):** Guided KVM + VFIO setup for serviceable debloated Windows 11 with a matching **Atrium Windows `.exe` shell** replacing `explorer.exe` for 4K PlayReady/HDCP streaming (Netflix, Disney+, Prime), offloaded on single-GPU systems when returning to games.

---

## 8. Engineering Policy & "Polish & Motion" Standards

These rules are **merge-blocking** across `atrium-compositor`, `atrium-shell`, and `atrium-tvd`:

1. **Interruptible Spring Physics Everywhere:** All focus-ring glides, hero crossfades, overlay reveals, and Home ↔ Store transitions must use velocity-preserving springs. Rapid D-pad input must smoothly retarget mid-flight—never snap or reset to `0`.
2. **Zero Hot-Path Layout Reflow:** Never animate `width` or `height` in render loops. Animate strictly compositor-cheap properties (`opacity`, `BoxShadow`, transforms/offsets, color tints) to guarantee locked 60/120 FPS on 15W handhelds.
3. **One Motion Owner Per Surface:** Every animated view owns a single transition state machine; never attach competing animation hooks to the same element.
4. **Standardized Motion & Sensory Tokens:**
   * *Focus Snap (`120 ms` crisp spring):* Paired with subtle synthesized Liquid Glass audio ticks and light controller haptics.
   * *Panel / Store Transition (`260 ms` damped spring):* Overlay slide, Store zoom, modal sheets.
   * *Ambient Backdrop (`350 ms` ease):* Hero-art crossfade and dynamic color extraction.
   * *Zero Blank Frames / Generic Spinners:* All async art, Flathub metadata, and IPC fetches must show a shimmer skeleton or blurred placeholder before fading in.
   * *Reduced-Motion Accessibility:* Replaces spatial slides/zooms with fast, orientation-preserving crossfades.
5. **Rust & IPC Hygiene:** Zero `.unwrap()` in `atrium-tvd` or `atrium-compositor` runtime paths; all privileged operations exposed strictly via typed `zbus` D-Bus interfaces (`org.atrium.System`, `org.atrium.UserManager`, `org.atrium.GameLauncher`, `org.atrium.Media`, `org.atrium.Hardware`) with PolicyKit/UID validation.

---

## 9. Six-Phase Implementation Plan (Agent Execution Roadmap)

An autonomous engineering agent or development team must execute Atrium TVOS V1 in **six sequential, verifiable phases**:

### Phase 1: Custom Base OS, R2 Repo & Live Installer
* **Goal:** Bootable, zero-bloat Atrium TVOS live ISO built from scratch on Arch + selective CachyOS components.
* **Deliverables:**
  * GitHub Actions CI pipeline building, GPG-signing, and publishing Atrium packages to **Cloudflare R2**.
  * Custom `archiso` recipe pulling `linux-cachyos`, `scx-scheds`, `ananicy-cpp`, `systemd-boot`, `btrfs-progs`, and GPU drivers (no CachyOS ISO base).
  * Controller-navigable `atrium-installer` (`gpui-ce`) automating Btrfs subvolumes (`@`, `@home`, `@var_games`, `@snapshots`), `systemd-boot`, and `greetd` setup.
* **Exit Criteria:** Clean UEFI install on bare metal/VM boots directly into `greetd` with zero terminal intervention.

### Phase 2: `atrium-compositor` (Smithay) & `atrium-tvd` Core
* **Goal:** Custom 10-foot Wayland compositor and headless Rust system daemon with universal controller input.
* **Deliverables:**
  * `atrium-compositor` built on `smithay` supporting DRM/KMS direct scanout, XWayland, VRR, HDR10, 4-plane layering (Content / Shell / Modal / Overlay), and built-in FSR1/NIS/Integer shaders.
  * `atrium-tvd` daemon exposing `zbus` D-Bus services for PipeWire, NetworkManager, BlueZ, power/TDP, `udev` wake-on-controller, and `InputPlumber` overlay input trapping.
* **Exit Criteria:** Fullscreen Vulkan game runs on Layer 0 at locked 60/120 FPS while a transparent Liquid Glass test overlay on Layer 3 traps controller input cleanly on both AMD and NVIDIA.

### Phase 3: Greeter, Multi-User Isolation & `AtriumShell` Core
* **Goal:** Complete console UX shell with strict profile isolation and motion policy compliance.
* **Deliverables:**
  * `AtriumShell` (`gpui-ce` fork of Hydra Neo v5.0) implementing the `DESIGN_SYSTEM.md` motion primitives (interruptible springs, shimmer skeletons, audio/haptic ticks).
  * `greetd` Greeter mode + `org.atrium.UserManager` supporting **Local**, **Hydra**, and **Decentralized Atrium ID** (blocking Steam/Epic login), 4-button PIN PAM module, and isolated `/home/<user>` + shared `/var/lib/atrium/games`.
  * Home Screen, "Fake App" Store view (Hydra Games + **Flathub API v2** via `libflatpak` + **Atrium Essentials**), two-column Settings, and the detached Liquid Glass right sidebar overlay.
* **Exit Criteria:** Two profiles on one console maintain completely separate saves, Flatpak app data, and store logins while navigating Home, Store, and Settings at 60 FPS.

### Phase 4: Storefronts, Upscaling Stack & Guided EAC Linux v2
* **Goal:** Frictionless Steam/Epic purchasing, hardware-aware upscaling, Anti-Cheat Safe Mode, and one-click EACv2.
* **Deliverables:**
  * `steam -silent` / `-gamepadui` integration + per-user **Tauri (WebKitGTK)** Epic Checkout (with NVIDIA DMABUF guards, stick-to-mouse CAPTCHA, and phone QR escape hatch).
  * `atrium-tvd` game launcher wiring `proton-cachyos` (DLSS, FSR 4/3.1, XeSS/XeFG, user-imported ANR slot), `RADV_FORCE_VRS`, and automatic Anti-Cheat Safe Mode (`proton-cachyos-slr` + zero DLL injection + spatial scaling).
  * Guided EAC Linux v2 wizard (`eac-status` pre-check, BIOS jump, `eac-setup` provisioning) and `BootNext` auto-switch into `linux-cachyos-eac` on game launch.
* **Exit Criteria:** Launching a single-player title applies OptiScaler/XeSS/FSR4 automatically; launching an EAC title locks into Safe Mode and seamlessly reboots via `BootNext` into EAC Mode.

### Phase 5: AIO Media Hub, Couch AI & Decentralized Social
* **Goal:** Complete living-room media, local voice assistant, and zero-server social features.
* **Deliverables:**
  * Jellyfin (auto VA-API/QSV/NVENC) + Moonfin/Moonbase + daily-cached legal M3U IPTV (`Free-TV/IPTV` + filtered `iptv-org`) + opt-in rootless localhost Podman `HolyArrs`, all throttled inside `atrium-media.slice` during gameplay.
  * Debloated Hermes + PrismML `llama.cpp` running **Ternary Bonsai 2** (4B PQ2_0-MTP / 2B PQ2_0 + `Q8_0` `mmproj`, capped Q8 KV cache, `BONSAI_THINKING=0`, auto-VRAM offload on game launch).
  * `nostr-sdk` (`NIP-17` E2EE offline DMs, profiles, presence) + `iroh` 1.0 Opus P2P party voice with relay failover.
* **Exit Criteria:** Live TV and VOD play smoothly with hardware decode, throttle immediately when a game launches, Hermes responds to hold-to-talk commands and unloads VRAM on launch, and two consoles connect over P2P voice.

### Phase 6: Hardware Interop, Onboarding & One-Click Modes
* **Goal:** Final hardware polish, modular onboarding, and one-click Desktop/Windows extensions.
* **Deliverables:**
  * Plug-and-flash ESP32 **Atrium Bridge** (`espflash` + static GitHub firmware manifest) and native Rust `TvControlBackend` (Samsung Tizen, LG webOS, Roku ECP, Android TV/Bravia, DDC/CI).
  * Modular first-boot Onboarding Wizard with *"Use Recommended Defaults"* fast path and *Settings → Extensions* post-install toggles.
  * One-click **Desktop Mode** (`atrium-desktop` one-shot `greetd` switch + Atrium AUR Store) and guided **Windows Mode** (Win11 KVM/VFIO + matching `.exe` shell).
* **Exit Criteria:** End-to-end QA pass across AMD handheld, NVIDIA desktop, and 4K living-room TV verifying zero-terminal setup, wake-on-controller, and all one-click mode switches.