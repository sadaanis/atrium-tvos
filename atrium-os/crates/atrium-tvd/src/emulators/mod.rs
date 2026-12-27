//! `org.atrium.Emulators` — Hydra Classics (7 Emulators), ROM Scanner with multi-disc
//! grouping & rematch, PS2 Memory Card Manager, shadPS4 `.pkg` installer, and Native
//! PC Recompilations service inside `atrium-tvd`.

pub mod memcards;
pub mod recomps;
pub mod registry;
pub mod roms;
pub mod shadps4_pkg;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use atrium_db::{AtriumDb, RomEntryRecord};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use zbus::{fdo, interface};

/// Live background progress state for emulator & native recomp installs.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulatorJobState {
    pub id: String,
    pub kind: String, // "emulator_install" | "recomp_install"
    pub title: String,
    pub status: String, // "downloading" | "completed" | "failed" | "cancelled"
    pub progress: f32,
    pub detail: String,
    pub error: Option<String>,
}

struct Inner {
    db: Option<AtriumDb>,
    client: reqwest::Client,
    jobs: Mutex<HashMap<String, EmulatorJobState>>,
    cancels: Mutex<HashMap<String, CancellationToken>>,
}

impl Inner {
    fn set_job(&self, job: EmulatorJobState) {
        if let Ok(mut m) = self.jobs.lock() {
            m.insert(job.id.clone(), job);
        }
    }

    fn update_job(&self, id: &str, f: impl FnOnce(&mut EmulatorJobState)) {
        if let Ok(mut m) = self.jobs.lock()
            && let Some(j) = m.get_mut(id)
        {
            f(j);
        }
    }

    fn register_cancel(&self, id: String, tok: CancellationToken) {
        if let Ok(mut m) = self.cancels.lock() {
            m.insert(id, tok);
        }
    }

    fn remove_cancel(&self, id: &str) {
        if let Ok(mut m) = self.cancels.lock() {
            m.remove(id);
        }
    }
}

pub struct EmulatorsService {
    inner: Arc<Inner>,
}

impl EmulatorsService {
    #[must_use]
    pub fn new(db: Option<AtriumDb>) -> Self {
        let client = reqwest::Client::builder()
            .user_agent("AtriumTVOS/1.0")
            .build()
            .unwrap_or_default();
        Self {
            inner: Arc::new(Inner {
                db,
                client,
                jobs: Mutex::new(HashMap::new()),
                cancels: Mutex::new(HashMap::new()),
            }),
        }
    }

    fn next_job_id(prefix: &str) -> String {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        format!("{prefix}-{ts}")
    }
}

#[interface(name = "org.atrium.Emulators")]
impl EmulatorsService {
    fn list_emulators_json(&self) -> String {
        serde_json::to_string(&registry::detect_all_emulators()).unwrap_or_else(|_| "[]".into())
    }

    async fn install_emulator(&self, id: &str) -> fdo::Result<String> {
        let def = registry::find_emulator_def(id)
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("Unknown emulator: {id}")))?;
        let job_id = Self::next_job_id(&format!("emu-{}", def.id));
        let cancel = CancellationToken::new();
        self.inner.register_cancel(job_id.clone(), cancel.clone());
        self.inner.set_job(EmulatorJobState {
            id: job_id.clone(),
            kind: "emulator_install".to_string(),
            title: def.name.to_string(),
            status: "downloading".to_string(),
            progress: 0.05,
            detail: "Starting install…".to_string(),
            error: None,
        });
        let inner = Arc::clone(&self.inner);
        let jid = job_id.clone();
        tokio::spawn(async move {
            let res = if let Some(repo) = def.github_repo {
                let inner_p = Arc::clone(&inner);
                let jid_p = jid.clone();
                registry::install_github_emulator(&inner.client, def.id, repo, cancel, |p, d| {
                    inner_p.update_job(&jid_p, |j| {
                        j.progress = p;
                        j.detail = d;
                    });
                })
                .await
            } else if let Some(fp_id) = def.flatpak_id {
                let inner_p = Arc::clone(&inner);
                let jid_p = jid.clone();
                tokio::task::spawn_blocking(move || {
                    registry::install_flatpak_emulator(fp_id, &cancel, |p, d| {
                        inner_p.update_job(&jid_p, |j| {
                            j.progress = p;
                            j.detail = d;
                        });
                    })
                })
                .await
                .map_err(|e| format!("task join error: {e}"))
                .and_then(|r| r)
            } else {
                Err("No installer configured for this emulator".to_string())
            };
            inner.remove_cancel(&jid);
            match res {
                Ok(()) => inner.update_job(&jid, |j| {
                    j.status = "completed".to_string();
                    j.progress = 1.0;
                    j.detail = "Installed".to_string();
                }),
                Err(e) if e == "cancelled" => inner.update_job(&jid, |j| {
                    j.status = "cancelled".to_string();
                }),
                Err(e) => inner.update_job(&jid, |j| {
                    j.status = "failed".to_string();
                    j.error = Some(e);
                }),
            }
        });
        Ok(job_id)
    }

    fn get_rom_root(&self) -> String {
        roms::load_rom_root().display().to_string()
    }

    fn set_rom_root(&self, path: &str) -> fdo::Result<()> {
        let p = PathBuf::from(path.trim());
        roms::save_rom_root(&p).map_err(fdo::Error::Failed)
    }

    async fn scan_roms_json(&self, path: &str) -> fdo::Result<String> {
        let root = if path.trim().is_empty() {
            roms::load_rom_root()
        } else {
            PathBuf::from(path.trim())
        };
        let db = self.inner.db.clone();
        let groups = tokio::task::spawn_blocking(move || {
            let scanned = roms::scan_rom_root(&root);
            if let Some(d) = db {
                for g in &scanned {
                    let discs_json =
                        serde_json::to_string(&g.discs).unwrap_or_else(|_| "[]".to_string());
                    let _ = d.upsert_rom_entry(&RomEntryRecord {
                        id: g.id.clone(),
                        system: g.system.clone(),
                        emulator_id: g.emulator_id.clone(),
                        title: g.title.clone(),
                        matched_title: None,
                        region: g.region.clone(),
                        discs_json,
                        active_disc_idx: 0,
                        box_art_url: Some(g.box_art_url.clone()),
                        ps2_memcard: None,
                        launchbox_id: None,
                    });
                }
            }
            scanned
        })
        .await
        .map_err(|e| fdo::Error::Failed(format!("scan task error: {e}")))?;
        serde_json::to_string(&groups)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    fn list_roms_json(&self) -> String {
        let Some(db) = &self.inner.db else {
            return "[]".to_string();
        };
        let list = db.list_rom_entries().unwrap_or_default();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    }

    async fn rematch_rom_search_json(&self, query: &str, system: &str) -> String {
        let cands = roms::rematch_rom_search(&self.inner.client, query, system).await;
        serde_json::to_string(&cands).unwrap_or_else(|_| "[]".to_string())
    }

    fn apply_rom_match(
        &self,
        rom_id: &str,
        matched_title: &str,
        box_art_url: &str,
        launchbox_id: &str,
    ) -> fdo::Result<()> {
        let Some(db) = &self.inner.db else {
            return Err(fdo::Error::Failed("atrium.db unavailable".into()));
        };
        let art = (!box_art_url.trim().is_empty()).then_some(box_art_url);
        let lbid = (!launchbox_id.trim().is_empty()).then_some(launchbox_id);
        db.update_rom_match(rom_id, matched_title, art, lbid)
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn set_rom_active_disc(&self, rom_id: &str, disc_idx: u32) -> fdo::Result<()> {
        let Some(db) = &self.inner.db else {
            return Err(fdo::Error::Failed("atrium.db unavailable".into()));
        };
        db.update_rom_active_disc(rom_id, disc_idx)
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn assign_ps2_memcard(&self, rom_id: &str, memcard_name: &str) -> fdo::Result<()> {
        let Some(db) = &self.inner.db else {
            return Err(fdo::Error::Failed("atrium.db unavailable".into()));
        };
        let val = (!memcard_name.trim().is_empty()).then_some(memcard_name);
        db.update_rom_ps2_memcard(rom_id, val)
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn launch_rom(&self, rom_id: &str) -> fdo::Result<String> {
        let Some(db) = &self.inner.db else {
            return Err(fdo::Error::Failed("atrium.db unavailable".into()));
        };
        let rec = db
            .get_rom_entry(rom_id)
            .map_err(|e| fdo::Error::Failed(e.to_string()))?
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("ROM not found: {rom_id}")))?;
        let discs: Vec<roms::DiscEntry> = serde_json::from_str(&rec.discs_json).unwrap_or_default();
        let active = discs
            .get(rec.active_disc_idx as usize)
            .or_else(|| discs.first())
            .ok_or_else(|| fdo::Error::Failed("ROM entry has no disc file".into()))?;
        registry::launch_rom_fullscreen(&rec.emulator_id, &active.path, rec.ps2_memcard.as_deref())
            .map_err(fdo::Error::Failed)
    }

    fn list_ps2_memcards_json(&self) -> String {
        serde_json::to_string(&memcards::list_ps2_memcards()).unwrap_or_else(|_| "[]".into())
    }

    fn create_ps2_memcard(&self, name: &str, size_mb: u32) -> fdo::Result<String> {
        let card = memcards::create_ps2_memcard(name, size_mb).map_err(fdo::Error::Failed)?;
        serde_json::to_string(&card).map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn backup_ps2_memcard(&self, path: &str) -> fdo::Result<String> {
        let dst = memcards::backup_ps2_memcard(&PathBuf::from(path)).map_err(fdo::Error::Failed)?;
        Ok(dst.display().to_string())
    }

    fn inspect_ps4_pkg_json(&self, path: &str) -> fdo::Result<String> {
        let info =
            shadps4_pkg::inspect_ps4_pkg(&PathBuf::from(path)).map_err(fdo::Error::Failed)?;
        serde_json::to_string(&info).map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn install_ps4_pkg(&self, base_path: &str, update_path: &str) -> fdo::Result<String> {
        let upd = (!update_path.trim().is_empty()).then(|| PathBuf::from(update_path.trim()));
        shadps4_pkg::stage_ps4_pkg_install(
            self.inner.db.as_ref(),
            &PathBuf::from(base_path.trim()),
            upd.as_deref(),
        )
        .map_err(fdo::Error::Failed)
    }

    fn list_recomps_json(&self) -> String {
        serde_json::to_string(&recomps::list_recomps(self.inner.db.as_ref()))
            .unwrap_or_else(|_| "[]".into())
    }

    async fn install_recomp(&self, slug: &str) -> fdo::Result<String> {
        let job_id = Self::next_job_id(&format!("recomp-{slug}"));
        let cancel = CancellationToken::new();
        self.inner.register_cancel(job_id.clone(), cancel.clone());
        self.inner.set_job(EmulatorJobState {
            id: job_id.clone(),
            kind: "recomp_install".to_string(),
            title: slug.to_string(),
            status: "downloading".to_string(),
            progress: 0.05,
            detail: "Fetching GitHub release…".to_string(),
            error: None,
        });
        let inner = Arc::clone(&self.inner);
        let jid = job_id.clone();
        let slug_s = slug.to_string();
        tokio::spawn(async move {
            let inner_p = Arc::clone(&inner);
            let jid_p = jid.clone();
            let res = recomps::install_recomp_release(
                &inner.client,
                inner.db.as_ref(),
                &slug_s,
                cancel,
                |p, d| {
                    inner_p.update_job(&jid_p, |j| {
                        j.progress = p;
                        j.detail = d;
                    });
                },
            )
            .await;
            inner.remove_cancel(&jid);
            match res {
                Ok(()) => inner.update_job(&jid, |j| {
                    j.status = "completed".to_string();
                    j.progress = 1.0;
                    j.detail = "Installed".to_string();
                }),
                Err(e) if e == "cancelled" => inner.update_job(&jid, |j| {
                    j.status = "cancelled".to_string();
                }),
                Err(e) => inner.update_job(&jid, |j| {
                    j.status = "failed".to_string();
                    j.error = Some(e);
                }),
            }
        });
        Ok(job_id)
    }

    fn verify_recomp_asset(&self, slug: &str, asset_path: &str) -> fdo::Result<String> {
        recomps::set_recomp_rom_asset(
            self.inner.db.as_ref(),
            slug,
            &PathBuf::from(asset_path.trim()),
        )
        .map_err(fdo::Error::Failed)
    }

    fn launch_recomp(&self, slug: &str) -> fdo::Result<String> {
        recomps::launch_recomp(self.inner.db.as_ref(), slug).map_err(fdo::Error::Failed)
    }

    fn list_emulator_jobs_json(&self) -> String {
        let mut list: Vec<EmulatorJobState> = self
            .inner
            .jobs
            .lock()
            .ok()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| b.id.cmp(&a.id));
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
    }

    fn cancel_emulator_job(&self, id: &str) -> bool {
        if let Ok(m) = self.inner.cancels.lock()
            && let Some(tok) = m.get(id)
        {
            tok.cancel();
            return true;
        }
        false
    }
}
