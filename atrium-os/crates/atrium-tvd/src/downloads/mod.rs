//! `org.atrium.Downloads` — Persistent multi-protocol download, Debrid, `librqbit` Torrent,
//! and automatic archive extraction daemon service inside `atrium-tvd`.

pub mod debrid;
pub mod extract;
pub mod hosters;
pub mod http_dl;
pub mod torrent;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use atrium_db::{AtriumDb, DownloadQueueRecord};
use serde::{Deserialize, Serialize};
use tokio_util::sync::CancellationToken;
use zbus::{fdo, interface};

use self::debrid::{DebridConfig, DebridProvider};
use self::hosters::{HosterKind, ResolveOutcome};
use self::torrent::TorrentEngine;

#[derive(Debug, Clone, Deserialize)]
pub struct EnqueueRequest {
    pub id: String,
    pub game_key: String,
    pub title: String,
    pub uris: Vec<String>,
    #[serde(default)]
    pub target_dir: Option<String>,
    #[serde(default)]
    pub only_files: Option<Vec<usize>>,
    #[serde(default = "default_true")]
    pub auto_extract: bool,
}

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadJobState {
    pub id: String,
    pub game_key: String,
    pub title: String,
    pub protocol: String,
    pub status: String,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub peers: u32,
    pub eta_secs: u64,
    pub extract_pct: Option<u8>,
    pub detected_exes: Vec<String>,
    pub target_dir: String,
    pub error: Option<String>,
    pub uris: Vec<String>,
    pub only_files: Option<Vec<usize>>,
    pub auto_extract: bool,
    pub torrent_id: Option<usize>,
}

struct SeedingPolicy {
    stop_on_complete: bool,
    max_ratio: f64,
}

struct Inner {
    db: Option<AtriumDb>,
    client: reqwest::Client,
    torrent: Arc<TorrentEngine>,
    debrid_path: PathBuf,
    debrid_cfg: Mutex<DebridConfig>,
    policy: Mutex<SeedingPolicy>,
    jobs: Mutex<HashMap<String, DownloadJobState>>,
    cancels: Mutex<HashMap<String, CancellationToken>>,
}

impl Inner {
    fn persist(&self, job: &DownloadJobState) {
        let Some(db) = &self.db else {
            return;
        };
        let state_json = serde_json::to_string(job).unwrap_or_else(|_| "{}".to_string());
        let rec = DownloadQueueRecord {
            id: job.id.clone(),
            game_key: job.game_key.clone(),
            title: job.title.clone(),
            protocol: job.protocol.clone(),
            status: job.status.clone(),
            bytes_done: i64::try_from(job.bytes_done).unwrap_or(i64::MAX),
            bytes_total: i64::try_from(job.bytes_total).unwrap_or(i64::MAX),
            target_dir: job.target_dir.clone(),
            state_json,
        };
        let _ = db.upsert_download_queue(&rec);
    }

    fn update_job(&self, id: &str, f: impl FnOnce(&mut DownloadJobState)) {
        let snapshot = if let Ok(mut map) = self.jobs.lock()
            && let Some(job) = map.get_mut(id)
        {
            f(job);
            Some(job.clone())
        } else {
            None
        };
        if let Some(job) = snapshot {
            self.persist(&job);
        }
    }
}

fn default_downloads_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Games").join("Downloads");
    }
    PathBuf::from("/var/lib/atrium/games/downloads")
}

fn default_torrents_state_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
        && !xdg.is_empty()
    {
        return PathBuf::from(xdg).join("atrium").join("torrents");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".local/share/atrium/torrents")
}

fn sanitize_folder(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "game".to_string()
    } else {
        trimmed.to_string()
    }
}

/// D-Bus service implementing `org.atrium.Downloads`.
pub struct DownloadsService {
    inner: Arc<Inner>,
}

impl DownloadsService {
    #[must_use]
    pub fn new(db: Option<AtriumDb>) -> Self {
        let client = reqwest::Client::builder()
            .user_agent("AtriumTVOS/1.0")
            .connect_timeout(std::time::Duration::from_secs(15))
            .build()
            .unwrap_or_default();
        let debrid_path = debrid::default_config_path();
        let debrid_cfg = debrid::load_config(&debrid_path);
        let torrent = Arc::new(TorrentEngine::new(default_torrents_state_dir()));

        let mut initial_jobs = HashMap::new();
        let mut resume_ids = Vec::new();
        if let Some(db_ref) = &db
            && let Ok(rows) = db_ref.list_download_queue()
        {
            for row in rows {
                if let Ok(mut job) = serde_json::from_str::<DownloadJobState>(&row.state_json) {
                    if matches!(job.status.as_str(), "downloading" | "queued" | "extracting") {
                        job.status = "queued".to_string();
                        resume_ids.push(job.id.clone());
                    }
                    initial_jobs.insert(job.id.clone(), job);
                }
            }
        }

        let inner = Arc::new(Inner {
            db,
            client,
            torrent,
            debrid_path,
            debrid_cfg: Mutex::new(debrid_cfg),
            policy: Mutex::new(SeedingPolicy {
                stop_on_complete: true,
                max_ratio: 0.0,
            }),
            jobs: Mutex::new(initial_jobs),
            cancels: Mutex::new(HashMap::new()),
        });

        for id in resume_ids {
            spawn_job(Arc::clone(&inner), id);
        }

        Self { inner }
    }
}

fn spawn_job(inner: Arc<Inner>, job_id: String) {
    let cancel = CancellationToken::new();
    if let Ok(mut c) = inner.cancels.lock() {
        c.insert(job_id.clone(), cancel.clone());
    }
    let Some(job) = inner.jobs.lock().ok().and_then(|m| m.get(&job_id).cloned()) else {
        return;
    };
    tokio::spawn(async move {
        run_job(inner, job, cancel).await;
    });
}

async fn run_job(inner: Arc<Inner>, job: DownloadJobState, cancel: CancellationToken) {
    let id = job.id.clone();
    inner.update_job(&id, |j| {
        j.status = "downloading".to_string();
        j.error = None;
        j.extract_pct = None;
    });

    let target_dir = PathBuf::from(&job.target_dir);
    let _ = tokio::fs::create_dir_all(&target_dir).await;

    let first_uri = job.uris.first().cloned().unwrap_or_default();
    let kind = hosters::classify_uri(&first_uri);
    let debrid_cfg = inner
        .debrid_cfg
        .lock()
        .ok()
        .map(|c| c.clone())
        .unwrap_or_default();
    let stop_on_complete = inner.policy.lock().ok().is_none_or(|p| p.stop_on_complete);

    let dl_result: Result<(), String> = if kind == HosterKind::Torrent {
        if debrid_cfg.has_active_provider()
            && let Ok(unrestricted) =
                debrid::unrestrict_uri(&inner.client, &debrid_cfg, &first_uri).await
        {
            inner.update_job(&id, |j| j.protocol = "debrid".to_string());
            let inner_p = Arc::clone(&inner);
            let id_p = id.clone();
            http_dl::download_urls(
                &inner.client,
                &unrestricted,
                &target_dir,
                cancel.clone(),
                move |p| {
                    inner_p.update_job(&id_p, |j| {
                        j.bytes_done = p.bytes_done;
                        j.bytes_total = p.bytes_total;
                        j.speed_bps = p.speed_bps;
                        j.eta_secs = p.eta_secs;
                    });
                },
            )
            .await
            .map(|_| ())
        } else {
            let inner_p = Arc::clone(&inner);
            let id_p = id.clone();
            match inner
                .torrent
                .run_download(
                    &first_uri,
                    &target_dir,
                    job.only_files.clone(),
                    stop_on_complete,
                    cancel.clone(),
                    move |p| {
                        inner_p.update_job(&id_p, |j| {
                            j.bytes_done = p.bytes_done;
                            j.bytes_total = p.bytes_total;
                            j.speed_bps = p.speed_bps;
                            j.peers = p.peers;
                            j.eta_secs = p.eta_secs;
                        });
                    },
                )
                .await
            {
                Ok(tid) => {
                    inner.update_job(&id, |j| j.torrent_id = tid);
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }
    } else {
        let mut resolved_urls = Vec::new();
        let mut resolve_err = None;
        for raw_uri in &job.uris {
            if cancel.is_cancelled() {
                resolve_err = Some("cancelled".to_string());
                break;
            }
            match hosters::resolve_hoster_url(&inner.client, raw_uri).await {
                ResolveOutcome::DirectUrls(urls) => resolved_urls.extend(urls),
                ResolveOutcome::RequiresDebrid(msg) => {
                    if debrid_cfg.has_active_provider() {
                        match debrid::unrestrict_uri(&inner.client, &debrid_cfg, raw_uri).await {
                            Ok(urls) => resolved_urls.extend(urls),
                            Err(e) => {
                                resolve_err = Some(e);
                                break;
                            }
                        }
                    } else {
                        resolve_err = Some(msg);
                        break;
                    }
                }
                ResolveOutcome::Failed(msg) => {
                    if debrid_cfg.has_active_provider()
                        && let Ok(urls) =
                            debrid::unrestrict_uri(&inner.client, &debrid_cfg, raw_uri).await
                    {
                        resolved_urls.extend(urls);
                    } else {
                        resolve_err = Some(msg);
                        break;
                    }
                }
            }
        }
        if let Some(err) = resolve_err {
            Err(err)
        } else if resolved_urls.is_empty() {
            Err("No downloadable URLs resolved from selected mirror".to_string())
        } else {
            let inner_p = Arc::clone(&inner);
            let id_p = id.clone();
            http_dl::download_urls(
                &inner.client,
                &resolved_urls,
                &target_dir,
                cancel.clone(),
                move |p| {
                    inner_p.update_job(&id_p, |j| {
                        j.bytes_done = p.bytes_done;
                        j.bytes_total = p.bytes_total;
                        j.speed_bps = p.speed_bps;
                        j.eta_secs = p.eta_secs;
                    });
                },
            )
            .await
            .map(|_| ())
        }
    };

    if let Err(err) = dl_result {
        if err == "cancelled" {
            return;
        }
        inner.update_job(&id, |j| {
            j.status = "error".to_string();
            j.speed_bps = 0;
            j.error = Some(err);
        });
        return;
    }

    // Automatic archive extraction (7zz / unrar) when archives are present.
    let mut detected_exes = Vec::new();
    if job.auto_extract {
        let archives = extract::find_root_archives(&target_dir);
        for arch in &archives {
            inner.update_job(&id, |j| {
                j.status = "extracting".to_string();
                j.speed_bps = 0;
                j.extract_pct = Some(0);
            });
            let inner_e = Arc::clone(&inner);
            let id_e = id.clone();
            if let Err(e) = extract::extract_archive(arch, &target_dir, move |pct| {
                inner_e.update_job(&id_e, |j| {
                    j.extract_pct = Some(pct);
                });
            })
            .await
            {
                inner.update_job(&id, |j| {
                    j.status = "error".to_string();
                    j.error = Some(e);
                });
                return;
            }
        }
        detected_exes = extract::detect_game_executables(&target_dir);
    }

    inner.update_job(&id, |j| {
        j.status = "completed".to_string();
        j.speed_bps = 0;
        j.eta_secs = 0;
        j.extract_pct = Some(100);
        j.detected_exes = detected_exes;
    });
    if let Ok(mut c) = inner.cancels.lock() {
        c.remove(&id);
    }
}

#[interface(name = "org.atrium.Downloads")]
impl DownloadsService {
    async fn enqueue_download(&self, payload_json: String) -> fdo::Result<String> {
        let req: EnqueueRequest = serde_json::from_str(&payload_json)
            .map_err(|e| fdo::Error::InvalidArgs(format!("Invalid enqueue payload: {e}")))?;
        if req.uris.is_empty() {
            return Err(fdo::Error::InvalidArgs(
                "At least one URI is required".to_string(),
            ));
        }
        let protocol = hosters::classify_uri(&req.uris[0])
            .badge_label()
            .to_string();
        let target_dir = req.target_dir.unwrap_or_else(|| {
            default_downloads_dir()
                .join(sanitize_folder(&req.title))
                .display()
                .to_string()
        });
        let job = DownloadJobState {
            id: req.id.clone(),
            game_key: req.game_key,
            title: req.title,
            protocol,
            status: "queued".to_string(),
            bytes_done: 0,
            bytes_total: 0,
            speed_bps: 0,
            peers: 0,
            eta_secs: 0,
            extract_pct: None,
            detected_exes: Vec::new(),
            target_dir,
            error: None,
            uris: req.uris,
            only_files: req.only_files,
            auto_extract: req.auto_extract,
            torrent_id: None,
        };
        if let Ok(mut map) = self.inner.jobs.lock() {
            map.insert(job.id.clone(), job.clone());
        }
        self.inner.persist(&job);
        spawn_job(Arc::clone(&self.inner), job.id.clone());
        Ok(job.id)
    }

    async fn list_downloads_json(&self) -> fdo::Result<String> {
        let mut list: Vec<DownloadJobState> = self
            .inner
            .jobs
            .lock()
            .ok()
            .map(|m| m.values().cloned().collect())
            .unwrap_or_default();
        list.sort_by(|a, b| a.title.cmp(&b.title));
        serde_json::to_string(&list).map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    async fn pause_download(&self, id: String) -> fdo::Result<bool> {
        if let Ok(mut c) = self.inner.cancels.lock()
            && let Some(tok) = c.remove(&id)
        {
            tok.cancel();
        }
        let mut found = false;
        self.inner.update_job(&id, |j| {
            found = true;
            j.status = "paused".to_string();
            j.speed_bps = 0;
        });
        Ok(found)
    }

    async fn resume_download(&self, id: String) -> fdo::Result<bool> {
        let exists = self
            .inner
            .jobs
            .lock()
            .ok()
            .is_some_and(|m| m.contains_key(&id));
        if !exists {
            return Ok(false);
        }
        self.inner.update_job(&id, |j| {
            j.status = "queued".to_string();
            j.error = None;
        });
        spawn_job(Arc::clone(&self.inner), id);
        Ok(true)
    }

    async fn cancel_download(&self, id: String, delete_files: bool) -> fdo::Result<bool> {
        if let Ok(mut c) = self.inner.cancels.lock()
            && let Some(tok) = c.remove(&id)
        {
            tok.cancel();
        }
        let removed = self.inner.jobs.lock().ok().and_then(|mut m| m.remove(&id));
        if let Some(job) = removed {
            if let Some(tid) = job.torrent_id {
                self.inner.torrent.remove_torrent(tid, delete_files).await;
            }
            if delete_files {
                let _ = tokio::fs::remove_dir_all(&job.target_dir).await;
            }
            if let Some(db) = &self.inner.db {
                let _ = db.remove_download_queue(&id);
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    async fn inspect_torrent_files_json(&self, magnet_or_url: String) -> fdo::Result<String> {
        let files = self
            .inner
            .torrent
            .inspect_files(&magnet_or_url)
            .await
            .map_err(fdo::Error::Failed)?;
        serde_json::to_string(&files).map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    async fn set_seeding_policy(
        &self,
        stop_on_complete: bool,
        max_ratio: f64,
    ) -> fdo::Result<bool> {
        if let Ok(mut p) = self.inner.policy.lock() {
            p.stop_on_complete = stop_on_complete;
            p.max_ratio = max_ratio.max(0.0);
        }
        Ok(true)
    }

    async fn get_debrid_config_json(&self) -> fdo::Result<String> {
        let states = self
            .inner
            .debrid_cfg
            .lock()
            .ok()
            .map(|c| c.to_public_states())
            .unwrap_or_default();
        serde_json::to_string(&states).map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    async fn save_debrid_token(
        &self,
        provider: String,
        token: String,
        enabled: bool,
    ) -> fdo::Result<bool> {
        let Some(p) = DebridProvider::parse(&provider) else {
            return Err(fdo::Error::InvalidArgs(format!(
                "Unknown Debrid provider: {provider}"
            )));
        };
        let snapshot = if let Ok(mut cfg) = self.inner.debrid_cfg.lock() {
            cfg.set(p, token, enabled);
            cfg.clone()
        } else {
            return Err(fdo::Error::Failed("Debrid config lock failed".to_string()));
        };
        debrid::save_config(&self.inner.debrid_path, &snapshot).map_err(fdo::Error::Failed)?;
        Ok(true)
    }

    async fn test_debrid_connection_json(&self, provider: String) -> fdo::Result<String> {
        let Some(p) = DebridProvider::parse(&provider) else {
            return Err(fdo::Error::InvalidArgs(format!(
                "Unknown Debrid provider: {provider}"
            )));
        };
        let token = self
            .inner
            .debrid_cfg
            .lock()
            .ok()
            .map(|c| c.get(p).token.clone())
            .unwrap_or_default();
        let res = debrid::test_connection(&self.inner.client, p, &token).await;
        serde_json::to_string(&res).map_err(|e| fdo::Error::Failed(e.to_string()))
    }
}
