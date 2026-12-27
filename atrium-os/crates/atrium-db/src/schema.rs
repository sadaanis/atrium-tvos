//! Atomic SQLite schema migrations for `atrium.db`.

use rusqlite::{Connection, TransactionBehavior};

use crate::error::DbError;

/// Latest schema version bundled in this build.
pub const LATEST_SCHEMA_VERSION: u32 = 3;

const MIGRATION_V1: &str = r#"
CREATE TABLE IF NOT EXISTS games (
    id              TEXT PRIMARY KEY,
    source          TEXT NOT NULL,
    external_id     TEXT NOT NULL,
    title           TEXT NOT NULL,
    install_path    TEXT,
    executable      TEXT,
    prefix_path     TEXT,
    playtime_secs   INTEGER NOT NULL DEFAULT 0,
    last_played     INTEGER,
    is_favorite     INTEGER NOT NULL DEFAULT 0,
    proton_version  TEXT,
    umu_game_id     TEXT
);
CREATE INDEX IF NOT EXISTS idx_games_source_ext ON games(source, external_id);

CREATE TABLE IF NOT EXISTS metadata_cache (
    game_key        TEXT PRIMARY KEY,
    json_blob       TEXT NOT NULL,
    protondb_tier   TEXT,
    fetched_at      INTEGER NOT NULL,
    ttl_secs        INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS custom_artwork (
    game_key        TEXT PRIMARY KEY,
    cover_path      TEXT,
    hero_path       TEXT,
    logo_path       TEXT,
    icon_path       TEXT
);

CREATE TABLE IF NOT EXISTS download_sources (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    url             TEXT NOT NULL UNIQUE,
    enabled         INTEGER NOT NULL DEFAULT 1,
    status          TEXT NOT NULL DEFAULT 'idle',
    entry_count     INTEGER NOT NULL DEFAULT 0,
    last_synced     INTEGER
);

CREATE TABLE IF NOT EXISTS download_source_entries (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id        TEXT NOT NULL REFERENCES download_sources(id) ON DELETE CASCADE,
    normalized_title TEXT NOT NULL,
    raw_title        TEXT NOT NULL,
    file_size        TEXT,
    upload_date      TEXT,
    uris_json        TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_dse_norm_title ON download_source_entries(normalized_title);
CREATE INDEX IF NOT EXISTS idx_dse_source ON download_source_entries(source_id);

CREATE TABLE IF NOT EXISTS download_queue (
    id              TEXT PRIMARY KEY,
    game_key        TEXT NOT NULL,
    title           TEXT NOT NULL,
    protocol        TEXT NOT NULL,
    status          TEXT NOT NULL,
    bytes_done      INTEGER NOT NULL DEFAULT 0,
    bytes_total     INTEGER NOT NULL DEFAULT 0,
    target_dir      TEXT NOT NULL,
    state_json      TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS collections (
    id              TEXT PRIMARY KEY,
    name            TEXT NOT NULL UNIQUE,
    created_at      INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS collection_items (
    collection_id   TEXT NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    game_id         TEXT NOT NULL REFERENCES games(id) ON DELETE CASCADE,
    added_at        INTEGER NOT NULL,
    PRIMARY KEY (collection_id, game_id)
);

CREATE TABLE IF NOT EXISTS achievements (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    game_key        TEXT NOT NULL,
    platform        TEXT NOT NULL,
    achievement_id  TEXT NOT NULL,
    title           TEXT NOT NULL,
    description     TEXT NOT NULL DEFAULT '',
    unlocked        INTEGER NOT NULL DEFAULT 0,
    unlocked_at     INTEGER,
    icon_url        TEXT,
    UNIQUE (game_key, platform, achievement_id)
);
CREATE INDEX IF NOT EXISTS idx_achievements_game ON achievements(game_key);

CREATE TABLE IF NOT EXISTS souvenirs (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    game_key        TEXT NOT NULL,
    achievement_id  TEXT,
    title           TEXT NOT NULL,
    image_path      TEXT NOT NULL,
    captured_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_souvenirs_game ON souvenirs(game_key);
"#;

const MIGRATION_V2: &str = r#"
CREATE TABLE IF NOT EXISTS game_settings (
    game_key        TEXT PRIMARY KEY,
    proton_version  TEXT,
    umu_game_id     TEXT,
    use_gamemode    INTEGER NOT NULL DEFAULT 1,
    use_mangohud    INTEGER NOT NULL DEFAULT 0,
    use_gamescope   INTEGER NOT NULL DEFAULT 0,
    gamescope_w     INTEGER NOT NULL DEFAULT 1920,
    gamescope_h     INTEGER NOT NULL DEFAULT 1080,
    gamescope_hz    INTEGER NOT NULL DEFAULT 60,
    gamescope_hdr   INTEGER NOT NULL DEFAULT 0,
    upscaling_mode  TEXT NOT NULL DEFAULT 'auto',
    safe_mode       INTEGER NOT NULL DEFAULT 0,
    launch_args     TEXT NOT NULL DEFAULT ''
);
"#;

const MIGRATION_V3: &str = r#"
CREATE TABLE IF NOT EXISTS rom_entries (
    id              TEXT PRIMARY KEY,
    system          TEXT NOT NULL,
    emulator_id     TEXT NOT NULL,
    title           TEXT NOT NULL,
    matched_title   TEXT,
    region          TEXT,
    discs_json      TEXT NOT NULL DEFAULT '[]',
    active_disc_idx INTEGER NOT NULL DEFAULT 0,
    box_art_url     TEXT,
    ps2_memcard     TEXT,
    launchbox_id    TEXT
);
CREATE INDEX IF NOT EXISTS idx_rom_entries_system ON rom_entries(system);

CREATE TABLE IF NOT EXISTS recomp_installs (
    slug            TEXT PRIMARY KEY,
    name            TEXT NOT NULL,
    platform        TEXT NOT NULL,
    version         TEXT,
    binary_path     TEXT,
    rom_asset_path  TEXT,
    verified        INTEGER NOT NULL DEFAULT 0,
    installed_at    INTEGER NOT NULL DEFAULT 0
);
"#;

/// Applies pending schema migrations atomically and returns the resulting schema version.
pub fn migrate(conn: &mut Connection, now_unix: i64) -> Result<u32, DbError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version     INTEGER PRIMARY KEY,
            applied_at  INTEGER NOT NULL
        );",
    )?;

    let current: u32 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    if current < 1 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(MIGRATION_V1)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![1u32, now_unix],
        )?;
        tx.commit()?;
    }

    if current < 2 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(MIGRATION_V2)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![2u32, now_unix],
        )?;
        tx.commit()?;
    }

    if current < 3 {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(MIGRATION_V3)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![3u32, now_unix],
        )?;
        tx.commit()?;
    }

    let applied: u32 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;
    Ok(applied)
}
