//! `atrium-compositor` — Purpose-built 10-foot Wayland compositor for Atrium TVOS.

mod backend;
mod ipc;
mod state;

pub use atrium_compositor::{gamescope_sandbox, pacing, planes, shaders};

use std::sync::{Arc, Mutex};

use anyhow::Result;
use clap::{Parser, ValueEnum};

use crate::backend::{drm, nested};
use crate::state::SharedControlState;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum SessionMode {
    Session,
    Greeter,
    Installer,
}

#[derive(Debug, Parser)]
#[command(
    name = "atrium-compositor",
    version,
    about = "Atrium TVOS 4-plane 10-foot Wayland compositor (Smithay 0.7)"
)]
struct Cli {
    /// Run inside a nested winit window (development and live desktop smoke testing).
    #[arg(long)]
    nested: bool,

    /// Explicitly select bare-metal/VM DRM/KMS backend.
    #[arg(long)]
    drm: bool,

    /// Logical/initial window size for nested mode (e.g. 1920x1080).
    #[arg(long, default_value = "1920x1080")]
    size: String,

    /// Optional explicit Wayland socket name (defaults to auto-selected wayland-*).
    #[arg(long)]
    socket: Option<String>,

    /// Automatically exit nested compositor after N milliseconds (useful for smoke tests).
    #[arg(long)]
    quit_after_ms: Option<u64>,

    /// Session mode (`session`, `greeter`, or `installer`).
    #[arg(long, value_enum, default_value_t = SessionMode::Session)]
    mode: SessionMode,

    /// Optional shortcut for `--mode greeter`.
    #[arg(long)]
    greeter: bool,

    /// Optional shortcut for `--mode installer`.
    #[arg(long)]
    installer: bool,

    /// Optional command to spawn inside the compositor (`-- <cmd> [args...]`).
    #[arg(last = true)]
    spawn: Vec<String>,
}

fn parse_size(raw: &str) -> (i32, i32) {
    let Some((w, h)) = raw.split_once('x') else {
        return (1920, 1080);
    };
    let width = w.parse::<i32>().unwrap_or(1920).max(320);
    let height = h.parse::<i32>().unwrap_or(1080).max(240);
    (width, height)
}

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let mode = if cli.installer {
        SessionMode::Installer
    } else if cli.greeter {
        SessionMode::Greeter
    } else {
        cli.mode
    };
    let (width, height) = parse_size(&cli.size);
    tracing::info!(
        ?mode,
        width,
        height,
        nested = cli.nested,
        "starting atrium-compositor"
    );

    let control = Arc::new(Mutex::new(SharedControlState::default()));
    ipc::spawn_ipc_server(Arc::clone(&control));

    let spawn = if cli.spawn.is_empty() {
        match mode {
            SessionMode::Installer => {
                if std::path::Path::new("/usr/bin/atrium-installer").exists() {
                    vec!["/usr/bin/atrium-installer".to_string()]
                } else {
                    vec!["atrium-installer".to_string()]
                }
            }
            SessionMode::Greeter => vec!["atrium-shell".to_string(), "--greeter".to_string()],
            SessionMode::Session => Vec::new(),
        }
    } else {
        cli.spawn
    };

    if cli.nested || (!cli.drm && std::env::var_os("WAYLAND_DISPLAY").is_some()) {
        nested::run_nested(
            control,
            nested::NestedOptions {
                width,
                height,
                spawn,
                quit_after_ms: cli.quit_after_ms,
                socket_name: cli.socket,
            },
        )
    } else {
        drm::run_drm(control, spawn)
    }
}
