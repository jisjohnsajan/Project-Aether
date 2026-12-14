//! aether-core — shared foundation for the Project Aether backend.
//!
//! Contents:
//! * `AetherError`   — error model shared by every crate.
//! * `AetherPaths`   — on-disk layout (versions, libraries, assets, natives, runtimes, logs).
//! * `AetherConfig`  — persisted runtime configuration with safe defaults.
//! * `Platform`      — OS/arch model used to evaluate Mojang metadata rules.
//! * Device performance tiers per the Project Aether low-end specification
//!   (3 GB / 4 GB / 6 GB targets).
//! * Minimal file logger (no external dependency).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

pub const AETHER_VERSION: &str = "0.1.0";
pub const LAUNCHER_NAME: &str = "aether-backend";

// ---------------------------------------------------------------------------
// Error model
// ---------------------------------------------------------------------------

#[derive(Debug, thiserror::Error)]
pub enum AetherError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("http error for {url}: {msg}")]
    Http { url: String, msg: String },

    #[error("hash mismatch for {path}: expected {expected}, got {actual}")]
    HashMismatch { path: String, expected: String, actual: String },

    #[error("size mismatch for {path}: expected {expected} bytes, got {actual}")]
    SizeMismatch { path: String, expected: u64, actual: u64 },

    #[error("version not found in manifest: {0}")]
    VersionNotFound(String),

    #[error("no compatible Java runtime installed (need component {component}, major {required})")]
    NoRuntime { component: String, required: u32 },

    #[error("unsupported platform or feature: {0}")]
    Unsupported(String),

    #[error("launch failed with exit code {code}")]
    LaunchFailed { code: i32 },

    #[error("unsafe path rejected: {0}")]
    UnsafePath(String),

    #[error("archive error: {0}")]
    Archive(String),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, AetherError>;

// ---------------------------------------------------------------------------
// Platform model (used to evaluate Mojang metadata rules)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsName {
    Linux,
    Windows,
    Osx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    X86,
    X86_64,
    Aarch64,
    Arm32,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    pub os: OsName,
    pub arch: Arch,
}

impl Platform {
    pub fn current() -> Self {
        let os = if cfg!(target_os = "linux") {
            OsName::Linux
        } else if cfg!(target_os = "windows") {
            OsName::Windows
        } else if cfg!(target_os = "macos") {
            OsName::Osx
        } else {
            OsName::Linux
        };
        let arch = if cfg!(target_arch = "x86_64") {
            Arch::X86_64
        } else if cfg!(target_arch = "x86") {
            Arch::X86
        } else if cfg!(target_arch = "aarch64") {
            Arch::Aarch64
        } else if cfg!(target_arch = "arm") {
            Arch::Arm32
        } else {
            Arch::Other
        };
        Platform { os, arch }
    }

    /// Android model: Mojang metadata treats Android like Linux for rule purposes;
    /// ABI and bionic-libc constraints are handled by the platform layer
    /// (see docs/ABI_COMPATIBILITY.md).
    pub fn android(arch: Arch) -> Self {
        Platform { os: OsName::Linux, arch }
    }

    pub fn mojang_os(&self) -> &'static str {
        match self.os {
            OsName::Linux => "linux",
            OsName::Windows => "windows",
            OsName::Osx => "osx",
        }
    }

    pub fn arch_label(&self) -> &'static str {
        match self.arch {
            Arch::X86 => "x86",
            Arch::X86_64 => "x86_64",
            Arch::Aarch64 => "aarch64",
            Arch::Arm32 => "arm32",
            Arch::Other => "other",
        }
    }

    /// Mojang rules use `arch` values: "x86" (32-bit x86 only), "arm64", "amd64"/"x86_64".
    pub fn matches_rule_arch(&self, rule_arch: &str) -> bool {
        match rule_arch {
            "x86" => self.arch == Arch::X86,
            "amd64" | "x86_64" | "x64" => self.arch == Arch::X86_64,
            "arm64" | "aarch64" => self.arch == Arch::Aarch64,
            _ => false,
        }
    }
}

// ---------------------------------------------------------------------------
// On-disk layout
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AetherPaths {
    pub root: PathBuf,
}

impl AetherPaths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        AetherPaths { root: root.into() }
    }

    /// Default data root: `$AETHER_HOME` or `./aether-data`.
    pub fn from_env() -> Self {
        let r = std::env::var("AETHER_HOME").unwrap_or_else(|_| "aether-data".to_string());
        Self::new(r)
    }

    pub fn ensure(&self) -> Result<()> {
        for d in self.dirs() {
            fs::create_dir_all(d)?;
        }
        Ok(())
    }

    fn dirs(&self) -> Vec<PathBuf> {
        vec![
            self.root.clone(),
            self.root.join("versions"),
            self.root.join("libraries"),
            self.assets_root().join("indexes"),
            self.assets_root().join("objects"),
            self.root.join("instances"),
            self.root.join("logs"),
            self.runtimes(),
        ]
    }

    pub fn libraries(&self) -> PathBuf {
        self.root.join("libraries")
    }
    pub fn assets_root(&self) -> PathBuf {
        self.root.join("assets")
    }
    pub fn asset_index(&self, id: &str) -> PathBuf {
        self.assets_root().join("indexes").join(format!("{id}.json"))
    }
    pub fn asset_object(&self, hash: &str) -> PathBuf {
        self.assets_root().join("objects").join(&hash[..2]).join(hash)
    }
    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.root.join("versions").join(id)
    }
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.jar"))
    }
    pub fn version_json(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.json"))
    }
    pub fn natives_dir(&self, id: &str) -> PathBuf {
        self.version_dir(id).join("natives")
    }
    pub fn instance_dir(&self, id: &str) -> PathBuf {
        self.root.join("instances").join(id)
    }
    pub fn runtimes(&self) -> PathBuf {
        self.root.join("runtimes")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AetherConfig {
    pub parallel_downloads: usize,
    pub http_timeout_secs: u64,
    pub download_retries: u32,
    pub manifest_url: String,
    pub libraries_fallback_url: String,
    pub resources_url: String,
    /// None = auto-detect from device RAM (Android); Some = pinned tier.
    pub device_tier: Option<DeviceTier>,
}

impl Default for AetherConfig {
    fn default() -> Self {
        AetherConfig {
            parallel_downloads: 4,
            http_timeout_secs: 60,
            download_retries: 3,
            manifest_url: "https://piston-meta.mojang.com/mc/game/version_manifest.json".into(),
            libraries_fallback_url: "https://libraries.minecraft.net/".into(),
            resources_url: "https://resources.download.minecraft.net/".into(),
            device_tier: None,
        }
    }
}

impl AetherConfig {
    pub fn load(paths: &AetherPaths) -> Self {
        let p = paths.root.join("config.json");
        match fs::read_to_string(&p) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self, paths: &AetherPaths) -> Result<()> {
        fs::create_dir_all(&paths.root)?;
        fs::write(paths.root.join("config.json"), serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Device performance tiers (Project Aether low-end specification)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceTier {
    /// 3 GB physical RAM — the minimum target device.
    Low3Gb,
    /// 4 GB physical RAM — recommended baseline.
    Mid4Gb,
    /// 6 GB or more.
    High6Gb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CacheLevel {
    Reduced,
    Normal,
    Full,
}

#[derive(Debug, Clone)]
pub struct PerformanceProfile {
    pub tier: DeviceTier,
    /// (min, max) target FPS.
    pub target_fps_range: (u32, u32),
    /// Frame budget for the minimum target, in milliseconds.
    pub frame_budget_ms: f32,
    /// (min, max) chunk render distance.
    pub render_distance_range: (u8, u8),
    /// Preferred chunk render distance.
    pub preferred_render_distance: u8,
    /// (min, max) simulation distance.
    pub simulation_distance_range: (u8, u8),
    /// JVM maximum heap size for the game, in MB.
    pub jvm_heap_mb: u32,
    /// Adaptive internal render resolution.
    pub adaptive_resolution: bool,
    pub background_caching: CacheLevel,
}

impl DeviceTier {
    pub fn from_total_ram_mb(mb: u64) -> Self {
        if mb < 3500 {
            DeviceTier::Low3Gb
        } else if mb < 5500 {
            DeviceTier::Mid4Gb
        } else {
            DeviceTier::High6Gb
        }
    }

    pub fn profile(&self) -> PerformanceProfile {
        match self {
            DeviceTier::Low3Gb => PerformanceProfile {
                tier: *self,
                target_fps_range: (30, 30),
                frame_budget_ms: frame_budget_ms(30),
                render_distance_range: (6, 8),
                preferred_render_distance: 8,
                simulation_distance_range: (4, 5),
                jvm_heap_mb: 1024,
                adaptive_resolution: true,
                background_caching: CacheLevel::Reduced,
            },
            DeviceTier::Mid4Gb => PerformanceProfile {
                tier: *self,
                target_fps_range: (30, 45),
                frame_budget_ms: frame_budget_ms(30),
                render_distance_range: (8, 8),
                preferred_render_distance: 8,
                simulation_distance_range: (5, 6),
                jvm_heap_mb: 1536,
                adaptive_resolution: true,
                background_caching: CacheLevel::Normal,
            },
            DeviceTier::High6Gb => PerformanceProfile {
                tier: *self,
                target_fps_range: (60, 120),
                frame_budget_ms: frame_budget_ms(60),
                render_distance_range: (12, 16),
                preferred_render_distance: 12,
                simulation_distance_range: (6, 8),
                jvm_heap_mb: 2048,
                adaptive_resolution: false,
                background_caching: CacheLevel::Full,
            },
        }
    }
}

/// Frame-time budget per the specification: 30 FPS ≈ 33.3 ms, 60 ≈ 16.7, 120 ≈ 8.3.
pub fn frame_budget_ms(fps: u32) -> f32 {
    1000.0 / fps as f32
}

// ---------------------------------------------------------------------------
// Minimal file logger
// ---------------------------------------------------------------------------

static LOG_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn init_logging(path: PathBuf) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut guard = LOG_FILE.lock().unwrap();
    *guard = Some(path);
    Ok(())
}

fn append_log(level: &str, msg: &str) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("[unix={ts}] [{level}] {msg}\n");
    let guard = LOG_FILE.lock().unwrap();
    if let Some(path) = guard.as_ref() {
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

pub fn log_info(msg: &str) {
    append_log("INFO", msg);
}
pub fn log_warn(msg: &str) {
    append_log("WARN", msg);
}
pub fn log_error(msg: &str) {
    append_log("ERROR", msg);
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("aether-core-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn tier_from_ram_matches_spec() {
        assert_eq!(DeviceTier::from_total_ram_mb(2048), DeviceTier::Low3Gb);
        assert_eq!(DeviceTier::from_total_ram_mb(3072), DeviceTier::Low3Gb);
        assert_eq!(DeviceTier::from_total_ram_mb(4096), DeviceTier::Mid4Gb);
        assert_eq!(DeviceTier::from_total_ram_mb(6144), DeviceTier::High6Gb);
        assert_eq!(DeviceTier::from_total_ram_mb(8192), DeviceTier::High6Gb);
    }

    #[test]
    fn low_end_profile_matches_spec() {
        let p = DeviceTier::Low3Gb.profile();
        assert_eq!(p.target_fps_range, (30, 30));
        assert_eq!(p.render_distance_range, (6, 8));
        assert_eq!(p.preferred_render_distance, 8);
        assert_eq!(p.simulation_distance_range, (4, 5));
        assert_eq!(p.jvm_heap_mb, 1024);
        assert!(p.adaptive_resolution);
        assert_eq!(p.background_caching, CacheLevel::Reduced);
        assert!((p.frame_budget_ms - 33.3).abs() < 0.1);
    }

    #[test]
    fn frame_budgets_match_spec() {
        assert!((frame_budget_ms(30) - 33.3).abs() < 0.1);
        assert!((frame_budget_ms(60) - 16.7).abs() < 0.1);
        assert!((frame_budget_ms(120) - 8.3).abs() < 0.1);
    }

    #[test]
    fn platform_rule_arch_matching() {
        let linux64 = Platform { os: OsName::Linux, arch: Arch::X86_64 };
        assert!(linux64.matches_rule_arch("x86_64"));
        assert!(linux64.matches_rule_arch("amd64"));
        assert!(!linux64.matches_rule_arch("x86")); // "x86" rules are 32-bit only
        assert!(!linux64.matches_rule_arch("arm64"));

        let android_arm64 = Platform::android(Arch::Aarch64);
        assert_eq!(android_arm64.mojang_os(), "linux");
        assert!(android_arm64.matches_rule_arch("arm64"));
    }

    #[test]
    fn paths_layout() {
        let root = tmpdir("paths");
        let paths = AetherPaths::new(&root);
        paths.ensure().unwrap();
        assert!(paths.libraries().is_dir());
        assert!(paths.version_dir("1.20.4").starts_with(&root));
        assert!(paths
            .asset_object("0123456789abcdef")
            .ends_with("objects/01/0123456789abcdef"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn config_roundtrip() {
        let root = tmpdir("config");
        let paths = AetherPaths::new(&root);
        let mut cfg = AetherConfig::default();
        cfg.parallel_downloads = 8;
        cfg.save(&paths).unwrap();
        let loaded = AetherConfig::load(&paths);
        assert_eq!(loaded, cfg);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn logger_writes_lines() {
        let root = tmpdir("log");
        let log_path = root.join("aether.log");
        init_logging(log_path.clone()).unwrap();
        log_info("hello aether");
        log_error("boom");
        let content = fs::read_to_string(&log_path).unwrap();
        assert!(content.contains("[INFO] hello aether"));
        assert!(content.contains("[ERROR] boom"));
        let _ = fs::remove_dir_all(&root);
    }
}
