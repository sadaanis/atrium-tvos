//! Crash-safe SQLite (`WAL` + `synchronous = FULL` + `foreign_keys = ON`) local store for
//! Atrium TVOS (`$XDG_DATA_HOME/atrium/atrium.db`).
//!
//! Includes atomic schema migrations and automatic quarantine/recovery if a power cut leaves a
//! corrupted database header or partial WAL/SHM journal.

pub mod error;
pub mod models;
pub mod schema;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};

pub use error::DbError;
pub use models::{
    AchievementRecord, CollectionRecord, CustomArtworkRecord, DbOpenReport, DownloadQueueRecord,
    DownloadSourceEntryRecord, DownloadSourceRecord, GameAchievementSummary, GameRecord,
    GameSettingsRecord, MetadataCacheEntry, RecompInstallRecord, RomEntryRecord, SouvenirRecord,
};
pub use schema::LATEST_SCHEMA_VERSION;

/// Returns current Unix timestamp in seconds (clamped to `0` on pre-epoch clocks).
#[must_use]
pub fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Resolves the canonical path `$XDG_DATA_HOME/atrium/atrium.db` (fallback
/// `$HOME/.local/share/atrium/atrium.db`).
pub fn default_db_path() -> Result<PathBuf, DbError> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return Ok(PathBuf::from(xdg).join("atrium").join("atrium.db"));
    }
    if let Some(home) = std::env::var_os("HOME")
        && !home.is_empty()
    {
        return Ok(PathBuf::from(home)
            .join(".local/share/atrium")
            .join("atrium.db"));
    }
    Err(DbError::MissingDataDir)
}

/// Thread-safe handle to Atrium TVOS's crash-safe SQLite database.
#[derive(Clone)]
pub struct AtriumDb {
    path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl std::fmt::Debug for AtriumDb {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AtriumDb")
            .field("path", &self.path)
            .finish()
    }
}

impl AtriumDb {
    /// Opens the default database at `$XDG_DATA_HOME/atrium/atrium.db`.
    pub fn open_default() -> Result<(Self, DbOpenReport), DbError> {
        let path = default_db_path()?;
        Self::open(path)
    }

    /// Opens (or creates) `atrium.db` at `path`, applying WAL + FULL sync + foreign keys +
    /// atomic schema migrations. Automatically quarantines and rebuilds if corruption is detected.
    pub fn open(path: impl AsRef<Path>) -> Result<(Self, DbOpenReport), DbError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| DbError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }

        match try_open_and_migrate(&path) {
            Ok((conn, report)) => Ok((
                Self {
                    path,
                    conn: Arc::new(Mutex::new(conn)),
                },
                report,
            )),
            Err(err) if err.is_corruption_or_not_a_db() => {
                let quarantine_base = quarantine_corrupt_files(&path)?;
                tracing::warn!(
                    path = %path.display(),
                    quarantined = %quarantine_base.display(),
                    error = %err,
                    "recovered atrium.db by quarantining corrupted database/journal files"
                );
                let (conn, mut report) = try_open_and_migrate(&path)?;
                report.recovered_from_corruption = true;
                report.quarantined_path = Some(quarantine_base);
                Ok((
                    Self {
                        path,
                        conn: Arc::new(Mutex::new(conn)),
                    },
                    report,
                ))
            }
            Err(err) => Err(err),
        }
    }

    /// Returns the filesystem path backing this database handle.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Runs SQLite `PRAGMA quick_check(1)` and returns `true` if the database reports `"ok"`.
    pub fn integrity_check(&self) -> Result<bool, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let res: String = conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0))?;
        Ok(res.eq_ignore_ascii_case("ok"))
    }

    /// Inserts or updates a row in `games`.
    pub fn upsert_game(&self, game: &GameRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO games (
                id, source, external_id, title, install_path, executable, prefix_path,
                playtime_secs, last_played, is_favorite, proton_version, umu_game_id
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                source = excluded.source,
                external_id = excluded.external_id,
                title = excluded.title,
                install_path = COALESCE(excluded.install_path, games.install_path),
                executable = COALESCE(excluded.executable, games.executable),
                prefix_path = COALESCE(excluded.prefix_path, games.prefix_path),
                playtime_secs = MAX(games.playtime_secs, excluded.playtime_secs),
                last_played = COALESCE(excluded.last_played, games.last_played),
                is_favorite = excluded.is_favorite,
                proton_version = COALESCE(excluded.proton_version, games.proton_version),
                umu_game_id = COALESCE(excluded.umu_game_id, games.umu_game_id)",
            params![
                game.id,
                game.source,
                game.external_id,
                game.title,
                game.install_path,
                game.executable,
                game.prefix_path,
                game.playtime_secs,
                game.last_played,
                i64::from(game.is_favorite),
                game.proton_version,
                game.umu_game_id,
            ],
        )?;
        Ok(())
    }

    /// Fetches a single game row by primary key.
    pub fn get_game(&self, id: &str) -> Result<Option<GameRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT id, source, external_id, title, install_path, executable, prefix_path,
                        playtime_secs, last_played, is_favorite, proton_version, umu_game_id
                 FROM games WHERE id = ?1",
                params![id],
                row_to_game,
            )
            .optional()?;
        Ok(row)
    }

    /// Lists all persisted games ordered by title.
    pub fn list_games(&self) -> Result<Vec<GameRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, source, external_id, title, install_path, executable, prefix_path,
                    playtime_secs, last_played, is_favorite, proton_version, umu_game_id
             FROM games ORDER BY title COLLATE NOCASE ASC",
        )?;
        let rows = stmt
            .query_map([], row_to_game)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Deletes a game row by primary key.
    pub fn delete_game(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM games WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Inserts or updates a grouped ROM / Classic console title.
    pub fn upsert_rom_entry(&self, rec: &RomEntryRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO rom_entries (
                id, system, emulator_id, title, matched_title, region, discs_json,
                active_disc_idx, box_art_url, ps2_memcard, launchbox_id
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                system = excluded.system,
                emulator_id = excluded.emulator_id,
                title = excluded.title,
                matched_title = COALESCE(excluded.matched_title, rom_entries.matched_title),
                region = COALESCE(excluded.region, rom_entries.region),
                discs_json = excluded.discs_json,
                active_disc_idx = excluded.active_disc_idx,
                box_art_url = COALESCE(excluded.box_art_url, rom_entries.box_art_url),
                ps2_memcard = COALESCE(excluded.ps2_memcard, rom_entries.ps2_memcard),
                launchbox_id = COALESCE(excluded.launchbox_id, rom_entries.launchbox_id)",
            params![
                rec.id,
                rec.system,
                rec.emulator_id,
                rec.title,
                rec.matched_title,
                rec.region,
                rec.discs_json,
                i64::from(rec.active_disc_idx),
                rec.box_art_url,
                rec.ps2_memcard,
                rec.launchbox_id,
            ],
        )?;
        Ok(())
    }

    /// Lists all persisted ROM entries ordered by system and title.
    pub fn list_rom_entries(&self) -> Result<Vec<RomEntryRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, system, emulator_id, title, matched_title, region, discs_json,
                    active_disc_idx, box_art_url, ps2_memcard, launchbox_id
             FROM rom_entries ORDER BY system ASC, title COLLATE NOCASE ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(RomEntryRecord {
                    id: r.get(0)?,
                    system: r.get(1)?,
                    emulator_id: r.get(2)?,
                    title: r.get(3)?,
                    matched_title: r.get(4)?,
                    region: r.get(5)?,
                    discs_json: r.get(6)?,
                    active_disc_idx: u32::try_from(r.get::<_, i64>(7)?.max(0)).unwrap_or(0),
                    box_art_url: r.get(8)?,
                    ps2_memcard: r.get(9)?,
                    launchbox_id: r.get(10)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Fetches a single ROM entry by primary key.
    pub fn get_rom_entry(&self, id: &str) -> Result<Option<RomEntryRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT id, system, emulator_id, title, matched_title, region, discs_json,
                        active_disc_idx, box_art_url, ps2_memcard, launchbox_id
                 FROM rom_entries WHERE id = ?1",
                params![id],
                |r| {
                    Ok(RomEntryRecord {
                        id: r.get(0)?,
                        system: r.get(1)?,
                        emulator_id: r.get(2)?,
                        title: r.get(3)?,
                        matched_title: r.get(4)?,
                        region: r.get(5)?,
                        discs_json: r.get(6)?,
                        active_disc_idx: u32::try_from(r.get::<_, i64>(7)?.max(0)).unwrap_or(0),
                        box_art_url: r.get(8)?,
                        ps2_memcard: r.get(9)?,
                        launchbox_id: r.get(10)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn update_rom_match(
        &self,
        id: &str,
        matched_title: &str,
        box_art_url: Option<&str>,
        launchbox_id: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE rom_entries SET matched_title = ?2, box_art_url = COALESCE(?3, box_art_url), launchbox_id = COALESCE(?4, launchbox_id) WHERE id = ?1",
            params![id, matched_title, box_art_url, launchbox_id],
        )?;
        Ok(())
    }

    pub fn update_rom_active_disc(&self, id: &str, disc_idx: u32) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE rom_entries SET active_disc_idx = ?2 WHERE id = ?1",
            params![id, i64::from(disc_idx)],
        )?;
        Ok(())
    }

    pub fn update_rom_ps2_memcard(
        &self,
        id: &str,
        memcard_path: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE rom_entries SET ps2_memcard = ?2 WHERE id = ?1",
            params![id, memcard_path],
        )?;
        Ok(())
    }

    pub fn delete_rom_entry(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM rom_entries WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Inserts or updates a native PC recompilation install record.
    pub fn upsert_recomp_install(&self, rec: &RecompInstallRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO recomp_installs (
                slug, name, platform, version, binary_path, rom_asset_path, verified, installed_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(slug) DO UPDATE SET
                name = excluded.name,
                platform = excluded.platform,
                version = COALESCE(excluded.version, recomp_installs.version),
                binary_path = COALESCE(excluded.binary_path, recomp_installs.binary_path),
                rom_asset_path = COALESCE(excluded.rom_asset_path, recomp_installs.rom_asset_path),
                verified = excluded.verified,
                installed_at = excluded.installed_at",
            params![
                rec.slug,
                rec.name,
                rec.platform,
                rec.version,
                rec.binary_path,
                rec.rom_asset_path,
                i64::from(rec.verified),
                rec.installed_at,
            ],
        )?;
        Ok(())
    }

    /// Lists all persisted native PC recompilation installs.
    pub fn list_recomp_installs(&self) -> Result<Vec<RecompInstallRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT slug, name, platform, version, binary_path, rom_asset_path, verified, installed_at
             FROM recomp_installs ORDER BY name COLLATE NOCASE ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(RecompInstallRecord {
                    slug: r.get(0)?,
                    name: r.get(1)?,
                    platform: r.get(2)?,
                    version: r.get(3)?,
                    binary_path: r.get(4)?,
                    rom_asset_path: r.get(5)?,
                    verified: r.get::<_, i64>(6)? != 0,
                    installed_at: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn remove_recomp_install(&self, slug: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM recomp_installs WHERE slug = ?1", params![slug])?;
        Ok(())
    }

    /// Inserts or updates per-game compatibility, Gamescope, and upscaling settings.
    pub fn upsert_game_settings(&self, rec: &GameSettingsRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO game_settings (
                game_key, proton_version, umu_game_id, use_gamemode, use_mangohud,
                use_gamescope, gamescope_w, gamescope_h, gamescope_hz, gamescope_hdr,
                upscaling_mode, safe_mode, launch_args
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
            ON CONFLICT(game_key) DO UPDATE SET
                proton_version = excluded.proton_version,
                umu_game_id = excluded.umu_game_id,
                use_gamemode = excluded.use_gamemode,
                use_mangohud = excluded.use_mangohud,
                use_gamescope = excluded.use_gamescope,
                gamescope_w = excluded.gamescope_w,
                gamescope_h = excluded.gamescope_h,
                gamescope_hz = excluded.gamescope_hz,
                gamescope_hdr = excluded.gamescope_hdr,
                upscaling_mode = excluded.upscaling_mode,
                safe_mode = excluded.safe_mode,
                launch_args = excluded.launch_args",
            params![
                rec.game_key,
                rec.proton_version,
                rec.umu_game_id,
                i64::from(rec.use_gamemode),
                i64::from(rec.use_mangohud),
                i64::from(rec.use_gamescope),
                i64::from(rec.gamescope_w),
                i64::from(rec.gamescope_h),
                i64::from(rec.gamescope_hz),
                i64::from(rec.gamescope_hdr),
                rec.upscaling_mode,
                i64::from(rec.safe_mode),
                rec.launch_args,
            ],
        )?;
        Ok(())
    }

    /// Reads persisted per-game compatibility settings, if any.
    pub fn get_game_settings(&self, game_key: &str) -> Result<Option<GameSettingsRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT game_key, proton_version, umu_game_id, use_gamemode, use_mangohud,
                        use_gamescope, gamescope_w, gamescope_h, gamescope_hz, gamescope_hdr,
                        upscaling_mode, safe_mode, launch_args
                 FROM game_settings WHERE game_key = ?1",
                params![game_key],
                |r| {
                    Ok(GameSettingsRecord {
                        game_key: r.get(0)?,
                        proton_version: r.get(1)?,
                        umu_game_id: r.get(2)?,
                        use_gamemode: r.get::<_, i64>(3)? != 0,
                        use_mangohud: r.get::<_, i64>(4)? != 0,
                        use_gamescope: r.get::<_, i64>(5)? != 0,
                        gamescope_w: u32::try_from(r.get::<_, i64>(6)?.max(0)).unwrap_or(1920),
                        gamescope_h: u32::try_from(r.get::<_, i64>(7)?.max(0)).unwrap_or(1080),
                        gamescope_hz: u32::try_from(r.get::<_, i64>(8)?.max(0)).unwrap_or(60),
                        gamescope_hdr: r.get::<_, i64>(9)? != 0,
                        upscaling_mode: r.get(10)?,
                        safe_mode: r.get::<_, i64>(11)? != 0,
                        launch_args: r.get(12)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    /// Inserts or replaces a metadata cache record.
    pub fn put_metadata_cache(&self, entry: &MetadataCacheEntry) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO metadata_cache (game_key, json_blob, protondb_tier, fetched_at, ttl_secs)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(game_key) DO UPDATE SET
                 json_blob = excluded.json_blob,
                 protondb_tier = excluded.protondb_tier,
                 fetched_at = excluded.fetched_at,
                 ttl_secs = excluded.ttl_secs",
            params![
                entry.game_key,
                entry.json_blob,
                entry.protondb_tier,
                entry.fetched_at,
                entry.ttl_secs,
            ],
        )?;
        Ok(())
    }

    /// Reads a cached metadata entry only if it has not expired relative to `now_unix`.
    pub fn get_fresh_metadata_cache(
        &self,
        game_key: &str,
        now_unix: i64,
    ) -> Result<Option<MetadataCacheEntry>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let entry = conn
            .query_row(
                "SELECT game_key, json_blob, protondb_tier, fetched_at, ttl_secs
                 FROM metadata_cache WHERE game_key = ?1",
                params![game_key],
                |r| {
                    Ok(MetadataCacheEntry {
                        game_key: r.get(0)?,
                        json_blob: r.get(1)?,
                        protondb_tier: r.get(2)?,
                        fetched_at: r.get(3)?,
                        ttl_secs: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(entry.filter(|e| e.is_fresh(now_unix)))
    }

    /// Stores custom artwork override paths for a game.
    pub fn upsert_custom_artwork(&self, art: &CustomArtworkRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO custom_artwork (game_key, cover_path, hero_path, logo_path, icon_path)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(game_key) DO UPDATE SET
                 cover_path = excluded.cover_path,
                 hero_path = excluded.hero_path,
                 logo_path = excluded.logo_path,
                 icon_path = excluded.icon_path",
            params![
                art.game_key,
                art.cover_path,
                art.hero_path,
                art.logo_path,
                art.icon_path,
            ],
        )?;
        Ok(())
    }

    /// Retrieves custom artwork overrides for a game.
    pub fn get_custom_artwork(
        &self,
        game_key: &str,
    ) -> Result<Option<CustomArtworkRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT game_key, cover_path, hero_path, logo_path, icon_path
                 FROM custom_artwork WHERE game_key = ?1",
                params![game_key],
                |r| {
                    Ok(CustomArtworkRecord {
                        game_key: r.get(0)?,
                        cover_path: r.get(1)?,
                        hero_path: r.get(2)?,
                        logo_path: r.get(3)?,
                        icon_path: r.get(4)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    /// Lists all custom artwork override records stored in `custom_artwork`.
    pub fn list_all_custom_artwork(&self) -> Result<Vec<CustomArtworkRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT game_key, cover_path, hero_path, logo_path, icon_path
             FROM custom_artwork ORDER BY game_key ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CustomArtworkRecord {
                    game_key: r.get(0)?,
                    cover_path: r.get(1)?,
                    hero_path: r.get(2)?,
                    logo_path: r.get(3)?,
                    icon_path: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Counts indexed download options matching `normalized_title` across enabled sources.
    pub fn count_download_options_for_title(&self, normalized_title: &str) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*)
             FROM download_source_entries e
             JOIN download_sources s ON s.id = e.source_id
             WHERE s.enabled = 1
               AND (e.normalized_title = ?1 OR e.normalized_title LIKE (?1 || ' %'))",
            params![normalized_title],
            |r| r.get(0),
        )?;
        Ok(count)
    }

    /// Lists indexed download options matching `normalized_title` across enabled sources,
    /// returning `(source_name, entry_record)`.
    pub fn list_download_options_for_title(
        &self,
        normalized_title: &str,
    ) -> Result<Vec<(String, DownloadSourceEntryRecord)>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT s.name, e.source_id, e.normalized_title, e.raw_title, e.file_size, e.upload_date, e.uris_json
             FROM download_source_entries e
             JOIN download_sources s ON s.id = e.source_id
             WHERE s.enabled = 1
               AND (e.normalized_title = ?1 OR e.normalized_title LIKE (?1 || ' %'))
             ORDER BY s.name COLLATE NOCASE ASC, e.upload_date DESC",
        )?;
        let rows = stmt
            .query_map(params![normalized_title], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    DownloadSourceEntryRecord {
                        source_id: r.get(1)?,
                        normalized_title: r.get(2)?,
                        raw_title: r.get(3)?,
                        file_size: r.get(4)?,
                        upload_date: r.get(5)?,
                        uris_json: r.get(6)?,
                    },
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Enables or disables a configured download source.
    pub fn set_download_source_enabled(
        &self,
        source_id: &str,
        enabled: bool,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE download_sources SET enabled = ?1 WHERE id = ?2",
            params![i64::from(enabled), source_id],
        )?;
        Ok(())
    }

    /// Updates a download source's sync status string (`updating`, `up_to_date`, `error`, `offline`).
    pub fn update_download_source_status(
        &self,
        source_id: &str,
        status: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "UPDATE download_sources SET status = ?1 WHERE id = ?2",
            params![status, source_id],
        )?;
        Ok(())
    }

    /// Removes all download sources and cascades removal to all indexed entries.
    pub fn clear_all_download_sources(&self) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM download_sources", [])?;
        Ok(())
    }

    /// Inserts or updates a Hydra-compatible download source.
    pub fn upsert_download_source(&self, src: &DownloadSourceRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO download_sources (id, name, url, enabled, status, entry_count, last_synced)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                 name = excluded.name,
                 url = excluded.url,
                 enabled = excluded.enabled,
                 status = excluded.status,
                 entry_count = excluded.entry_count,
                 last_synced = excluded.last_synced",
            params![
                src.id,
                src.name,
                src.url,
                i64::from(src.enabled),
                src.status,
                src.entry_count,
                src.last_synced,
            ],
        )?;
        Ok(())
    }

    /// Lists all configured download sources.
    pub fn list_download_sources(&self) -> Result<Vec<DownloadSourceRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, url, enabled, status, entry_count, last_synced
             FROM download_sources ORDER BY name COLLATE NOCASE ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let enabled: i64 = r.get(3)?;
                Ok(DownloadSourceRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    url: r.get(2)?,
                    enabled: enabled != 0,
                    status: r.get(4)?,
                    entry_count: r.get(5)?,
                    last_synced: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Deletes a download source and cascades deletion to all its entries.
    pub fn delete_download_source(&self, source_id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "DELETE FROM download_sources WHERE id = ?1",
            params![source_id],
        )?;
        Ok(())
    }

    /// Atomically replaces all indexed entries for a download source.
    pub fn replace_source_entries(
        &self,
        source_id: &str,
        entries: &[DownloadSourceEntryRecord],
        synced_at: i64,
    ) -> Result<(), DbError> {
        let mut conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM download_source_entries WHERE source_id = ?1",
            params![source_id],
        )?;
        for entry in entries {
            tx.execute(
                "INSERT INTO download_source_entries (
                    source_id, normalized_title, raw_title, file_size, upload_date, uris_json
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    source_id,
                    entry.normalized_title,
                    entry.raw_title,
                    entry.file_size,
                    entry.upload_date,
                    entry.uris_json,
                ],
            )?;
        }
        let count = i64::try_from(entries.len()).unwrap_or(i64::MAX);
        tx.execute(
            "UPDATE download_sources SET entry_count = ?1, last_synced = ?2, status = 'up_to_date'
             WHERE id = ?3",
            params![count, synced_at, source_id],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Counts indexed entries belonging to a source (used in cascade checks and UI badges).
    pub fn count_source_entries(&self, source_id: &str) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM download_source_entries WHERE source_id = ?1",
            params![source_id],
            |r| r.get(0),
        )?;
        Ok(count)
    }

    /// Inserts or updates a persistent download queue row.
    pub fn upsert_download_queue(&self, item: &DownloadQueueRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO download_queue (
                id, game_key, title, protocol, status, bytes_done, bytes_total, target_dir, state_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            ON CONFLICT(id) DO UPDATE SET
                game_key = excluded.game_key,
                title = excluded.title,
                protocol = excluded.protocol,
                status = excluded.status,
                bytes_done = excluded.bytes_done,
                bytes_total = excluded.bytes_total,
                target_dir = excluded.target_dir,
                state_json = excluded.state_json",
            params![
                item.id,
                item.game_key,
                item.title,
                item.protocol,
                item.status,
                item.bytes_done,
                item.bytes_total,
                item.target_dir,
                item.state_json,
            ],
        )?;
        Ok(())
    }

    /// Lists all persisted download queue rows.
    pub fn list_download_queue(&self) -> Result<Vec<DownloadQueueRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, game_key, title, protocol, status, bytes_done, bytes_total, target_dir, state_json
             FROM download_queue ORDER BY id ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(DownloadQueueRecord {
                    id: r.get(0)?,
                    game_key: r.get(1)?,
                    title: r.get(2)?,
                    protocol: r.get(3)?,
                    status: r.get(4)?,
                    bytes_done: r.get(5)?,
                    bytes_total: r.get(6)?,
                    target_dir: r.get(7)?,
                    state_json: r.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Removes a download queue item by ID.
    pub fn remove_download_queue(&self, id: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM download_queue WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Creates a new user library collection.
    pub fn create_collection(&self, col: &CollectionRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO collections (id, name, created_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name",
            params![col.id, col.name, col.created_at],
        )?;
        Ok(())
    }

    /// Adds a game to a collection (enforcing foreign keys on both IDs).
    pub fn add_to_collection(
        &self,
        collection_id: &str,
        game_id: &str,
        added_at: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT OR IGNORE INTO collection_items (collection_id, game_id, added_at)
             VALUES (?1, ?2, ?3)",
            params![collection_id, game_id, added_at],
        )?;
        Ok(())
    }

    /// Removes a game from a collection.
    pub fn remove_from_collection(
        &self,
        collection_id: &str,
        game_id: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "DELETE FROM collection_items WHERE collection_id = ?1 AND game_id = ?2",
            params![collection_id, game_id],
        )?;
        Ok(())
    }

    /// Lists all `(collection_id, game_id)` memberships.
    pub fn list_collection_memberships(&self) -> Result<Vec<(String, String)>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn
            .prepare("SELECT collection_id, game_id FROM collection_items ORDER BY added_at ASC")?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Lists all collections ordered by name.
    pub fn list_collections(&self) -> Result<Vec<CollectionRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt =
            conn.prepare("SELECT id, name, created_at FROM collections ORDER BY name ASC")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CollectionRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: r.get(2)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Inserts or updates a unified achievement record.
    pub fn upsert_achievement(&self, ach: &AchievementRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO achievements (
                game_key, platform, achievement_id, title, description, unlocked, unlocked_at, icon_url
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
            ON CONFLICT(game_key, platform, achievement_id) DO UPDATE SET
                title = excluded.title,
                description = excluded.description,
                unlocked = MAX(achievements.unlocked, excluded.unlocked),
                unlocked_at = COALESCE(achievements.unlocked_at, excluded.unlocked_at),
                icon_url = COALESCE(excluded.icon_url, achievements.icon_url)",
            params![
                ach.game_key,
                ach.platform,
                ach.achievement_id,
                ach.title,
                ach.description,
                i64::from(ach.unlocked),
                ach.unlocked_at,
                ach.icon_url,
            ],
        )?;
        Ok(())
    }

    /// Lists achievements for a specific game key.
    pub fn list_achievements_for_game(
        &self,
        game_key: &str,
    ) -> Result<Vec<AchievementRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT game_key, platform, achievement_id, title, description, unlocked, unlocked_at, icon_url
             FROM achievements WHERE game_key = ?1 ORDER BY unlocked DESC, title ASC",
        )?;
        let rows = stmt
            .query_map(params![game_key], |r| {
                let unlocked: i64 = r.get(5)?;
                Ok(AchievementRecord {
                    game_key: r.get(0)?,
                    platform: r.get(1)?,
                    achievement_id: r.get(2)?,
                    title: r.get(3)?,
                    description: r.get(4)?,
                    unlocked: unlocked != 0,
                    unlocked_at: r.get(6)?,
                    icon_url: r.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Records a captured achievement souvenir screenshot.
    pub fn insert_souvenir(&self, souvenir: &SouvenirRecord) -> Result<i64, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO souvenirs (game_key, achievement_id, title, image_path, captured_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                souvenir.game_key,
                souvenir.achievement_id,
                souvenir.title,
                souvenir.image_path,
                souvenir.captured_at,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    /// Lists captured souvenir screenshots for a game ordered newest first.
    pub fn list_souvenirs_for_game(&self, game_key: &str) -> Result<Vec<SouvenirRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, game_key, achievement_id, title, image_path, captured_at
             FROM souvenirs WHERE game_key = ?1 ORDER BY captured_at DESC",
        )?;
        let rows = stmt
            .query_map(params![game_key], |r| {
                Ok(SouvenirRecord {
                    id: Some(r.get(0)?),
                    game_key: r.get(1)?,
                    achievement_id: r.get(2)?,
                    title: r.get(3)?,
                    image_path: r.get(4)?,
                    captured_at: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Lists all achievements across platforms, optionally filtered by platform name.
    pub fn list_all_achievements(
        &self,
        platform_filter: Option<&str>,
    ) -> Result<Vec<AchievementRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let cleaned = platform_filter
            .map(|p| p.trim().to_ascii_lowercase())
            .filter(|p| !p.is_empty() && p != "all");
        let sql = if cleaned.is_some() {
            "SELECT game_key, platform, achievement_id, title, description, unlocked, unlocked_at, icon_url
             FROM achievements WHERE LOWER(platform) = ?1
             ORDER BY unlocked DESC, COALESCE(unlocked_at, 0) DESC, title ASC"
        } else {
            "SELECT game_key, platform, achievement_id, title, description, unlocked, unlocked_at, icon_url
             FROM achievements
             ORDER BY unlocked DESC, COALESCE(unlocked_at, 0) DESC, title ASC"
        };
        let mut stmt = conn.prepare(sql)?;
        let mapper = |r: &rusqlite::Row<'_>| {
            let unlocked: i64 = r.get(5)?;
            Ok(AchievementRecord {
                game_key: r.get(0)?,
                platform: r.get(1)?,
                achievement_id: r.get(2)?,
                title: r.get(3)?,
                description: r.get(4)?,
                unlocked: unlocked != 0,
                unlocked_at: r.get(6)?,
                icon_url: r.get(7)?,
            })
        };
        let rows = if let Some(ref plat) = cleaned {
            stmt.query_map(params![plat], mapper)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], mapper)?.collect::<Result<Vec<_>, _>>()?
        };
        Ok(rows)
    }

    /// Returns per-game/platform aggregated achievement counts ordered by recent unlock.
    pub fn summarize_achievements_by_game(&self) -> Result<Vec<GameAchievementSummary>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT game_key,
                    platform,
                    SUM(CASE WHEN unlocked != 0 THEN 1 ELSE 0 END) AS unlocked_count,
                    COUNT(*) AS total_count,
                    MAX(unlocked_at) AS last_unlocked_at
             FROM achievements
             GROUP BY game_key, platform
             ORDER BY COALESCE(MAX(unlocked_at), 0) DESC, game_key ASC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let unlocked_i: i64 = r.get(2)?;
                let total_i: i64 = r.get(3)?;
                Ok(GameAchievementSummary {
                    game_key: r.get(0)?,
                    platform: r.get(1)?,
                    unlocked_count: u32::try_from(unlocked_i.max(0)).unwrap_or(0),
                    total_count: u32::try_from(total_i.max(0)).unwrap_or(0),
                    last_unlocked_at: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Lists all captured souvenirs newest first, capped at `limit`.
    pub fn list_all_souvenirs(&self, limit: usize) -> Result<Vec<SouvenirRecord>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, game_key, achievement_id, title, image_path, captured_at
             FROM souvenirs ORDER BY captured_at DESC LIMIT ?1",
        )?;
        let cap = i64::try_from(limit.max(1)).unwrap_or(200);
        let rows = stmt
            .query_map(params![cap], |r| {
                Ok(SouvenirRecord {
                    id: Some(r.get(0)?),
                    game_key: r.get(1)?,
                    achievement_id: r.get(2)?,
                    title: r.get(3)?,
                    image_path: r.get(4)?,
                    captured_at: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Deletes a souvenir row by primary key ID.
    pub fn delete_souvenir(&self, id: i64) -> Result<(), DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute("DELETE FROM souvenirs WHERE id = ?1", params![id])?;
        Ok(())
    }

    /// Increments persisted playtime for a game (creating a minimal row if absent)
    /// and returns the resulting total `playtime_secs`.
    pub fn record_playtime_delta(
        &self,
        game_key: &str,
        title: &str,
        source: &str,
        external_id: &str,
        delta_secs: i64,
        now_unix: i64,
    ) -> Result<i64, DbError> {
        let delta = delta_secs.max(0);
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO games (id, source, external_id, title, playtime_secs, last_played)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                 playtime_secs = games.playtime_secs + excluded.playtime_secs,
                 last_played = MAX(COALESCE(games.last_played, 0), excluded.last_played)",
            params![game_key, source, external_id, title, delta, now_unix],
        )?;
        let total: i64 = conn.query_row(
            "SELECT playtime_secs FROM games WHERE id = ?1",
            params![game_key],
            |r| r.get(0),
        )?;
        Ok(total)
    }

    /// Returns `(playtime_secs, last_played)` for `game_key` if present in `games`.
    pub fn get_game_playtime(&self, game_key: &str) -> Result<Option<(i64, Option<i64>)>, DbError> {
        let conn = self.conn.lock().map_err(|_| DbError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT playtime_secs, last_played FROM games WHERE id = ?1",
                params![game_key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        Ok(row)
    }
}

fn row_to_game(r: &rusqlite::Row<'_>) -> rusqlite::Result<GameRecord> {
    let fav: i64 = r.get(9)?;
    Ok(GameRecord {
        id: r.get(0)?,
        source: r.get(1)?,
        external_id: r.get(2)?,
        title: r.get(3)?,
        install_path: r.get(4)?,
        executable: r.get(5)?,
        prefix_path: r.get(6)?,
        playtime_secs: r.get(7)?,
        last_played: r.get(8)?,
        is_favorite: fav != 0,
        proton_version: r.get(10)?,
        umu_game_id: r.get(11)?,
    })
}

fn try_open_and_migrate(path: &Path) -> Result<(Connection, DbOpenReport), DbError> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "PRAGMA busy_timeout = 5000;
         PRAGMA foreign_keys = ON;",
    )?;
    let journal_mode: String = conn.query_row("PRAGMA journal_mode = WAL;", [], |r| r.get(0))?;
    conn.execute_batch("PRAGMA synchronous = FULL;")?;
    let synchronous: i64 = conn.query_row("PRAGMA synchronous;", [], |r| r.get(0))?;
    let fk_raw: i64 = conn.query_row("PRAGMA foreign_keys;", [], |r| r.get(0))?;
    let quick: String = conn.query_row("PRAGMA quick_check(1);", [], |r| r.get(0))?;
    if !quick.eq_ignore_ascii_case("ok") {
        return Err(DbError::IntegrityFailed(quick));
    }
    let schema_version = schema::migrate(&mut conn, now_unix_secs())?;
    Ok((
        conn,
        DbOpenReport {
            path: path.to_path_buf(),
            journal_mode: journal_mode.to_ascii_lowercase(),
            synchronous,
            foreign_keys: fk_raw == 1,
            schema_version,
            recovered_from_corruption: false,
            quarantined_path: None,
        },
    ))
}

fn quarantine_corrupt_files(path: &Path) -> Result<PathBuf, DbError> {
    let ts = now_unix_secs();
    let base_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("atrium.db");
    let quarantine_main = path.with_file_name(format!("{base_name}.corrupt.{ts}"));
    if path.exists() {
        fs::rename(path, &quarantine_main).map_err(|source| DbError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    }
    for suffix in ["-wal", "-shm"] {
        let sidecar = path.with_file_name(format!("{base_name}{suffix}"));
        if sidecar.exists() {
            let dest = path.with_file_name(format!("{base_name}.corrupt.{ts}{suffix}"));
            let _ = fs::rename(&sidecar, dest);
        }
    }
    Ok(quarantine_main)
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn unique_temp_db(label: &str) -> PathBuf {
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let id = SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir()
            .join(format!(
                "atrium-db-test-{}-{label}-{id}",
                std::process::id()
            ))
            .join("atrium.db")
    }

    #[test]
    fn opens_in_wal_mode_with_full_sync_and_foreign_keys() {
        let path = unique_temp_db("wal");
        let (db, report) = AtriumDb::open(&path).expect("open db");
        assert_eq!(report.journal_mode, "wal");
        assert_eq!(report.synchronous, 2); // FULL
        assert!(report.foreign_keys);
        assert_eq!(report.schema_version, 3);
        assert_eq!(report.schema_version, LATEST_SCHEMA_VERSION);
        assert!(!report.recovered_from_corruption);
        assert!(db.integrity_check().expect("quick_check"));
        drop(db);

        // Idempotent reopen preserves schema version.
        let (_db2, report2) = AtriumDb::open(&path).expect("reopen db");
        assert_eq!(report2.schema_version, LATEST_SCHEMA_VERSION);
        assert!(!report2.recovered_from_corruption);

        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn recovers_automatically_from_corrupted_db_and_wal() {
        let path = unique_temp_db("corrupt");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("mkdir");
        }
        fs::write(&path, b"not a valid sqlite database header!!!").expect("write corrupt db");
        fs::write(path.with_file_name("atrium.db-wal"), b"garbage-wal").expect("write corrupt wal");

        let (db, report) = AtriumDb::open(&path).expect("recover db");
        assert!(report.recovered_from_corruption);
        let quarantined = report.quarantined_path.expect("quarantine path");
        assert!(quarantined.exists());
        assert_eq!(report.journal_mode, "wal");
        assert_eq!(report.synchronous, 2);
        assert!(db.integrity_check().expect("recovered quick_check"));

        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }

    #[test]
    fn persists_all_tables_and_enforces_cascade_and_ttl() {
        let path = unique_temp_db("crud");
        let (db, _) = AtriumDb::open(&path).expect("open db");

        let game = GameRecord {
            id: "steam:736590".into(),
            source: "steam".into(),
            external_id: "736590".into(),
            title: "Operation: Harsh Doorstop".into(),
            install_path: Some("/games/ohd".into()),
            executable: None,
            prefix_path: None,
            playtime_secs: 1200,
            last_played: Some(1_700_000_000),
            is_favorite: true,
            proton_version: Some("GE-Proton".into()),
            umu_game_id: None,
        };
        db.upsert_game(&game).expect("upsert game");
        assert_eq!(
            db.get_game("steam:736590")
                .expect("get")
                .expect("some")
                .title,
            game.title
        );

        db.put_metadata_cache(&MetadataCacheEntry {
            game_key: "steam:736590".into(),
            json_blob: r#"{"short_description":"Tactical shooter"}"#.into(),
            protondb_tier: Some("gold".into()),
            fetched_at: 1000,
            ttl_secs: 600,
        })
        .expect("put metadata");
        assert!(
            db.get_fresh_metadata_cache("steam:736590", 1200)
                .expect("fresh")
                .is_some()
        );
        assert!(
            db.get_fresh_metadata_cache("steam:736590", 1700)
                .expect("expired")
                .is_none()
        );

        db.upsert_custom_artwork(&CustomArtworkRecord {
            game_key: "steam:736590".into(),
            cover_path: Some("/art/cover.jpg".into()),
            hero_path: Some("/art/hero.jpg".into()),
            logo_path: None,
            icon_path: None,
        })
        .expect("upsert art");
        assert!(
            db.get_custom_artwork("steam:736590")
                .expect("get art")
                .is_some()
        );

        db.upsert_download_source(&DownloadSourceRecord {
            id: "src-1".into(),
            name: "Test Source".into(),
            url: "https://example.invalid/source.json".into(),
            enabled: true,
            status: "idle".into(),
            entry_count: 0,
            last_synced: None,
        })
        .expect("upsert source");
        db.replace_source_entries(
            "src-1",
            &[DownloadSourceEntryRecord {
                source_id: "src-1".into(),
                normalized_title: "operation harsh doorstop".into(),
                raw_title: "Operation: Harsh Doorstop".into(),
                file_size: Some("10 GB".into()),
                upload_date: Some("2026-11-12T00:00:00.000Z".into()),
                uris_json: r#"["https://example.invalid/file"]"#.into(),
            }],
            2000,
        )
        .expect("replace entries");
        assert_eq!(db.count_source_entries("src-1").expect("count"), 1);
        assert_eq!(
            db.count_download_options_for_title("operation harsh doorstop")
                .expect("count options"),
            1
        );
        // Prefix matching lets base game titles match versioned releases cleanly.
        db.replace_source_entries(
            "src-1",
            &[DownloadSourceEntryRecord {
                source_id: "src-1".into(),
                normalized_title: "operation harsh doorstop v1 0".into(),
                raw_title: "Operation: Harsh Doorstop v1.0".into(),
                file_size: Some("10 GB".into()),
                upload_date: Some("2026-11-12T00:00:00.000Z".into()),
                uris_json: r#"["https://example.invalid/file"]"#.into(),
            }],
            2001,
        )
        .expect("replace prefix entry");
        assert_eq!(
            db.list_download_options_for_title("operation harsh doorstop")
                .expect("list prefix options")
                .len(),
            1
        );
        db.set_download_source_enabled("src-1", false)
            .expect("disable source");
        assert_eq!(
            db.count_download_options_for_title("operation harsh doorstop")
                .expect("disabled count"),
            0
        );
        db.set_download_source_enabled("src-1", true)
            .expect("enable source");
        db.update_download_source_status("src-1", "offline")
            .expect("update status");
        assert_eq!(
            db.list_download_sources().expect("list src")[0].status,
            "offline"
        );
        assert_eq!(db.list_all_custom_artwork().expect("list all art").len(), 1);
        db.clear_all_download_sources().expect("clear sources");
        assert_eq!(db.count_source_entries("src-1").expect("cascade count"), 0);
        assert_eq!(
            db.count_download_options_for_title("operation harsh doorstop")
                .expect("count after delete"),
            0
        );

        db.upsert_download_queue(&DownloadQueueRecord {
            id: "dl-1".into(),
            game_key: "steam:736590".into(),
            title: "Operation: Harsh Doorstop".into(),
            protocol: "http".into(),
            status: "queued".into(),
            bytes_done: 0,
            bytes_total: 1000,
            target_dir: "/games".into(),
            state_json: "{}".into(),
        })
        .expect("upsert queue");
        assert_eq!(db.list_download_queue().expect("list queue").len(), 1);
        db.remove_download_queue("dl-1").expect("remove queue");

        db.create_collection(&CollectionRecord {
            id: "col-1".into(),
            name: "Favorites".into(),
            created_at: 2000,
        })
        .expect("create collection");
        db.add_to_collection("col-1", "steam:736590", 2001)
            .expect("add to collection");
        assert_eq!(db.list_collections().expect("list collections").len(), 1);

        db.upsert_achievement(&AchievementRecord {
            game_key: "steam:736590".into(),
            platform: "steam".into(),
            achievement_id: "first_win".into(),
            title: "First Victory".into(),
            description: "Win one match.".into(),
            unlocked: true,
            unlocked_at: Some(2002),
            icon_url: None,
        })
        .expect("upsert achievement");
        assert_eq!(
            db.list_achievements_for_game("steam:736590")
                .expect("list ach")
                .len(),
            1
        );

        let sid = db
            .insert_souvenir(&SouvenirRecord {
                id: None,
                game_key: "steam:736590".into(),
                achievement_id: Some("first_win".into()),
                title: "First Victory".into(),
                image_path: "/souvenirs/first.png".into(),
                captured_at: 2003,
            })
            .expect("insert souvenir");
        assert!(sid > 0);
        assert_eq!(
            db.list_souvenirs_for_game("steam:736590")
                .expect("list souvenirs")
                .len(),
            1
        );
        assert_eq!(
            db.list_all_achievements(Some("steam"))
                .expect("list steam ach")
                .len(),
            1
        );
        let summaries = db.summarize_achievements_by_game().expect("summaries");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].unlocked_count, 1);
        assert_eq!(summaries[0].total_count, 1);
        assert_eq!(db.list_all_souvenirs(10).expect("all souvenirs").len(), 1);
        db.delete_souvenir(sid).expect("delete souvenir");
        assert!(
            db.list_all_souvenirs(10)
                .expect("all souvenirs after del")
                .is_empty()
        );
        let pt1 = db
            .record_playtime_delta("steam:736590", "OHD", "steam", "736590", 300, 3000)
            .expect("delta 1");
        assert_eq!(pt1, 1500);
        let pt2 = db
            .record_playtime_delta("steam:newgame", "New Game", "steam", "999", 900, 3001)
            .expect("delta 2");
        assert_eq!(pt2, 900);
        assert_eq!(
            db.get_game_playtime("steam:newgame").expect("get playtime"),
            Some((900, Some(3001)))
        );

        let gs = GameSettingsRecord {
            game_key: "steam:736590".into(),
            proton_version: Some("Proton-CachyOS".into()),
            umu_game_id: Some("umu-736590".into()),
            use_gamemode: true,
            use_mangohud: true,
            use_gamescope: true,
            gamescope_w: 2560,
            gamescope_h: 1440,
            gamescope_hz: 120,
            gamescope_hdr: true,
            upscaling_mode: "fsr4".into(),
            safe_mode: true,
            launch_args: "-novid".into(),
        };
        db.upsert_game_settings(&gs).expect("upsert game_settings");
        assert_eq!(
            db.get_game_settings("steam:736590")
                .expect("get game_settings"),
            Some(gs)
        );
        let rom = RomEntryRecord {
            id: "ps2:shadow-of-the-colossus".into(),
            system: "ps2".into(),
            emulator_id: "pcsx2".into(),
            title: "Shadow of the Colossus".into(),
            matched_title: None,
            region: Some("USA".into()),
            discs_json: r#"[{"index":1,"label":"Disc 1","path":"/roms/sotc.iso"}]"#.into(),
            active_disc_idx: 0,
            box_art_url: None,
            ps2_memcard: None,
            launchbox_id: None,
        };
        db.upsert_rom_entry(&rom).expect("upsert rom");
        db.update_rom_match(
            &rom.id,
            "Shadow of the Colossus (USA)",
            Some("https://img.invalid/sotc.png"),
            Some("1234"),
        )
        .expect("match rom");
        db.update_rom_active_disc(&rom.id, 0).expect("disc");
        db.update_rom_ps2_memcard(&rom.id, Some("/mc/card1.ps2"))
            .expect("mc");
        assert_eq!(db.list_rom_entries().expect("list roms").len(), 1);
        assert_eq!(
            db.get_rom_entry(&rom.id)
                .expect("get rom")
                .expect("some")
                .ps2_memcard
                .as_deref(),
            Some("/mc/card1.ps2")
        );
        db.delete_rom_entry(&rom.id).expect("del rom");

        let recomp = RecompInstallRecord {
            slug: "zelda64-recomp".into(),
            name: "Zelda 64: Recompiled".into(),
            platform: "n64".into(),
            version: Some("1.2.0".into()),
            binary_path: Some("/recomps/zelda64/Zelda64Recompiled".into()),
            rom_asset_path: Some("/roms/mm.z64".into()),
            verified: true,
            installed_at: 2005,
        };
        db.upsert_recomp_install(&recomp).expect("upsert recomp");
        assert_eq!(db.list_recomp_installs().expect("list recomps").len(), 1);
        db.remove_recomp_install(&recomp.slug)
            .expect("remove recomp");

        db.delete_game("steam:736590").expect("delete game");
        assert!(
            db.get_game("steam:736590")
                .expect("get after del")
                .is_none()
        );

        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}
