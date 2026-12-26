//! Native Rust BitTorrent engine backed by `librqbit` v9 (magnet & `.torrent`),
//! with selective file picking, live peer/speed/ETA polling, pause/resume/cancel,
//! and configurable stop-seeding-on-complete policy.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ManagedTorrent, Session, SessionOptions,
};
use serde::{Deserialize, Serialize};
use tokio::sync::OnceCell;
use tokio_util::sync::CancellationToken;

/// Serializable file listing returned for selective torrent downloads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TorrentFileInfo {
    pub index: usize,
    pub path: String,
    pub size_bytes: u64,
}

/// Live telemetry snapshot emitted during a torrent transfer.
#[derive(Debug, Clone, Copy)]
pub struct TorrentProgress {
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub peers: u32,
    pub eta_secs: u64,
}

pub struct TorrentEngine {
    root_dir: PathBuf,
    session: OnceCell<Arc<Session>>,
}

impl TorrentEngine {
    #[must_use]
    pub fn new(root_dir: PathBuf) -> Self {
        Self {
            root_dir,
            session: OnceCell::new(),
        }
    }

    async fn get_session(&self) -> Result<Arc<Session>, String> {
        self.session
            .get_or_try_init(|| async {
                let _ = std::fs::create_dir_all(&self.root_dir);
                let opts = SessionOptions {
                    persistence: None,
                    ..Default::default()
                };
                Session::new_with_opts(self.root_dir.clone(), opts)
                    .await
                    .map_err(|e| format!("Failed to initialize librqbit session: {e}"))
            })
            .await
            .cloned()
    }

    /// Resolves metadata for a magnet URI or `.torrent` URL without downloading payload bytes.
    pub async fn inspect_files(&self, magnet_or_url: &str) -> Result<Vec<TorrentFileInfo>, String> {
        let session = self.get_session().await?;
        let opts = AddTorrentOptions {
            list_only: true,
            ..Default::default()
        };
        let resp = session
            .add_torrent(AddTorrent::from_url(magnet_or_url), Some(opts))
            .await
            .map_err(|e| format!("Could not inspect torrent metadata: {e}"))?;
        let AddTorrentResponse::ListOnly(info) = resp else {
            return Err("Torrent engine did not return file listing".to_string());
        };
        let mut files = Vec::new();
        for (idx, detail) in info.info.iter_file_details().enumerate() {
            let path = detail.filename.to_string();
            files.push(TorrentFileInfo {
                index: idx,
                path,
                size_bytes: detail.len,
            });
        }
        Ok(files)
    }

    /// Runs a magnet or `.torrent` transfer into `output_dir`, polling stats every `500ms`.
    pub async fn run_download(
        &self,
        magnet_or_url: &str,
        output_dir: &Path,
        only_files: Option<Vec<usize>>,
        stop_on_complete: bool,
        cancel: CancellationToken,
        mut on_progress: impl FnMut(TorrentProgress) + Send,
    ) -> Result<Option<usize>, String> {
        let session = self.get_session().await?;
        let _ = std::fs::create_dir_all(output_dir);
        let opts = AddTorrentOptions {
            output_folder: Some(output_dir.display().to_string()),
            only_files,
            overwrite: true,
            ..Default::default()
        };
        let resp = session
            .add_torrent(AddTorrent::from_url(magnet_or_url), Some(opts))
            .await
            .map_err(|e| format!("Could not add torrent: {e}"))?;
        let (torrent_id, handle): (usize, Arc<ManagedTorrent>) = match resp {
            AddTorrentResponse::Added(id, h) | AddTorrentResponse::AlreadyManaged(id, h) => (id, h),
            AddTorrentResponse::ListOnly(_) => {
                return Err("Unexpected list-only response while starting torrent".to_string());
            }
        };

        loop {
            if cancel.is_cancelled() {
                let _ = session.pause(&handle).await;
                return Err("cancelled".to_string());
            }
            let stats = handle.stats();
            let bytes_done = stats.progress_bytes;
            let bytes_total = stats.total_bytes;
            let (speed_bps, peers) = stats.live.as_ref().map_or((0u64, 0u32), |live| {
                let mbps = live.download_speed.mbps;
                let bps = (mbps * 1_000_000.0 / 8.0).max(0.0) as u64;
                let live_peers = live.snapshot.peer_stats.live;
                (bps, live_peers)
            });
            let eta_secs = if speed_bps > 0 && bytes_total > bytes_done {
                (bytes_total - bytes_done) / speed_bps
            } else {
                0
            };
            let finished = stats.finished;
            on_progress(TorrentProgress {
                bytes_done,
                bytes_total,
                speed_bps,
                peers,
                eta_secs,
            });
            if finished {
                if stop_on_complete {
                    let _ = session.pause(&handle).await;
                }
                return Ok(Some(torrent_id));
            }
            tokio::select! {
                () = cancel.cancelled() => {
                    let _ = session.pause(&handle).await;
                    return Err("cancelled".to_string());
                }
                () = tokio::time::sleep(Duration::from_millis(500)) => {}
            }
        }
    }

    pub async fn remove_torrent(&self, id: usize, delete_files: bool) {
        if let Some(session) = self.session.get() {
            let _ = session.delete(id.into(), delete_files).await;
        }
    }
}
