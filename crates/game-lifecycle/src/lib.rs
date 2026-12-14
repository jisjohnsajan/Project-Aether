//! game-lifecycle — spawn the game process, capture stdout/stderr into
//! bounded ring buffers + log files, wait with timeout, and expose exit info.
//!
//! This is the desktop development path (out-of-process JVM). The Android
//! target hosts the JVM in-process via JNI; it implements the same
//! observation semantics through `jvm-host` (see docs/ARCHITECTURE.md).

use aether_foundation::{AetherError, Result};
use game_launcher::LaunchPlan;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Bounded tail kept in memory for diagnostics.
pub const TAIL_LINES: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    Stdout,
    Stderr,
}

pub struct LaunchHandle {
    child: Mutex<Child>,
    pub stdout_tail: Arc<Mutex<VecDeque<String>>>,
    pub stderr_tail: Arc<Mutex<VecDeque<String>>>,
    pub stdout_log: PathBuf,
    pub stderr_log: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ExitInfo {
    pub code: Option<i32>,
    pub timed_out: bool,
    pub stdout_tail: Vec<String>,
    pub stderr_tail: Vec<String>,
}

/// Spawn the game as configured by `plan`; logs go to `log_dir`.
pub fn spawn(plan: &LaunchPlan, log_dir: &Path) -> Result<LaunchHandle> {
    std::fs::create_dir_all(log_dir)?;
    std::fs::create_dir_all(&plan.game_dir)?;

    let mut cmd = Command::new(&plan.java_exe);
    cmd.args(&plan.jvm_args)
        .arg(&plan.main_class)
        .args(&plan.game_args)
        .current_dir(&plan.game_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in &plan.env {
        cmd.env(k, v);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| AetherError::Other(format!("spawn {}: {e}", plan.java_exe.display())))?;

    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let stdout_tail = Arc::new(Mutex::new(VecDeque::<String>::new()));
    let stderr_tail = Arc::new(Mutex::new(VecDeque::<String>::new()));
    let stdout_log = log_dir.join("stdout.log");
    let stderr_log = log_dir.join("stderr.log");

    let streams: Vec<(Box<dyn Read + Send>, Arc<Mutex<VecDeque<String>>>, PathBuf)> = vec![
        (Box::new(stdout), stdout_tail.clone(), stdout_log.clone()),
        (Box::new(stderr), stderr_tail.clone(), stderr_log.clone()),
    ];
    for (stream, tail, log_path) in streams {
        std::thread::spawn(move || {
            let mut log_file =
                std::fs::File::options().create(true).append(true).open(&log_path).ok();
            let reader = BufReader::new(stream);
            for line in reader.lines() {
                let Ok(line) = line else { break };
                {
                    let mut t = tail.lock().unwrap();
                    if t.len() >= TAIL_LINES {
                        t.pop_front();
                    }
                    t.push_back(line.clone());
                }
                if let Some(f) = log_file.as_mut() {
                    let _ = writeln!(f, "{line}");
                }
            }
        });
    }

    Ok(LaunchHandle {
        child: Mutex::new(child),
        stdout_tail,
        stderr_tail,
        stdout_log,
        stderr_log,
    })
}

impl LaunchHandle {
    /// Last `n` lines of a stream, in order.
    pub fn tail(&self, which: Stream, n: usize) -> Vec<String> {
        let guard = match which {
            Stream::Stdout => self.stdout_tail.lock().unwrap(),
            Stream::Stderr => self.stderr_tail.lock().unwrap(),
        };
        guard.iter().rev().take(n).rev().cloned().collect()
    }

    /// Wait up to `timeout_secs`; on timeout the process is killed and
    /// `timed_out` is set (never silently abandoned).
    pub fn wait(&self, timeout_secs: u64) -> Result<ExitInfo> {
        let start = Instant::now();
        loop {
            let mut child = self.child.lock().unwrap();
            if let Some(status) = child.try_wait()? {
                let code = status.code();
                drop(child);
                return Ok(ExitInfo {
                    code,
                    timed_out: false,
                    stdout_tail: self.tail(Stream::Stdout, TAIL_LINES),
                    stderr_tail: self.tail(Stream::Stderr, TAIL_LINES),
                });
            }
            drop(child);
            if start.elapsed() > Duration::from_secs(timeout_secs) {
                let mut child = self.child.lock().unwrap();
                let _ = child.kill();
                let _ = child.wait();
                return Ok(ExitInfo {
                    code: None,
                    timed_out: true,
                    stdout_tail: self.tail(Stream::Stdout, TAIL_LINES),
                    stderr_tail: self.tail(Stream::Stderr, TAIL_LINES),
                });
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan_for(java: &str, args: &[&str], game_dir: &Path) -> LaunchPlan {
        LaunchPlan {
            java_exe: java.into(),
            jvm_args: args.iter().map(|s| s.to_string()).collect(),
            main_class: String::new(),
            game_args: vec![],
            game_dir: game_dir.to_path_buf(),
            env: vec![],
        }
    }

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lifecycle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn captures_output_and_exit_code() {
        let dir = tmp("out");
        let plan = plan_for("/bin/sh", &["-c", "echo hi-from-game; exit 3"], &dir.join("game"));
        let handle = spawn(&plan, &dir.join("logs")).unwrap();
        let exit = handle.wait(20).unwrap();
        assert_eq!(exit.code, Some(3));
        assert!(!exit.timed_out);
        assert!(exit.stdout_tail.iter().any(|l| l.contains("hi-from-game")));
        let logged = std::fs::read_to_string(dir.join("logs").join("stdout.log")).unwrap();
        assert!(logged.contains("hi-from-game"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn timeout_kills_process() {
        let dir = tmp("timeout");
        let plan = plan_for("/bin/sh", &["-c", "sleep 30"], &dir.join("game"));
        let handle = spawn(&plan, &dir.join("logs")).unwrap();
        let start = Instant::now();
        let exit = handle.wait(2).unwrap();
        assert!(exit.timed_out);
        assert_eq!(exit.code, None);
        assert!(start.elapsed() < Duration::from_secs(10));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
