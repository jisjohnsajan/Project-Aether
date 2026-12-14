//! download-manager — verified HTTP downloads for all backend components.
//!
//! Guarantees per the Project Aether security section:
//! * SHA-1 / SHA-256 verification against expected hashes,
//! * expected-size verification,
//! * atomic writes (`.part` file + rename),
//! * retries with configurable count,
//! * path-traversal protection for archive-relative destinations,
//! * optional parallel fan-out via worker threads.

use aether_foundation::{AetherConfig, AetherError, Result};
use sha1::{Digest as Sha1Digest, Sha1};
use sha2::Sha256;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

// ---------------------------------------------------------------------------
// Safe path joining (anti path traversal)
// ---------------------------------------------------------------------------

/// Join `rel` (e.g. "com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar")
/// onto `base`, rejecting empty, absolute or traversal-containing inputs.
pub fn safe_join(base: &Path, rel: &str) -> Result<PathBuf> {
    if rel.is_empty() {
        return Err(AetherError::UnsafePath("empty relative path".into()));
    }
    if rel.starts_with('/') || rel.starts_with('\\') || rel.contains(':') && rel.contains('\\') {
        return Err(AetherError::UnsafePath(format!("absolute or windows path: {rel}")));
    }
    for comp in rel.split(|c| c == '/' || c == '\\') {
        if comp == ".." || comp.is_empty() && comp != rel.trim_end_matches('/') {
            // fallthrough handled below
        }
        if comp == ".." {
            return Err(AetherError::UnsafePath(format!("traversal component in: {rel}")));
        }
    }
    if rel.contains("..") {
        return Err(AetherError::UnsafePath(format!("traversal in: {rel}")));
    }
    Ok(base.join(rel))
}

/// Lowercase hex encoding.
pub fn hex_lower(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push_str(&format!("{b:02x}"));
    }
    s
}

// ---------------------------------------------------------------------------
// Downloader
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub label: String,
    pub url: String,
    pub dest: PathBuf,
    pub sha1: Option<String>,
    pub sha256: Option<String>,
    pub expected_size: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct DownloadedFile {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct Downloader {
    pub timeout_secs: u64,
    pub retries: u32,
    pub quiet: bool,
}

impl Downloader {
    pub fn from_config(c: &AetherConfig) -> Self {
        Downloader { timeout_secs: c.http_timeout_secs, retries: c.download_retries, quiet: false }
    }
}

#[cfg(feature = "http")]
impl Downloader {
    /// Fetch with retries; every attempt is fully verified before rename.
    pub fn fetch(&self, t: &DownloadTask) -> Result<DownloadedFile> {
        let mut last_err: Option<AetherError> = None;
        for attempt in 0..=self.retries {
            match self.fetch_once(t) {
                Ok(f) => return Ok(f),
                Err(e) => {
                    if !self.quiet {
                        eprintln!("  download attempt {}/{} for '{}' failed: {}", attempt + 1, self.retries + 1, t.label, e);
                    }
                    last_err = Some(e);
                }
            }
        }
        Err(last_err.unwrap_or_else(|| AetherError::Other("download failed".into())))
    }

    fn fetch_once(&self, t: &DownloadTask) -> Result<DownloadedFile> {
        let resp = ureq::get(&t.url)
            .timeout(Duration::from_secs(self.timeout_secs))
            .call()
            .map_err(|e| AetherError::Http { url: t.url.clone(), msg: e.to_string() })?;
        if resp.status() != 200 {
            return Err(AetherError::Http { url: t.url.clone(), msg: format!("status {}", resp.status()) });
        }

        if let Some(parent) = t.dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let file_name = t.dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let tmp = t.dest.parent().unwrap_or(Path::new(".")).join(format!("{file_name}.part"));

        let mut reader = resp.into_reader();
        let mut hasher1 = Sha1::new();
        let mut hasher256 = Sha256::new();
        let mut out = File::create(&tmp)?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut total: u64 = 0;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| AetherError::Http { url: t.url.clone(), msg: e.to_string() })?;
            if n == 0 {
                break;
            }
            hasher1.update(&buf[..n]);
            hasher256.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            total += n as u64;
        }
        out.flush()?;
        drop(out);

        let fail = |e: AetherError| -> AetherError {
            let _ = fs::remove_file(&tmp);
            e
        };

        if let Some(exp) = t.expected_size {
            if total != exp {
                return Err(fail(AetherError::SizeMismatch {
                    path: t.dest.display().to_string(),
                    expected: exp,
                    actual: total,
                }));
            }
        }
        if let Some(exp) = &t.sha1 {
            let got = hex_lower(&hasher1.finalize());
            if !got.eq_ignore_ascii_case(exp) {
                return Err(fail(AetherError::HashMismatch {
                    path: t.dest.display().to_string(),
                    expected: exp.clone(),
                    actual: got,
                }));
            }
        }
        if let Some(exp) = &t.sha256 {
            let got = hex_lower(&hasher256.finalize());
            if !got.eq_ignore_ascii_case(exp) {
                return Err(fail(AetherError::HashMismatch {
                    path: t.dest.display().to_string(),
                    expected: exp.clone(),
                    actual: got,
                }));
            }
        }
        fs::rename(&tmp, &t.dest)?;
        if !self.quiet {
            println!("  ok  {} ({} bytes)", t.label, total);
        }
        Ok(DownloadedFile { path: t.dest.clone(), size: total })
    }

    /// Parallel download of a task set. Results are returned in input order.
    pub fn download_all(&self, tasks: &[DownloadTask], parallel: usize) -> Vec<Result<DownloadedFile>> {
        let n = tasks.len();
        if n == 0 {
            return vec![];
        }
        let workers = parallel.max(1).min(n);
        let queue: Arc<Mutex<Vec<usize>>> = Arc::new(Mutex::new((0..n).rev().collect()));
        let results: Arc<Mutex<Vec<Option<Result<DownloadedFile>>>>> =
            Arc::new(Mutex::new((0..n).map(|_| None).collect()));
        let tasks_arc: Arc<Vec<DownloadTask>> = Arc::new(tasks.to_vec());
        let dl: Arc<Downloader> = Arc::new(self.clone());

        let mut handles = Vec::new();
        for _ in 0..workers {
            let queue = queue.clone();
            let results = results.clone();
            let tasks_arc = tasks_arc.clone();
            let dl = dl.clone();
            handles.push(std::thread::spawn(move || loop {
                let idx = match queue.lock().unwrap().pop() {
                    Some(i) => i,
                    None => break,
                };
                let r = dl.fetch(&tasks_arc[idx]);
                results.lock().unwrap()[idx] = Some(r);
            }));
        }
        for h in handles {
            let _ = h.join();
        }
        let mut guard = results.lock().unwrap();
        guard
            .iter_mut()
            .map(|r| r.take().unwrap_or_else(|| Err(AetherError::Other("worker died".into()))))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_accepts_normal_maven_paths() {
        let joined = safe_join(Path::new("/base"), "com/mojang/brigadier/1.0.17/brigadier-1.0.17.jar");
        assert!(joined.is_ok());
        assert!(joined.unwrap().ends_with("brigadier-1.0.17.jar"));
    }

    #[test]
    fn safe_join_rejects_traversal() {
        assert!(safe_join(Path::new("/base"), "../../etc/passwd").is_err());
        assert!(safe_join(Path::new("/base"), "a/../../b").is_err());
        assert!(safe_join(Path::new("/base"), "/etc/passwd").is_err());
        assert!(safe_join(Path::new("/base"), "").is_err());
    }

    #[test]
    fn hex_encoding() {
        assert_eq!(hex_lower(&[0x0f, 0xff, 0x10]), "0fff10");
    }

    #[test]
    fn downloader_config_defaults() {
        let c = AetherConfig::default();
        let d = Downloader::from_config(&c);
        assert_eq!(d.retries, 3);
        assert_eq!(d.timeout_secs, 60);
    }
}
