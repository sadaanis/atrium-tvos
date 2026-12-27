//! `org.atrium.Achievements` — Unified achievement syncing across Steam, Epic,
//! RetroAchievements, RPCS3, and shadPS4, plus Souvenir screencopy and save/playtime stats.

pub mod epic;
pub mod retro;
pub mod rpcs3;
pub mod saves_playtime;
pub mod shadps4;
pub mod souvenirs;
pub mod steam;

use std::sync::{Arc, Mutex};

use atrium_db::{AchievementRecord, AtriumDb};
use serde::Serialize;
use zbus::object_server::SignalEmitter;
use zbus::{fdo, interface};

use saves_playtime::ActivePlaySession;

#[derive(Debug, Serialize)]
struct SyncSummaryPayload {
    synced_count: usize,
    newly_unlocked_count: usize,
    platforms: Vec<String>,
}

#[derive(Debug, Serialize)]
struct UnlockSignalPayload {
    game_key: String,
    platform: String,
    achievement_id: String,
    title: String,
    description: String,
    souvenir_path: Option<String>,
}

/// D-Bus service implementing `org.atrium.Achievements`.
pub struct AchievementsService {
    db: Option<AtriumDb>,
    active_session: Arc<Mutex<Option<ActivePlaySession>>>,
}

impl AchievementsService {
    #[must_use]
    pub fn new(db: Option<AtriumDb>) -> Self {
        Self {
            db,
            active_session: Arc::new(Mutex::new(None)),
        }
    }

    fn persist_records(&self, records: &[AchievementRecord]) -> (usize, usize) {
        let Some(db) = &self.db else {
            return (0, 0);
        };
        let mut synced = 0usize;
        let mut unlocked_n = 0usize;
        for rec in records {
            if db.upsert_achievement(rec).is_ok() {
                synced += 1;
                if rec.unlocked {
                    unlocked_n += 1;
                }
            }
        }
        (synced, unlocked_n)
    }
}

#[interface(name = "org.atrium.Achievements")]
impl AchievementsService {
    /// Syncs achievements across Steam, Epic, RetroAchievements, RPCS3, and shadPS4.
    async fn sync_all_json(&self) -> String {
        let mut all = Vec::new();
        let mut platforms = Vec::new();

        let steam_rows = steam::sync_steam_achievements().await;
        if !steam_rows.is_empty() {
            platforms.push("steam".to_string());
            all.extend(steam_rows);
        }
        let epic_rows = tokio::task::spawn_blocking(epic::sync_epic_achievements)
            .await
            .unwrap_or_default();
        if !epic_rows.is_empty() {
            platforms.push("epic".to_string());
            all.extend(epic_rows);
        }
        let retro_rows = retro::sync_retro_achievements().await;
        if !retro_rows.is_empty() {
            platforms.push("retroachievements".to_string());
            all.extend(retro_rows);
        }
        let rpcs3_rows = tokio::task::spawn_blocking(rpcs3::sync_rpcs3_trophies)
            .await
            .unwrap_or_default();
        if !rpcs3_rows.is_empty() {
            platforms.push("rpcs3".to_string());
            all.extend(rpcs3_rows);
        }
        let ps4_rows = tokio::task::spawn_blocking(shadps4::sync_shadps4_trophies)
            .await
            .unwrap_or_default();
        if !ps4_rows.is_empty() {
            platforms.push("shadps4".to_string());
            all.extend(ps4_rows);
        }

        let (synced_count, newly_unlocked_count) = self.persist_records(&all);
        let summary = SyncSummaryPayload {
            synced_count,
            newly_unlocked_count,
            platforms,
        };
        serde_json::to_string(&summary).unwrap_or_else(|_| "{}".to_string())
    }

    /// Returns per-game/platform aggregated achievement counts as JSON.
    fn list_summaries_json(&self) -> String {
        let rows = self
            .db
            .as_ref()
            .and_then(|db| db.summarize_achievements_by_game().ok())
            .unwrap_or_default();
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
    }

    /// Lists achievements for a specific `game_key` as JSON.
    fn list_for_game_json(&self, game_key: &str) -> String {
        let rows = self
            .db
            .as_ref()
            .and_then(|db| db.list_achievements_for_game(game_key).ok())
            .unwrap_or_default();
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
    }

    /// Lists all achievements across platforms (or filtered by `platform_filter`).
    fn list_all_json(&self, platform_filter: &str) -> String {
        let filter = (!platform_filter.trim().is_empty()).then_some(platform_filter);
        let rows = self
            .db
            .as_ref()
            .and_then(|db| db.list_all_achievements(filter).ok())
            .unwrap_or_default();
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
    }

    /// Returns masked RetroAchievements configuration status as JSON.
    fn get_retro_config_json(&self) -> String {
        serde_json::to_string(&retro::get_retro_config_status())
            .unwrap_or_else(|_| "{}".to_string())
    }

    /// Saves RetroAchievements credentials (`0600`) and returns updated masked status JSON.
    fn set_retro_config(&self, username: &str, api_key: &str) -> fdo::Result<String> {
        let st = retro::save_retro_creds(username, api_key).map_err(fdo::Error::InvalidArgs)?;
        serde_json::to_string(&st).map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    /// Marks an achievement unlocked, captures a real `grim` Souvenir PNG, and emits
    /// `AchievementUnlocked` over D-Bus.
    async fn trigger_unlock_souvenir_json(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        game_key: &str,
        platform: &str,
        achievement_id: &str,
        title: &str,
        description: &str,
    ) -> fdo::Result<String> {
        let now = atrium_db::now_unix_secs();
        let rec = AchievementRecord {
            game_key: game_key.to_string(),
            platform: platform.to_string(),
            achievement_id: achievement_id.to_string(),
            title: title.to_string(),
            description: description.to_string(),
            unlocked: true,
            unlocked_at: Some(now),
            icon_url: None,
        };
        if let Some(db) = &self.db {
            db.upsert_achievement(&rec)
                .map_err(|e| fdo::Error::Failed(format!("db error: {e}")))?;
        }

        let db_cl = self.db.clone();
        let gk = game_key.to_string();
        let aid = achievement_id.to_string();
        let tit = title.to_string();
        let souvenir_path = tokio::task::spawn_blocking(move || {
            souvenirs::capture_souvenir(db_cl.as_ref(), &gk, Some(&aid), &tit)
                .ok()
                .map(|s| s.image_path)
        })
        .await
        .ok()
        .flatten();

        let payload = UnlockSignalPayload {
            game_key: game_key.to_string(),
            platform: platform.to_string(),
            achievement_id: achievement_id.to_string(),
            title: title.to_string(),
            description: description.to_string(),
            souvenir_path,
        };
        let json = serde_json::to_string(&payload)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))?;
        let _ = Self::achievement_unlocked(&emitter, &json).await;
        Ok(json)
    }

    /// Captures a manual Souvenir screenshot via `grim`.
    async fn capture_souvenir_json(&self, game_key: &str, title: &str) -> fdo::Result<String> {
        let db_cl = self.db.clone();
        let gk = game_key.to_string();
        let tit = title.to_string();
        let res = tokio::task::spawn_blocking(move || {
            souvenirs::capture_souvenir(db_cl.as_ref(), &gk, None, &tit)
        })
        .await
        .map_err(|e| fdo::Error::Failed(format!("capture task error: {e}")))?
        .map_err(fdo::Error::Failed)?;
        serde_json::to_string(&res).map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    /// Lists captured Souvenirs (all if `game_key` is empty).
    fn list_souvenirs_json(&self, game_key: &str) -> String {
        let rows = self
            .db
            .as_ref()
            .and_then(|db| {
                if game_key.trim().is_empty() {
                    db.list_all_souvenirs(60).ok()
                } else {
                    db.list_souvenirs_for_game(game_key).ok()
                }
            })
            .unwrap_or_default();
        serde_json::to_string(&rows).unwrap_or_else(|_| "[]".to_string())
    }

    /// Deletes a Souvenir row by ID.
    fn delete_souvenir(&self, id: i64) -> fdo::Result<()> {
        if let Some(db) = &self.db {
            let existing = db.list_all_souvenirs(200).unwrap_or_default();
            if let Some(found) = existing.into_iter().find(|s| s.id == Some(id)) {
                let _ = std::fs::remove_file(&found.image_path);
            }
            db.delete_souvenir(id)
                .map_err(|e| fdo::Error::Failed(format!("delete failed: {e}")))?;
        }
        Ok(())
    }

    /// Returns modular save-file stats and tracked playtime for a game as JSON.
    async fn get_save_stats_json(
        &self,
        game_key: &str,
        install_path: &str,
        prefix_path: &str,
    ) -> String {
        let db_cl = self.db.clone();
        let gk = game_key.to_string();
        let ip = install_path.to_string();
        let pp = prefix_path.to_string();
        let rep = tokio::task::spawn_blocking(move || {
            saves_playtime::inspect_game_saves(db_cl.as_ref(), &gk, &ip, &pp)
        })
        .await
        .ok();
        rep.and_then(|r| serde_json::to_string(&r).ok())
            .unwrap_or_else(|| "{}".to_string())
    }

    /// Increments playtime for `game_key` by `delta_secs` and returns updated total seconds.
    fn record_playtime_session(
        &self,
        game_key: &str,
        title: &str,
        source: &str,
        delta_secs: i64,
    ) -> fdo::Result<i64> {
        let Some(db) = &self.db else {
            return Err(fdo::Error::Failed("atrium-db unavailable".to_string()));
        };
        let ext = game_key.split_once(':').map_or(game_key, |(_, r)| r);
        let now = atrium_db::now_unix_secs();
        db.record_playtime_delta(game_key, title, source, ext, delta_secs, now)
            .map_err(|e| fdo::Error::Failed(format!("db error: {e}")))
    }

    /// Starts tracking an active game session PID for automatic playtime flushing on exit.
    fn start_play_session(
        &self,
        game_key: &str,
        title: &str,
        source: &str,
        pid: u32,
    ) -> fdo::Result<()> {
        let sess = ActivePlaySession {
            game_key: game_key.to_string(),
            title: title.to_string(),
            source: source.to_string(),
            pid,
            started_unix: atrium_db::now_unix_secs(),
        };
        if let Ok(mut guard) = self.active_session.lock() {
            *guard = Some(sess.clone());
        }
        saves_playtime::spawn_session_monitor(self.db.clone(), self.active_session.clone(), sess);
        Ok(())
    }

    /// Ends the currently tracked play session immediately and flushes elapsed playtime.
    fn end_play_session(&self) -> fdo::Result<i64> {
        let taken = self.active_session.lock().ok().and_then(|mut g| g.take());
        let Some(s) = taken else {
            return Ok(0);
        };
        let now = atrium_db::now_unix_secs();
        let delta = (now - s.started_unix).max(0);
        if let Some(db) = &self.db {
            let ext = s
                .game_key
                .split_once(':')
                .map_or(s.game_key.as_str(), |(_, r)| r);
            return db
                .record_playtime_delta(&s.game_key, &s.title, &s.source, ext, delta, now)
                .map_err(|e| fdo::Error::Failed(format!("db error: {e}")));
        }
        Ok(delta)
    }

    /// Emitted whenever an achievement unlocks (with optional Souvenir screenshot path).
    #[zbus(signal)]
    async fn achievement_unlocked(
        emitter: &SignalEmitter<'_>,
        payload_json: &str,
    ) -> zbus::Result<()>;
}
