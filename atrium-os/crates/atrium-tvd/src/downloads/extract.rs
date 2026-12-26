//! Automatic archive extraction (`7zz`/`7z` and `unrar`) with live percentage
//! parsing and post-extraction game executable auto-detection.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

/// Finds extractable root archives inside `dir` (ignoring `.part2.rar`, `.002`, etc.).
#[must_use]
pub fn find_root_archives(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let is_part_continuation = (name.contains(".part")
            && name.ends_with(".rar")
            && !name.ends_with(".part1.rar")
            && !name.ends_with(".part01.rar")
            && !name.ends_with(".part001.rar"))
            || (name.len() > 4
                && name
                    .rsplit('.')
                    .next()
                    .is_some_and(|ext| ext.len() == 3 && ext.bytes().all(|b| b.is_ascii_digit()))
                && !name.ends_with(".001"));
        if is_part_continuation {
            continue;
        }
        if name.ends_with(".7z")
            || name.ends_with(".zip")
            || name.ends_with(".rar")
            || name.ends_with(".001")
        {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// Parses percentage integers (`0..=100`) emitted by `7zz`/`7z -bsp1` or `unrar`.
#[must_use]
pub fn parse_extract_percent(chunk: &str) -> Option<u8> {
    let mut latest = None;
    for part in chunk.split(['\r', '\n', ' ']) {
        let trimmed = part.trim();
        if let Some(num_str) = trimmed.strip_suffix('%')
            && let Ok(val) = num_str.trim().parse::<u8>()
            && val <= 100
        {
            latest = Some(val);
        }
    }
    latest
}

fn find_binary(names: &[&str]) -> Option<String> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some((*name).to_string());
            }
        }
    }
    None
}

/// Extracts `archive_path` into `dest_dir`, calling `on_pct(0..=100)` as progress arrives.
pub async fn extract_archive(
    archive_path: &Path,
    dest_dir: &Path,
    mut on_pct: impl FnMut(u8) + Send,
) -> Result<(), String> {
    let low = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let dest_str = dest_dir.display().to_string();
    let arch_str = archive_path.display().to_string();

    let mut cmd = if low.ends_with(".rar") {
        if let Some(unrar) = find_binary(&["unrar"]) {
            let mut c = Command::new(unrar);
            c.args(["x", "-o+", "-y", &arch_str, &format!("{dest_str}/")]);
            c
        } else if let Some(sevenz) = find_binary(&["7zz", "7z"]) {
            let mut c = Command::new(sevenz);
            c.args(["x", "-y", "-bsp1", &format!("-o{dest_str}"), &arch_str]);
            c
        } else {
            return Err("Neither unrar nor 7zz/7z is installed for .rar extraction".to_string());
        }
    } else if let Some(sevenz) = find_binary(&["7zz", "7z"]) {
        let mut c = Command::new(sevenz);
        c.args(["x", "-y", "-bsp1", &format!("-o{dest_str}"), &arch_str]);
        c
    } else {
        return Err("7zz/7z is not installed for archive extraction".to_string());
    };

    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Failed to spawn extractor: {e}"))?;

    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout);
        let mut buf = [0u8; 512];
        loop {
            match reader.read(&mut buf).await {
                Ok(0) => break,
                Ok(n) => {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    if let Some(pct) = parse_extract_percent(&text) {
                        on_pct(pct);
                    }
                }
                Err(_) => break,
            }
        }
    }

    let mut stderr_tail = String::new();
    if let Some(stderr) = child.stderr.take() {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            stderr_tail = line;
        }
    }

    let status = child
        .wait()
        .await
        .map_err(|e| format!("Extractor wait error: {e}"))?;
    if !status.success() {
        return Err(if stderr_tail.is_empty() {
            format!("Extraction exited with status {status}")
        } else {
            format!("Extraction failed: {stderr_tail}")
        });
    }
    on_pct(100);
    Ok(())
}

const EXCLUDED_EXE_SUBSTRINGS: &[&str] = &[
    "unins",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "directx",
    "crashreporter",
    "unitycrashhandler",
    "redist",
    "dotnet",
    "physx",
    "setup",
];

/// Recursively scans up to 3 levels under `root` for probable game executables.
#[must_use]
pub fn detect_game_executables(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    walk_executables(root, root, 0, &mut found);
    found.sort();
    found.truncate(8);
    found
}

fn walk_executables(base: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_executables(base, &path, depth + 1, out);
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if EXCLUDED_EXE_SUBSTRINGS.iter().any(|bad| name.contains(bad)) {
            continue;
        }
        let is_exe = name.ends_with(".exe");
        let is_elf = !is_exe && looks_like_executable_elf(&path);
        if is_exe || is_elf {
            let rel = path
                .strip_prefix(base)
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| path.display().to_string());
            out.push(rel);
        }
    }
}

fn looks_like_executable_elf(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Ok(meta) = fs::metadata(path) else {
            return false;
        };
        if meta.permissions().mode() & 0o111 == 0 {
            return false;
        }
    }
    let Ok(mut f) = fs::File::open(path) else {
        return false;
    };
    let mut magic = [0u8; 4];
    use std::io::Read;
    f.read_exact(&mut magic).is_ok() && magic == [0x7f, b'E', b'L', b'F']
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_7z_and_unrar_percent_lines() {
        assert_eq!(parse_extract_percent("  0% - game.bin\r  42% 3"), Some(42));
        assert_eq!(parse_extract_percent("Extracting  foo.pak  87%"), Some(87));
        assert_eq!(parse_extract_percent("100%"), Some(100));
        assert_eq!(parse_extract_percent("no progress here"), None);
    }

    #[test]
    fn finds_root_archives_and_filters_helper_exes() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = std::env::temp_dir().join(format!("atrium_extract_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp)?;
        fs::write(tmp.join("game.part1.rar"), b"r1")?;
        fs::write(tmp.join("game.part2.rar"), b"r2")?;
        fs::write(tmp.join("bonus.7z"), b"7z")?;
        let roots = find_root_archives(&tmp);
        assert_eq!(roots.len(), 2);

        fs::write(tmp.join("Game.exe"), b"mz")?;
        fs::write(tmp.join("unins000.exe"), b"mz")?;
        fs::write(tmp.join("vcredist_x64.exe"), b"mz")?;
        let exes = detect_game_executables(&tmp);
        assert_eq!(exes, vec!["Game.exe"]);
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }
}
