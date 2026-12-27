//! `org.atrium.Compat` — Native Epic (`legendary`), `umu-run` compatibility runner,
//! GE-Proton / Proton-CachyOS manager, and local Drive Scanner service inside `atrium-tvd`.

pub mod legendary;
pub mod proton;
pub mod scanner;
pub mod umu;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use atrium_db::{AtriumDb, GameRecord, GameSettingsRecord};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use zbus::{fdo, interface};

use self::scanner::DiscoveredGame;
use self::umu::UmuLaunchRequest;
use crate::hardware::probe_gpu_from_sysfs;

/// Live background progress state for Epic installs/verifies and Proton downloads/verifications.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompatJobState {
    pub id: String,
    pub kind: String, // "epic_install" | "epic_verify" | "proton_install" | "legendary_install"
    pub title: String,
    pub status: String, // "downloading" | "verifying" | "extracting" | "completed" | "failed" | "cancelled"
    pub progress: f32,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub detail: String,
    pub error: Option<String>,
}

struct Inner {
    db: Option<AtriumDb>,
    client: reqwest::Client,
    jobs: Mutex<HashMap<String, CompatJobState>>,
    cancels: Mutex<HashMap<String, CancellationToken>>,
}

impl Inner {
    fn set_job(&self, job: CompatJobState) {
        if let Ok(mut m) = self.jobs.lock() {
            m.insert(job.id.clone(), job);
        }
    }

    fn update_job(&self, id: &str, f: impl FnOnce(&mut CompatJobState)) {
        if let Ok(mut m) = self.jobs.lock()
            && let Some(j) = m.get_mut(id)
        {
            f(j);
        }
    }

    fn register_cancel(&self, id: String, token: CancellationToken) {
        if let Ok(mut m) = self.cancels.lock() {
            m.insert(id, token);
        }
    }

    fn remove_cancel(&self, id: &str) {
        if let Ok(mut m) = self.cancels.lock() {
            m.remove(id);
        }
    }
}

pub struct CompatService {
    inner: Arc<Inner>,
}

impl CompatService {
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

#[interface(name = "org.atrium.Compat")]
impl CompatService {
    fn probe_compat_tools_json(&self) -> String {
        let tools = umu::probe_host_compat_tools();
        serde_json::to_string(&tools).unwrap_or_else(|_| "{}".to_string())
    }

    fn get_epic_status_json(&self) -> String {
        let status = legendary::get_auth_status();
        serde_json::to_string(&status).unwrap_or_else(|_| "{}".to_string())
    }

    async fn install_legendary(&self) -> fdo::Result<String> {
        let job_id = Self::next_job_id("legendary");
        let inner = Arc::clone(&self.inner);
        inner.set_job(CompatJobState {
            id: job_id.clone(),
            kind: "legendary_install".to_string(),
            title: "Legendary CLI".to_string(),
            status: "downloading".to_string(),
            progress: 0.2,
            bytes_done: 0,
            bytes_total: 0,
            detail: "Creating isolated venv…".to_string(),
            error: None,
        });
        let jid = job_id.clone();
        tokio::spawn(async move {
            let res = tokio::task::spawn_blocking(legendary::install_legendary_venv)
                .await
                .map_err(|e| format!("task join error: {e}"))
                .and_then(|r| r);
            match res {
                Ok(bin) => {
                    inner.update_job(&jid, |j| {
                        j.status = "completed".to_string();
                        j.progress = 1.0;
                        j.detail = bin.display().to_string();
                    });
                }
                Err(e) => {
                    inner.update_job(&jid, |j| {
                        j.status = "failed".to_string();
                        j.error = Some(e);
                    });
                }
            }
        });
        Ok(job_id)
    }

    async fn epic_auth_with_code(&self, code: &str) -> fdo::Result<String> {
        let owned = code.to_string();
        let status = tokio::task::spawn_blocking(move || legendary::authenticate_with_code(&owned))
            .await
            .map_err(|e| fdo::Error::Failed(format!("task error: {e}")))?
            .map_err(fdo::Error::Failed)?;
        serde_json::to_string(&status)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    async fn epic_sign_out(&self) -> fdo::Result<()> {
        tokio::task::spawn_blocking(legendary::sign_out)
            .await
            .map_err(|e| fdo::Error::Failed(format!("task error: {e}")))?
            .map_err(fdo::Error::Failed)
    }

    async fn sync_epic_library_json(&self) -> fdo::Result<String> {
        let db = self.inner.db.clone();
        let items = tokio::task::spawn_blocking(move || {
            let list = legendary::list_epic_library()?;
            if let Some(d) = db {
                for g in &list {
                    if g.installed {
                        let _ = d.upsert_game(&GameRecord {
                            id: format!("epic:{}", g.app_name),
                            source: "epic".to_string(),
                            external_id: g.app_name.clone(),
                            title: g.title.clone(),
                            install_path: g.install_path.clone(),
                            executable: g.executable.clone(),
                            prefix_path: Some(
                                umu::prefix_dir_for(&format!("epic:{}", g.app_name))
                                    .display()
                                    .to_string(),
                            ),
                            playtime_secs: 0,
                            last_played: None,
                            is_favorite: false,
                            proton_version: None,
                            umu_game_id: None,
                        });
                    }
                }
            }
            Ok::<_, String>(list)
        })
        .await
        .map_err(|e| fdo::Error::Failed(format!("task error: {e}")))?
        .map_err(fdo::Error::Failed)?;
        serde_json::to_string(&items)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    async fn install_epic_game(
        &self,
        app_name: &str,
        title: &str,
        install_dir: &str,
    ) -> fdo::Result<String> {
        let job_id = Self::next_job_id(&format!("epic-{app_name}"));
        let cancel = CancellationToken::new();
        self.inner.register_cancel(job_id.clone(), cancel.clone());
        self.inner.set_job(CompatJobState {
            id: job_id.clone(),
            kind: "epic_install".to_string(),
            title: title.to_string(),
            status: "downloading".to_string(),
            progress: 0.02,
            bytes_done: 0,
            bytes_total: 0,
            detail: "Starting Legendary…".to_string(),
            error: None,
        });
        let base_dir = if install_dir.trim().is_empty() {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_string());
            PathBuf::from(home).join("Games/Epic")
        } else {
            PathBuf::from(install_dir)
        };
        let inner = Arc::clone(&self.inner);
        let jid = job_id.clone();
        let app = app_name.to_string();
        tokio::spawn(async move {
            let inner_p = Arc::clone(&inner);
            let jid_p = jid.clone();
            let res = tokio::task::spawn_blocking(move || {
                legendary::install_or_update_epic_game(&app, &base_dir, &cancel, |pct, summary| {
                    inner_p.update_job(&jid_p, |j| {
                        j.progress = pct;
                        j.detail = summary;
                    });
                })
            })
            .await
            .map_err(|e| format!("task error: {e}"))
            .and_then(|r| r);
            inner.remove_cancel(&jid);
            match res {
                Ok(()) => inner.update_job(&jid, |j| {
                    j.status = "completed".to_string();
                    j.progress = 1.0;
                    j.detail = "Installed via Legendary".to_string();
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

    async fn verify_epic_game(&self, app_name: &str, title: &str) -> fdo::Result<String> {
        let job_id = Self::next_job_id(&format!("verify-{app_name}"));
        let cancel = CancellationToken::new();
        self.inner.register_cancel(job_id.clone(), cancel.clone());
        self.inner.set_job(CompatJobState {
            id: job_id.clone(),
            kind: "epic_verify".to_string(),
            title: format!("Verify {title}"),
            status: "verifying".to_string(),
            progress: 0.0,
            bytes_done: 0,
            bytes_total: 0,
            detail: "Checking files…".to_string(),
            error: None,
        });
        let inner = Arc::clone(&self.inner);
        let jid = job_id.clone();
        let app = app_name.to_string();
        tokio::spawn(async move {
            let inner_p = Arc::clone(&inner);
            let jid_p = jid.clone();
            let res = tokio::task::spawn_blocking(move || {
                legendary::verify_epic_game(&app, &cancel, |pct, summary| {
                    inner_p.update_job(&jid_p, |j| {
                        j.progress = pct;
                        j.detail = summary;
                    });
                })
            })
            .await
            .map_err(|e| format!("task error: {e}"))
            .and_then(|r| r);
            inner.remove_cancel(&jid);
            match res {
                Ok(()) => inner.update_job(&jid, |j| {
                    j.status = "completed".to_string();
                    j.progress = 1.0;
                    j.detail = "Verification complete".to_string();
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

    async fn uninstall_epic_game(&self, app_name: &str) -> fdo::Result<()> {
        let app = app_name.to_string();
        let db = self.inner.db.clone();
        tokio::task::spawn_blocking(move || {
            legendary::uninstall_epic_game(&app)?;
            if let Some(d) = db {
                let _ = d.delete_game(&format!("epic:{app}"));
            }
            Ok::<_, String>(())
        })
        .await
        .map_err(|e| fdo::Error::Failed(format!("task error: {e}")))?
        .map_err(fdo::Error::Failed)
    }

    async fn launch_epic_game(&self, app_name: &str, title: &str) -> fdo::Result<String> {
        let app = app_name.to_string();
        let target =
            tokio::task::spawn_blocking(move || legendary::resolve_epic_launch_params(&app))
                .await
                .map_err(|e| fdo::Error::Failed(format!("task error: {e}")))?
                .map_err(fdo::Error::Failed)?;
        let req = UmuLaunchRequest {
            game_key: format!("epic:{app_name}"),
            title: title.to_string(),
            executable: target.executable.display().to_string(),
            working_dir: Some(target.working_dir.display().to_string()),
            store: "egs".to_string(),
            external_id: app_name.to_string(),
            args: target.args,
            extra_env: target.env,
        };
        let payload = serde_json::to_string(&req)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))?;
        self.launch_with_umu(&payload).await
    }

    async fn launch_with_umu(&self, payload_json: &str) -> fdo::Result<String> {
        let req: UmuLaunchRequest = serde_json::from_str(payload_json)
            .map_err(|e| fdo::Error::InvalidArgs(format!("invalid UMU payload: {e}")))?;
        let tools = umu::probe_host_compat_tools();
        if !tools.umu_run {
            return Err(fdo::Error::Failed(
                "umu-run is not installed on this system".to_string(),
            ));
        }
        let settings = self
            .inner
            .db
            .as_ref()
            .and_then(|d| d.get_game_settings(&req.game_key).ok().flatten())
            .unwrap_or_else(|| GameSettingsRecord {
                game_key: req.game_key.clone(),
                ..Default::default()
            });
        let umu_id = umu::resolve_umu_game_id(
            &self.inner.client,
            self.inner.db.as_ref(),
            &req.game_key,
            &req.store,
            &req.external_id,
        )
        .await;
        let proton_dir = proton::resolve_proton_path(settings.proton_version.as_deref());
        let gpu = probe_gpu_from_sysfs(std::path::Path::new("/sys/class/drm"));
        let spec = umu::build_umu_command_spec(
            &req,
            &gpu,
            proton_dir.as_deref(),
            &umu_id,
            &settings,
            &tools,
        );
        let pid = umu::spawn_umu_detached(&spec).map_err(fdo::Error::Failed)?;
        Ok(format!(
            "Launched {} via umu-run (pid {pid}, {umu_id})",
            req.title
        ))
    }

    fn run_winetricks(&self, game_key: &str, verb: &str) -> fdo::Result<String> {
        let settings = self
            .inner
            .db
            .as_ref()
            .and_then(|d| d.get_game_settings(game_key).ok().flatten());
        let proton_dir = proton::resolve_proton_path(
            settings.as_ref().and_then(|s| s.proton_version.as_deref()),
        );
        umu::run_winetricks(game_key, proton_dir.as_deref(), verb).map_err(fdo::Error::Failed)
    }

    fn list_installed_protons_json(&self) -> String {
        let list = proton::list_installed_protons();
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    }

    fn set_default_proton(&self, name: &str) -> fdo::Result<()> {
        let trimmed = name.trim();
        let mut cfg = proton::load_compat_config();
        cfg.default_proton = (!trimmed.is_empty()).then(|| trimmed.to_string());
        proton::save_compat_config(&cfg).map_err(fdo::Error::Failed)
    }

    async fn fetch_proton_releases_json(&self) -> fdo::Result<String> {
        let list = proton::fetch_all_proton_releases(&self.inner.client)
            .await
            .map_err(fdo::Error::Failed)?;
        serde_json::to_string(&list)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    async fn install_proton_release(
        &self,
        tag: &str,
        download_url: &str,
        sha512_url: &str,
    ) -> fdo::Result<String> {
        let job_id = Self::next_job_id("proton");
        let cancel = CancellationToken::new();
        self.inner.register_cancel(job_id.clone(), cancel.clone());
        self.inner.set_job(CompatJobState {
            id: job_id.clone(),
            kind: "proton_install".to_string(),
            title: tag.to_string(),
            status: "downloading".to_string(),
            progress: 0.01,
            bytes_done: 0,
            bytes_total: 0,
            detail: "Connecting to GitHub…".to_string(),
            error: None,
        });
        let inner = Arc::clone(&self.inner);
        let jid = job_id.clone();
        let tag_s = tag.to_string();
        let dl_s = download_url.to_string();
        let sum_opt = (!sha512_url.trim().is_empty()).then(|| sha512_url.to_string());
        tokio::spawn(async move {
            let inner_p = Arc::clone(&inner);
            let jid_p = jid.clone();
            let res = proton::install_proton_release(
                &inner.client,
                &tag_s,
                &dl_s,
                sum_opt.as_deref(),
                cancel,
                |stage, done, total| {
                    let frac = if total > 0 {
                        (done as f32 / total as f32).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let detail = match stage {
                        "verifying" => "Verifying SHA-512 checksum…".to_string(),
                        "extracting" => "Extracting to compatibilitytools.d…".to_string(),
                        _ => format!(
                            "{:.1} / {:.1} MB",
                            done as f64 / (1024.0 * 1024.0),
                            total as f64 / (1024.0 * 1024.0)
                        ),
                    };
                    inner_p.update_job(&jid_p, |j| {
                        j.status = stage.to_string();
                        j.progress = frac;
                        j.bytes_done = done;
                        j.bytes_total = total;
                        j.detail = detail;
                    });
                },
            )
            .await;
            inner.remove_cancel(&jid);
            match res {
                Ok(()) => inner.update_job(&jid, |j| {
                    j.status = "completed".to_string();
                    j.progress = 1.0;
                    j.detail = "Installed & SHA-512 verified".to_string();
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

    fn remove_proton_version(&self, name: &str) -> fdo::Result<()> {
        proton::remove_proton_version(name).map_err(fdo::Error::Failed)
    }

    fn list_scan_roots_json(&self) -> String {
        let roots = scanner::list_scan_roots();
        serde_json::to_string(&roots).unwrap_or_else(|_| "[]".to_string())
    }

    async fn scan_drive_json(&self, path: &str) -> fdo::Result<String> {
        let root = PathBuf::from(path);
        if !root.is_dir() {
            return Err(fdo::Error::InvalidArgs(format!(
                "Directory does not exist: {path}"
            )));
        }
        let found = tokio::task::spawn_blocking(move || scanner::scan_directory_for_games(&root))
            .await
            .map_err(|e| fdo::Error::Failed(format!("scan task error: {e}")))?;
        serde_json::to_string(&found)
            .map_err(|e| fdo::Error::Failed(format!("serialize error: {e}")))
    }

    fn import_discovered_games_json(&self, games_json: &str) -> fdo::Result<u32> {
        let games: Vec<DiscoveredGame> = serde_json::from_str(games_json)
            .map_err(|e| fdo::Error::InvalidArgs(format!("invalid discovered games JSON: {e}")))?;
        let Some(db) = &self.inner.db else {
            return Err(fdo::Error::Failed("atrium.db unavailable".to_string()));
        };
        let mut count = 0u32;
        for g in games {
            if g.source == "epic" {
                let _ =
                    legendary::import_epic_game(&g.external_id, &PathBuf::from(&g.install_path));
            }
            let prefix_path =
                (g.source != "steam").then(|| umu::prefix_dir_for(&g.id).display().to_string());
            if db
                .upsert_game(&GameRecord {
                    id: g.id,
                    source: g.source,
                    external_id: g.external_id,
                    title: g.title,
                    install_path: Some(g.install_path),
                    executable: g.executable,
                    prefix_path,
                    playtime_secs: 0,
                    last_played: None,
                    is_favorite: false,
                    proton_version: None,
                    umu_game_id: None,
                })
                .is_ok()
            {
                count = count.saturating_add(1);
            }
        }
        Ok(count)
    }

    fn list_compat_jobs_json(&self) -> String {
        let mut list: Vec<CompatJobState> = self
            .inner
            .jobs
            .lock()
            .ok()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| b.id.cmp(&a.id));
        serde_json::to_string(&list).unwrap_or_else(|_| "[]".to_string())
    }

    fn cancel_compat_job(&self, id: &str) -> bool {
        if let Ok(m) = self.inner.cancels.lock()
            && let Some(tok) = m.get(id)
        {
            tok.cancel();
            return true;
        }
        false
    }
}
