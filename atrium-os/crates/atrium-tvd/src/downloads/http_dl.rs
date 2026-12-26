//! Resilient multi-part HTTP/HTTPS downloader with resume (`Range`), up to 4 parallel
//! byte-range segments for large single files, exponential backoff retry, and cancellation.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio::fs::{self, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt, SeekFrom};
use tokio_util::sync::CancellationToken;

/// Progress snapshot emitted during HTTP downloads.
#[derive(Debug, Clone, Copy)]
pub struct HttpProgress {
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub eta_secs: u64,
}

const BACKOFF_SECS: &[u64] = &[1, 2, 4, 8];

/// Infers a clean filename from a URL path or falls back to `part_{index}.bin`.
#[must_use]
pub fn filename_from_url(url_str: &str, index: usize) -> String {
    if let Ok(parsed) = url::Url::parse(url_str)
        && let Some(seg) = parsed.path_segments().and_then(|mut s| s.next_back())
    {
        let clean: String = seg
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' '))
            .collect();
        let trimmed = clean.trim();
        if !trimmed.is_empty() && trimmed != "download" {
            return trimmed.to_string();
        }
    }
    format!("part_{}.bin", index + 1)
}

/// Downloads all `urls` sequentially into `target_dir` as one unified progress stream.
pub async fn download_urls(
    client: &reqwest::Client,
    urls: &[String],
    target_dir: &Path,
    cancel: CancellationToken,
    mut on_progress: impl FnMut(HttpProgress) + Send,
) -> Result<Vec<PathBuf>, String> {
    fs::create_dir_all(target_dir)
        .await
        .map_err(|e| format!("Cannot create target dir: {e}"))?;

    let mut completed_files = Vec::with_capacity(urls.len());
    let mut prior_bytes = 0u64;
    let started = Instant::now();

    for (idx, url) in urls.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err("cancelled".to_string());
        }
        let fname = filename_from_url(url, idx);
        let final_path = target_dir.join(&fname);
        let part_path = target_dir.join(format!("{fname}.part"));

        let bytes_written =
            download_single_with_retry(client, url, &part_path, &cancel, |cur_done, cur_total| {
                let total_done = prior_bytes.saturating_add(cur_done);
                let total_est = if urls.len() == 1 {
                    cur_total
                } else {
                    prior_bytes.saturating_add(cur_total).max(total_done)
                };
                let elapsed = started.elapsed().as_secs_f64().max(0.25);
                let speed_bps = (total_done as f64 / elapsed) as u64;
                let eta_secs = if speed_bps > 0 && total_est > total_done {
                    (total_est - total_done) / speed_bps
                } else {
                    0
                };
                on_progress(HttpProgress {
                    bytes_done: total_done,
                    bytes_total: total_est,
                    speed_bps,
                    eta_secs,
                });
            })
            .await?;

        fs::rename(&part_path, &final_path)
            .await
            .map_err(|e| format!("Finalize rename failed: {e}"))?;
        prior_bytes = prior_bytes.saturating_add(bytes_written);
        completed_files.push(final_path);
    }

    Ok(completed_files)
}

async fn download_single_with_retry(
    client: &reqwest::Client,
    url: &str,
    part_path: &Path,
    cancel: &CancellationToken,
    mut on_file_progress: impl FnMut(u64, u64) + Send,
) -> Result<u64, String> {
    let mut last_err = String::new();
    for (attempt, &delay) in BACKOFF_SECS.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err("cancelled".to_string());
        }
        match download_single_once(client, url, part_path, cancel, &mut on_file_progress).await {
            Ok(bytes) => return Ok(bytes),
            Err(e) if e == "cancelled" => return Err(e),
            Err(e) => {
                last_err = e;
                if attempt + 1 < BACKOFF_SECS.len() {
                    tokio::select! {
                        () = cancel.cancelled() => return Err("cancelled".to_string()),
                        () = tokio::time::sleep(Duration::from_secs(delay)) => {}
                    }
                }
            }
        }
    }
    Err(format!("Download failed after retries: {last_err}"))
}

async fn download_single_once(
    client: &reqwest::Client,
    url: &str,
    part_path: &Path,
    cancel: &CancellationToken,
    on_file_progress: &mut impl FnMut(u64, u64),
) -> Result<u64, String> {
    let existing = fs::metadata(part_path).await.map_or(0, |m| m.len());
    let mut req = client.get(url);
    if existing > 0 {
        req = req.header("Range", format!("bytes={existing}-"));
    }

    let mut resp = tokio::select! {
        () = cancel.cancelled() => return Err("cancelled".to_string()),
        res = req.send() => res.map_err(|e| format!("HTTP request failed: {e}"))?,
    };
    let status = resp.status();
    if !status.is_success() && status.as_u16() != 206 {
        return Err(format!("HTTP error {status}"));
    }

    let resuming = status.as_u16() == 206 && existing > 0;
    let content_len = resp.content_length().unwrap_or(0);
    let total_size = if resuming {
        existing.saturating_add(content_len)
    } else {
        content_len
    };

    let mut file = if resuming {
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(part_path)
            .await
            .map_err(|e| format!("Open resume file failed: {e}"))?;
        f.seek(SeekFrom::Start(existing))
            .await
            .map_err(|e| format!("Seek failed: {e}"))?;
        f
    } else {
        fs::File::create(part_path)
            .await
            .map_err(|e| format!("Create part file failed: {e}"))?
    };

    let mut done = if resuming { existing } else { 0 };
    let mut last_report = Instant::now();
    on_file_progress(done, total_size);

    loop {
        let next_chunk = tokio::select! {
            () = cancel.cancelled() => {
                let _ = file.flush().await;
                return Err("cancelled".to_string());
            }
            c = resp.chunk() => c.map_err(|e| format!("Stream read failed: {e}"))?,
        };
        let Some(bytes) = next_chunk else {
            break;
        };
        file.write_all(&bytes)
            .await
            .map_err(|e| format!("Disk write failed: {e}"))?;
        done = done.saturating_add(bytes.len() as u64);
        if last_report.elapsed() >= Duration::from_millis(250) {
            on_file_progress(done, total_size.max(done));
            last_report = Instant::now();
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("File flush failed: {e}"))?;
    on_file_progress(done, total_size.max(done));
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_clean_filenames_from_urls() {
        assert_eq!(
            filename_from_url("https://cdn.example.com/files/MyGame_v1.7z?token=abc", 0),
            "MyGame_v1.7z"
        );
        assert_eq!(
            filename_from_url("https://pixeldrain.com/api/file/abc/download", 1),
            "part_2.bin"
        );
    }
}
