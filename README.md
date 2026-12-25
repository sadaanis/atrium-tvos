# Atrium TVOS V1

A zero-bloat, console-grade, all-in-one (AIO) gaming and living-room media operating system built in **native Rust** (`Smithay 0.7`, `gpui-ce 0.3.0`, `zbus`, `nostr-sdk`, `iroh 1.7`) on a clean **Arch Linux + selective CachyOS** base (no base ISO or kernel forking).

See [atrium_tvos_v1_master_design_architecture_specification.md](atrium_tvos_v1_master_design_architecture_specification.md) and [docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) for the full design and motion policy.

---

## Workspace Architecture

### `atrium-os/` (9 Rust 2024 crates — `unwrap_used`, `expect_used`, `panic` denied)
| Crate | Purpose |
| :--- | :--- |
| `atrium-ipc` | Shared typed `zbus 5` D-Bus constants, errors & DTOs (Steam/Epic OS logins unrepresentable) |
| `atrium-compositor` | Custom 4-plane 10-foot Wayland compositor (`Smithay 0.7.1`, Dual-Kawase blur + FSR1/NIS/Integer shaders, nested `winit` + DRM/KMS GBM/EGL backends, `F12` Overlay trap) |
| `atrium-tvd` | Privileged system daemon (`org.atrium.{System, UserManager, GameLauncher, Media, Hardware}`): GPU probe, upscaling/Safe Mode, EACv2 `BootNext`, `atrium-media.slice`, Steam helpers, KVM/VFIO |
| `atrium-pam-pin` | Pure-Rust PAM module (`libpam_atrium_pin.so`) verifying 4-button controller PINs via `Argon2id` |
| `atrium-epic-checkout` | Per-user GTK3 + WebKitGTK 4.1 Layer 2 Epic checkout modal (NVIDIA Wayland guards, PayPal/3DS popups, QR escape hatch, post-purchase sync hook) |
| `atrium-social` | V1 decentralized social: `nostr-sdk 0.43` NIP-17 E2EE offline DMs/presence + `iroh 1.7` Opus QUIC P2P party voice (mutual-friends ACL, 8-peer cap, Hide My IP relay failover) |
| `atrium-tv-control` | Software LAN TV control (`TvControlBackend`): Samsung Tizen, LG webOS, Roku ECP, Android TV/Bravia, DDC/CI (`ddcutil`), SSDP + WoL |
| `atrium-bridge` | ESP32 Atrium Bridge USB detector, GitHub Releases `manifest.json` + SHA-256 verifier, `espflash` runner, IR NVS protocol |
| `atrium-win-shell` | Minimal Windows `.exe` shell replacing `explorer.exe` for 4K PlayReady/HDCP Windows Mode |

### `hydra-main/crates/` (Pinned Hydra Neo `v5.0.4` + `gpui-ce 0.3.0`)
| Crate | Purpose |
| :--- | :--- |
| `atrium-shell` | Single pure-Rust `gpui-ce` binary hosting `Greeter`, `Onboarding`, `Home`, "Fake App" `Store` (Games / Flathub API v2 / Atrium Essentials), two-column `Settings`, and Layer 3 `Overlay` |
| `atrium-installer` | Controller-navigable live ISO installer (Hardware Probe -> Btrfs + `systemd-boot` -> Provisioning) |

### Infrastructure
- **`archiso/`** — Clean Arch + selective CachyOS `archiso` profile + `airootfs/` configs + `build-iso.sh` (`--local-repo` / `--test-qemu`).
- **`packaging/`** — 7 `PKGBUILD`s + **GitHub-first free hosting** (`build-repo.sh --upload-gh`) + optional **Cloudflare R2 zero-overage failsafe** (`r2-guard.sh`, `r2-lifecycle.json`, `r2-worker/`).
- **`firmware/esp32-bridge/`** — ESP-IDF skeleton + static GitHub Releases `manifest.json`.
- **`.github/workflows/`** — `ci-rust.yml`, `publish-repo.yml`, `build-iso.yml`.

---

## Free Hosting & Zero-Overage Policy
- Packages and ISOs publish to **GitHub Releases** (`repo-x86_64`, `v*`) by default (\$0.00 overages).
- Any optional Cloudflare R2 mirror is strictly gated by `packaging/scripts/r2-guard.sh` (`7.5 GiB` storage ceiling, `250 MiB` single-file cap blocking ISOs, `Standard` class only, SHA-256 diffing) and `packaging/r2-worker/` (CDN edge caching + circuit-breaker `302` redirect to GitHub Releases).

---

## Quickstart (Development)

```bash
# Run all 49 core tests + strict clippy
cd atrium-os && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace

# Run AtriumShell & AtriumInstaller tests (11 tests)
cd ../hydra-main && cargo clippy -p atrium-shell -p atrium-installer --no-deps --all-targets -- -D warnings && cargo test -p atrium-shell -p atrium-installer

# Launch AtriumShell inside the nested Smithay compositor (F12 toggles Layer 3 Overlay)
../atrium-os/target/debug/atrium-compositor --nested --size 1280x720 -- \
  ./target/debug/atrium-shell

# Verify R2 zero-overage failsafe
../packaging/scripts/r2-guard.sh --self-test
```
