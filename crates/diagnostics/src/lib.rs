//! diagnostics — crash analysis and report generation for game launches.
//!
//! The backend never hides failures: every non-zero exit, timeout or
//! recognized error signature produces a structured crash report (JSON, for
//! tooling) plus a human-readable text report, both written next to the
//! captured stdout/stderr logs.

use aether_foundation::Result;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct CrashReport {
    pub timestamp_unix: u64,
    pub version: String,
    pub java_runtime: String,
    pub renderer: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub suspected_causes: Vec<String>,
    pub stdout_tail: Vec<String>,
    pub stderr_tail: Vec<String>,
    /// Tail of the game's own log4j log (logs/latest.log), when present.
    pub game_log_tail: Vec<String>,
}

/// Heuristic cause analysis over captured output. Deliberately conservative:
/// unknown failures are reported as unknown, never guessed.
pub fn analyze_exit(
    code: Option<i32>,
    timed_out: bool,
    stdout_tail: &[String],
    stderr_tail: &[String],
) -> Vec<String> {
    let mut causes: Vec<String> = Vec::new();
    // Whether any *specific* failure signature was recognized (vs. a generic
    // exit code / timeout only, which still needs an "unknown" marker).
    let mut specific = false;
    let combined = format!(
        "{}\n{}",
        stdout_tail.join("\n"),
        stderr_tail.join("\n")
    )
    .to_lowercase();

    if timed_out {
        causes.push("process timed out and was killed by the backend".to_string());
    }
    if let Some(c) = code {
        match c {
            0 => {}
            134 => {
                causes.push("SIGABRT (native abort) - native library crash".to_string());
                specific = true;
            }
            139 => {
                causes.push("SIGSEGV - segmentation fault in native code".to_string());
                specific = true;
            }
            137 => {
                causes.push("SIGKILL - process killed (OOM killer or external)".to_string());
                specific = true;
            }
            other => causes.push(format!("exit code {other}")),
        }
    }
    if combined.contains("glfw error") || combined.contains("failed to create window") || combined.contains("glfw init") {
        causes.push(
            "GLFW/display initialization failed (expected on headless systems without a display server)".to_string(),
        );
        specific = true;
    }
    if combined.contains("x11: failed to open display") || combined.contains("cannot open display") {
        causes.push("no X11/Wayland display available to the game process".to_string());
        specific = true;
    }
    if combined.contains("unsupportedclassversionerror") {
        causes.push(
            "Java runtime is incompatible with the game classes (class file version mismatch)".to_string(),
        );
        specific = true;
    }
    if combined.contains("outofmemoryerror") {
        causes.push("Java heap exhausted (OutOfMemoryError) - increase -Xmx".to_string());
        specific = true;
    }
    if combined.contains("noclassdeffounderror") || combined.contains("classnotfoundexception") {
        causes.push(
            "classpath/library problem (NoClassDefFoundError or ClassNotFoundException)".to_string(),
        );
        specific = true;
    }
    if combined.contains("unsatisfiedlinkerror") {
        causes.push(
            "native library load failure (UnsatisfiedLinkError) - check natives extraction".to_string(),
        );
        specific = true;
    }
    if !specific {
        causes.push("unknown - inspect the full logs".to_string());
    }
    causes
}

pub fn build_report(
    version: &str,
    java_runtime: &str,
    renderer: &str,
    exit_code: Option<i32>,
    timed_out: bool,
    stdout_tail: Vec<String>,
    stderr_tail: Vec<String>,
    game_log_tail: Vec<String>,
) -> CrashReport {
    let suspected_causes = analyze_exit(exit_code, timed_out, &stdout_tail, &stderr_tail);
    CrashReport {
        timestamp_unix: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        version: version.to_string(),
        java_runtime: java_runtime.to_string(),
        renderer: renderer.to_string(),
        exit_code,
        timed_out,
        suspected_causes,
        stdout_tail,
        stderr_tail,
        game_log_tail,
    }
}

pub fn to_text(r: &CrashReport) -> String {
    let mut s = String::new();
    s.push_str("PROJECT AETHER CRASH REPORT\n");
    s.push_str("===========================\n");
    s.push_str(&format!("version       : {}\n", r.version));
    s.push_str(&format!("java runtime  : {}\n", r.java_runtime));
    s.push_str(&format!("renderer      : {}\n", r.renderer));
    s.push_str(&format!("exit code     : {:?}{}\n", r.exit_code, if r.timed_out { " (timed out)" } else { "" }));
    s.push_str(&format!("timestamp     : {}\n", r.timestamp_unix));
    s.push_str("\nsuspected causes:\n");
    for c in &r.suspected_causes {
        s.push_str(&format!("  * {c}\n"));
    }
    s.push_str("\nstdout tail:\n");
    for l in r.stdout_tail.iter().rev().take(30).rev() {
        s.push_str(&format!("  {l}\n"));
    }
    s.push_str("\nstderr tail:\n");
    for l in r.stderr_tail.iter().rev().take(30).rev() {
        s.push_str(&format!("  {l}\n"));
    }
    if !r.game_log_tail.is_empty() {
        s.push_str("\ngame log (latest.log) tail:\n");
        for l in r.game_log_tail.iter().rev().take(30).rev() {
            s.push_str(&format!("  {l}\n"));
        }
    }
    s
}

/// Write `crash-report.json` + `crash-report.txt` into `dir`.
pub fn write_reports(dir: &Path, r: &CrashReport) -> Result<(PathBuf, PathBuf)> {
    fs::create_dir_all(dir)?;
    let json_path = dir.join("crash-report.json");
    let txt_path = dir.join("crash-report.txt");
    fs::write(&json_path, serde_json::to_vec_pretty(r)?)?;
    fs::write(&txt_path, to_text(r))?;
    Ok((json_path, txt_path))
}

/// Read the tail of a log file (game's own latest.log), n lines.
pub fn file_tail(path: &Path, n: usize) -> Vec<String> {
    match fs::read_to_string(path) {
        Ok(s) => {
            let lines: Vec<&str> = s.lines().collect();
            let start = lines.len().saturating_sub(n);
            lines[start..].iter().map(|l| l.to_string()).collect()
        }
        Err(_) => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_glfw_headless_failure() {
        let out = vec!["[Render thread/INFO]: Backend library: LWJGL version 3.3.2".to_string()];
        let err = vec![
            "Exception in thread \"Render thread\" java.lang.IllegalStateException: GLFW init failed".to_string(),
        ];
        let causes = analyze_exit(Some(1), false, &out, &err);
        assert!(causes.iter().any(|c| c.contains("GLFW/display")));
    }

    #[test]
    fn detects_class_version_and_native_signals() {
        let err = vec!["java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main".to_string()];
        let causes = analyze_exit(Some(1), false, &[], &err);
        assert!(causes.iter().any(|c| c.contains("class file version")));

        let causes = analyze_exit(Some(139), false, &[], &[]);
        assert!(causes.iter().any(|c| c.contains("SIGSEGV")));

        let causes = analyze_exit(None, true, &[], &[]);
        assert!(causes.iter().any(|c| c.contains("timed out")));
    }

    #[test]
    fn unknown_is_reported_as_unknown() {
        let causes = analyze_exit(Some(1), false, &["weird".to_string()], &[]);
        assert!(causes.iter().any(|c| c.contains("unknown")));
    }

    #[test]
    fn report_write_roundtrip() {
        let dir = std::env::temp_dir().join(format!("diag-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let r = build_report(
            "1.20.4",
            "OpenJDK 21 (PATH)",
            "headless (desktop smoke)",
            Some(1),
            false,
            vec!["out line".to_string()],
            vec!["GLFW init failed".to_string()],
            vec![],
        );
        let (json, txt) = write_reports(&dir, &r).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&fs::read_to_string(&json).unwrap()).unwrap();
        assert_eq!(parsed["version"], "1.20.4");
        let txt_content = fs::read_to_string(&txt).unwrap();
        assert!(txt_content.contains("CRASH REPORT"));
        assert!(txt_content.contains("GLFW"));
        let _ = fs::remove_dir_all(&dir);
    }
}
