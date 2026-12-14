//! # aether-logging
//!
//! Structured diagnostic logging (MTS-001 section 12: "Keep diagnostics
//! free of sensitive information").
//!
//! Guarantees this crate gives the rest of the workspace:
//!
//! 1. [`init`] installs a `tracing-subscriber` printing compact events to
//!    stdout, and (optionally) opens a rotating log file used by
//!    [`diag_line`]. Failing to initialize logging never crashes the app,
//!    and calling `init` twice is a no-op (returns `false`).
//! 2. [`Secret`] makes credential values provably non-printable: both
//!    `Debug` and `Display` render `[REDACTED]`, so a stray `tracing::info!`
//!    of a token cannot leak it.
//!
//! Tokens and passwords must be wrapped in `Secret` at the boundary where
//! they enter the process (auth flows); reviewers enforce that.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// A credential value that can never be printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret<T>(T);

impl<T> Secret<T> {
    pub fn new(value: T) -> Self {
        Secret(value)
    }

    /// Read the inner value; use only to call the auth API, never to log.
    pub fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> std::fmt::Debug for Secret<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret([REDACTED])")
    }
}

impl<T> std::fmt::Display for Secret<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl<T> From<T> for Secret<T> {
    fn from(value: T) -> Self {
        Secret(value)
    }
}

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;
const KEEP_ROTATED: usize = 2;

/// Append-only log file with size-based rotation (`.log.1`, `.log.2`).
struct RotatingFile {
    path: PathBuf,
    file: File,
    written: u64,
}

impl RotatingFile {
    fn open(path: PathBuf) -> std::io::Result<Self> {
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let written = file.metadata()?.len();
        Ok(RotatingFile { path, file, written })
    }

    fn write_line(&mut self, line: &str) -> std::io::Result<()> {
        if self.written > MAX_LOG_BYTES {
            let _ = self.file.sync_all();
            // rotate .log.1 -> .log.2, then .log -> .log.1 (best effort)
            for i in (1..KEEP_ROTATED).rev() {
                let from = self.rotated(i);
                let to = self.rotated(i + 1);
                let _ = std::fs::rename(&from, &to);
            }
            let _ = std::fs::rename(&self.path, self.rotated(1));
            if let Ok(f) = OpenOptions::new().create(true).append(true).open(&self.path) {
                self.file = f;
                self.written = 0;
            }
        }
        self.file.write_all(line.as_bytes())?;
        self.file.write_all(b"\n")?;
        self.written += line.len() as u64 + 1;
        Ok(())
    }

    fn rotated(&self, n: usize) -> PathBuf {
        let mut p = self.path.clone().into_os_string();
        p.push(format!(".{n}"));
        PathBuf::from(p)
    }
}

fn file_sink() -> &'static Mutex<Option<RotatingFile>> {
    static SINK: OnceLock<Mutex<Option<RotatingFile>>> = OnceLock::new();
    SINK.get_or_init(|| Mutex::new(None))
}

/// Install the global tracing subscriber (stdout) and open the rotating
/// log file when `log_dir` is given. Never fails the app: on file errors
/// logging continues to stdout only. Returns `true` when this call
/// installed the global subscriber.
pub fn init(log_dir: Option<&Path>) -> bool {
    if let Some(dir) = log_dir {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(f) = RotatingFile::open(dir.join("aether.log")) {
            if let Ok(mut guard) = file_sink().lock() {
                if guard.is_none() {
                    *guard = Some(f);
                }
            }
        }
    }

    use tracing_subscriber::fmt;
    let result = fmt()
        .with_thread_names(false)
        .with_target(true)
        .with_writer(std::io::stdout)
        .with_max_level(tracing::Level::INFO)
        .try_init();
    matches!(result, Ok(()))
}

/// Write one plain diagnostic line to stdout and the rotating file sink
/// (opened by [`init`], or `fallback_dir` when init was not given one).
/// Used by the CLI and the FFI layer where a plain line beats event
/// plumbing. Never panics.
pub fn diag_line(fallback_dir: Option<&Path>, line: &str) {
    let _ = std::io::stdout().write_all(format!("{line}\n").as_bytes());
    let mut guard = match file_sink().lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(file) = guard.as_mut() {
        let _ = file.write_line(line);
    } else if let Some(dir) = fallback_dir {
        let _ = OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("aether.log"))
            .and_then(|mut f| f.write_all(format!("{line}\n").as_bytes()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_never_printable() {
        let token = Secret::new("Bearer abcdef123456");
        assert_eq!(format!("{token}"), "[REDACTED]");
        assert_eq!(format!("{token:?}"), "Secret([REDACTED])");
        assert_eq!(token.expose(), &"Bearer abcdef123456".to_string());
    }

    #[test]
    fn secret_json_is_redacted_too() {
        let redacted = serde_json::json!({ "token": format!("{}", Secret::new("xyz")) });
        assert_eq!(redacted["token"], "[REDACTED]");
    }

    #[test]
    fn diag_line_writes_to_fallback_dir() {
        let dir = std::env::temp_dir().join("aether-logging-tests-diag");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        diag_line(Some(&dir), "hello diagnostics");
        let text = std::fs::read_to_string(dir.join("aether.log")).unwrap();
        assert!(text.contains("hello diagnostics"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
