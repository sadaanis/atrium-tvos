//! `atrium-tvd` — Privileged headless Rust system daemon for Atrium TVOS.

mod achievements;
mod auth;
mod compat;
mod downloads;
mod emulators;
mod flatpak;
mod hardware;
mod launcher;
mod media;
mod steam;
mod system;
mod users;
mod windows_mode;

use anyhow::{Context, Result};
use atrium_ipc::dbus::{
    BUS_TVD, PATH_ACHIEVEMENTS, PATH_COMPAT, PATH_DOWNLOADS, PATH_EMULATORS, PATH_GAME_LAUNCHER,
    PATH_HARDWARE, PATH_MEDIA, PATH_SYSTEM, PATH_USER_MANAGER,
};
use clap::Parser;
use zbus::connection;

#[derive(Debug, Parser)]
#[command(
    name = "atrium-tvd",
    version,
    about = "Atrium TVOS privileged system daemon"
)]
struct Cli {
    /// Bind to the session D-Bus instead of the system bus (for non-root development/tests).
    #[arg(long)]
    session: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();

    // Open crash-safe local SQLite store (WAL + FULL sync) off the async runtime.
    let db_handle = tokio::task::spawn_blocking(atrium_db::AtriumDb::open_default)
        .await
        .ok()
        .and_then(|res| match res {
            Ok((db, report)) => {
                tracing::info!(
                    path = %report.path.display(),
                    journal_mode = %report.journal_mode,
                    synchronous = report.synchronous,
                    foreign_keys = report.foreign_keys,
                    schema_version = report.schema_version,
                    recovered = report.recovered_from_corruption,
                    "atrium-db ready"
                );
                Some(db)
            }
            Err(err) => {
                tracing::warn!(error = %err, "continuing without atrium-db");
                None
            }
        });
    let downloads_svc = downloads::DownloadsService::new(db_handle.clone());
    let compat_svc = compat::CompatService::new(db_handle.clone());
    let emulators_svc = emulators::EmulatorsService::new(db_handle.clone());
    let achievements_svc = achievements::AchievementsService::new(db_handle.clone());
    let _db_guard = db_handle;

    let builder = if cli.session {
        connection::Builder::session().context("failed to open session D-Bus builder")?
    } else {
        connection::Builder::system().context("failed to open system D-Bus builder")?
    };

    let _conn = builder
        .name(BUS_TVD)
        .context("failed to request bus name org.atrium.Tvd")?
        .serve_at(PATH_SYSTEM, system::SystemService::new())
        .context("failed to serve org.atrium.System")?
        .serve_at(PATH_USER_MANAGER, users::UserManagerService::new())
        .context("failed to serve org.atrium.UserManager")?
        .serve_at(PATH_GAME_LAUNCHER, launcher::GameLauncherService::new())
        .context("failed to serve org.atrium.GameLauncher")?
        .serve_at(PATH_MEDIA, media::MediaService::new())
        .context("failed to serve org.atrium.Media")?
        .serve_at(PATH_HARDWARE, hardware::HardwareService::new())
        .context("failed to serve org.atrium.Hardware")?
        .serve_at(PATH_DOWNLOADS, downloads_svc)
        .context("failed to serve org.atrium.Downloads")?
        .serve_at(PATH_COMPAT, compat_svc)
        .context("failed to serve org.atrium.Compat")?
        .serve_at(PATH_EMULATORS, emulators_svc)
        .context("failed to serve org.atrium.Emulators")?
        .serve_at(PATH_ACHIEVEMENTS, achievements_svc)
        .context("failed to serve org.atrium.Achievements")?
        .build()
        .await
        .context("failed to start atrium-tvd D-Bus connection")?;

    tracing::info!(bus = BUS_TVD, session = cli.session, "atrium-tvd ready");
    tokio::signal::ctrl_c()
        .await
        .context("failed to wait for shutdown signal")?;
    tracing::info!("atrium-tvd shutting down cleanly");
    Ok(())
}
