//! # aether-core
//!
//! Application orchestration (MTS-001 Layer C): one [`AetherApp`] wires
//! together storage, settings, worlds, control profiles, the engine
//! manager and performance telemetry, and exposes the operation set the
//! mobile frontends use through the C ABI (`aether-ffi`).
//!
//! Design invariants:
//! * **Offline-friendly**: opening the app, browsing worlds and settings
//!   never touches the network; only game-file installation and account
//!   features do (MTS-001 section 10).
//! * **No silent fallbacks**: an unavailable engine or incompatible
//!   configuration surfaces as a typed error the UI must show.
//! * **No crashes on corrupt data**: malformed settings or world sidecars
//!   degrade to defaults/ignored entries with a logged warning.

use aether_api::{
    EngineError, EngineEvent, EngineId, EngineInfo, GameSession, InputEvent, SessionMode,
};
use aether_controls::{ControlProfile, ControlProfileStore, ControlsError};
use aether_engine_manager::{EngineManager, EventForwarder};
use aether_performance::{FrameTimeRecorder, PerfSnapshot};
use aether_settings::{Settings, SettingsError};
use aether_storage::StorageRoot;
use aether_world_manager::{GameMode, WorldDescriptor, WorldError, WorldRegistry};
use horizon_adapter::HorizonAdapter;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("settings: {0}")]
    Settings(#[from] SettingsError),
    #[error("world: {0}")]
    World(#[from] WorldError),
    #[error("controls: {0}")]
    Controls(#[from] ControlsError),
    #[error("engine: {0}")]
    Engine(#[from] EngineError),
    #[error("io: {0}")]
    Io(String),
    #[error("invalid argument: {0}")]
    InvalidArg(String),
}

/// The `create_json` payload of `aether_create_world`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CreateWorldRequest {
    pub name: String,
    #[serde(default = "default_game_mode")]
    pub game_mode: GameMode,
    #[serde(default)]
    pub seed: Option<i64>,
}

fn default_game_mode() -> GameMode {
    GameMode::Survival
}

/// The `doctor` report (FFI: `aether_doctor`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DoctorReport {
    pub version: String,
    pub abi_version: u32,
    pub os: String,
    pub arch: String,
    /// Linux reads /proc/meminfo; elsewhere `null`.
    pub memory: Option<MemoryInfo>,
    pub storage: StorageReport,
    pub settings_valid: bool,
    pub worlds_count: usize,
    pub engines: Vec<EngineInfo>,
    /// false until the Horizon upstream is vendored (M2).
    pub native_engine_bundled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryInfo {
    pub total_kb: u64,
    pub available_kb: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StorageReport {
    pub root: String,
    pub used_bytes: u64,
}

/// The application shell.
pub struct AetherApp {
    root: StorageRoot,
    settings: Settings,
    worlds: WorldRegistry,
    profiles: ControlProfileStore,
    engines: EngineManager,
    /// Frame-time telemetry fed from engine Frame events.
    perf: Arc<Mutex<FrameTimeRecorder>>,
    /// External callback installed by the FFI layer (session start).
    external_forwarder: Arc<Mutex<Option<EventForwarder>>>,
    /// Render distance of the active session (session override),
    /// reported by perf_snapshot while a session is live.
    active_render_distance: Option<u8>,
}

impl AetherApp {
    /// Open (or initialize) the app under a storage root. Malformed
    /// settings fall back to defaults instead of failing the app.
    pub fn open(root: PathBuf) -> Result<AetherApp, AppError> {
        let root = StorageRoot::open(&root).map_err(|e| AppError::Io(e.to_string()))?;

        let settings = match std::fs::read_to_string(root.settings_file()) {
            Ok(text) => Settings::from_toml_str(&text).unwrap_or_else(|err| {
                aether_logging::diag_line(
                    Some(&root.logs()),
                    &format!("WARN malformed settings.toml ({err}); using defaults"),
                );
                Settings::default()
            }),
            Err(_) => Settings::default(),
        };

        let worlds = WorldRegistry::open(&root)?;
        let profiles =
            ControlProfileStore::open(root.control_profiles()).map_err(|e| AppError::Io(e.to_string()))?;

        let mut engines = EngineManager::new();
        engines.register(Box::new(HorizonAdapter::new()));
        // The genuine Java engine (session-4): bridges the session system to
        // the verified in-process JVM launch chain. Bound to the same data
        // root the app was opened with; version via AETHER_MC_VERSION.
        #[cfg(feature = "java-engine")]
        engines.register(Box::new(aether_java_engine::JavaEngine::new(root.root().to_path_buf())));
        #[cfg(feature = "test-engine")]
        engines.register(Box::new(aether_test_engine::LoopbackEngine::new()));

        let perf = Arc::new(Mutex::new(FrameTimeRecorder::new(512)));
        let external_forwarder: Arc<Mutex<Option<EventForwarder>>> =
            Arc::new(Mutex::new(None));

        // Wire engine events: telemetry always recorded, external
        // callback (FFI) chained when installed.
        let recorder = Arc::clone(&perf);
        let external = Arc::clone(&external_forwarder);
        engines.set_forwarder(Box::new(move |event: EngineEvent| {
            if let EngineEvent::Frame { frame_time_ms, .. } = &event {
                if let Ok(mut rec) = recorder.lock() {
                    rec.push(*frame_time_ms);
                }
            }
            if let Ok(guard) = external.lock() {
                if let Some(fwd) = guard.as_ref() {
                    fwd(event);
                }
            }
        }));

        Ok(AetherApp {
            root,
            settings,
            worlds,
            profiles,
            engines,
            perf,
            external_forwarder,
            active_render_distance: None,
        })
    }

    pub fn version() -> &'static str {
        concat!("aether-core ", env!("CARGO_PKG_VERSION"))
    }

    // ------------------------------------------------------------------
    // Diagnostics
    // ------------------------------------------------------------------

    pub fn doctor(&self) -> DoctorReport {
        DoctorReport {
            version: Self::version().to_owned(),
            abi_version: 1,
            os: os_name(),
            arch: std::env::consts::ARCH.to_owned(),
            memory: meminfo(),
            storage: StorageReport {
                root: self.root.root().display().to_string(),
                used_bytes: self.root.usage_bytes(),
            },
            settings_valid: self.settings.validate().is_ok(),
            worlds_count: self.worlds.scan().len(),
            engines: self.engines.engine_infos(),
            native_engine_bundled: false,
        }
    }

    // ------------------------------------------------------------------
    // Settings
    // ------------------------------------------------------------------

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn save_settings(&mut self, settings: Settings) -> Result<(), AppError> {
        settings.validate()?;
        let text = settings.to_toml_string()?;
        aether_storage::atomic_write(&self.root.settings_file(), text.as_bytes())
            .map_err(|e| AppError::Io(e.to_string()))?;
        self.settings = settings;
        Ok(())
    }

    // ------------------------------------------------------------------
    // Worlds
    // ------------------------------------------------------------------

    pub fn list_worlds(&self) -> Vec<WorldDescriptor> {
        self.worlds.scan()
    }

    pub fn create_world(&self, request: &CreateWorldRequest) -> Result<WorldDescriptor, AppError> {
        Ok(self.worlds.create(&request.name, request.game_mode, request.seed)?)
    }

    pub fn delete_world(&self, id: &str) -> Result<(), AppError> {
        self.worlds.delete(id)?;
        Ok(())
    }

    pub fn backup_world(&self, id: &str) -> Result<PathBuf, AppError> {
        let keep = self.settings.storage.backups_per_world as usize;
        Ok(self.worlds.backup(id, keep)?)
    }

    // ------------------------------------------------------------------
    // Control profiles
    // ------------------------------------------------------------------

    /// Profile names: built-ins plus every stored profile.
    pub fn list_control_profiles(&self) -> Vec<String> {
        let mut names = vec!["default".to_owned(), "left-handed".to_owned()];
        for stored in self.profiles.list() {
            if !names.contains(&stored) {
                names.push(stored);
            }
        }
        names
    }

    pub fn control_profile(&self, name: &str) -> Result<ControlProfile, AppError> {
        // built-ins resolve without a file; the store is authoritative
        // for anything the user saved.
        match self.profiles.load(name) {
            Ok(profile) => Ok(profile),
            Err(ControlsError::Io(_)) => built_in_profile(name),
            Err(e) => Err(AppError::Controls(e)),
        }
    }

    pub fn save_control_profile(&self, profile: ControlProfile) -> Result<(), AppError> {
        self.profiles.save(&profile)?;
        Ok(())
    }

    /// Reset a profile: delete the stored file and return the built-in.
    pub fn reset_control_profile(&self, name: &str) -> Result<ControlProfile, AppError> {
        self.profiles.reset(name)?;
        built_in_profile(name)
    }

    // ------------------------------------------------------------------
    // Engines and sessions
    // ------------------------------------------------------------------

    pub fn engine_list(&self) -> Vec<EngineInfo> {
        self.engines.engine_infos()
    }

    /// External (FFI) event callback installed for the session lifetime.
    pub fn set_external_forwarder(&mut self, forwarder: Option<EventForwarder>) {
        if let Ok(mut guard) = self.external_forwarder.lock() {
            *guard = forwarder;
        }
    }

    /// Start a session on `engine_id` for the world named in `session`.
    /// `session` is the parsed `session_json` from the FFI boundary.
    pub fn session_start(
        &mut self,
        engine_id: EngineId,
        world_id: &str,
        render_distance: Option<u8>,
    ) -> Result<(), AppError> {
        let world = self
            .worlds
            .get(world_id)
            .map_err(|_| AppError::InvalidArg(format!("unknown world {world_id:?}")))?;

        // engine config from settings, optionally overridden per session
        let mut config = self.settings.engine_config();
        if let Some(rd) = render_distance {
            config.render_distance = rd;
        }
        config.validate()?;

        self.engines.select(engine_id, config)?;

        let session = GameSession {
            world_id: world.id.clone(),
            world_name: world.name.clone(),
            mode: SessionMode::Singleplayer,
            render_distance: config.render_distance,
            account: None,
        };
        self.engines.start_session(session)?;
        self.worlds.touch(world_id)?;
        self.active_render_distance = Some(config.render_distance);
        // reset the telemetry window for the new session
        if let Ok(mut rec) = self.perf.lock() {
            *rec = FrameTimeRecorder::new(512);
        }
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), AppError> {
        Ok(self.engines.pause()?)
    }

    pub fn resume(&mut self) -> Result<(), AppError> {
        Ok(self.engines.resume()?)
    }

    pub fn stop(&mut self) -> Result<(), AppError> {
        self.active_render_distance = None;
        Ok(self.engines.stop()?)
    }

    pub fn session_status(&self) -> aether_api::EngineStatus {
        self.engines.active_status()
    }

    pub fn send_input(&mut self, event: InputEvent) -> Result<(), AppError> {
        Ok(self.engines.send_input(event)?)
    }

    /// Drain one queued engine event JSON envelope (FFI poll channel).
    pub fn poll_event(&mut self) -> Option<String> {
        self.engines.poll_event()
    }

    // ------------------------------------------------------------------
    // Performance
    // ------------------------------------------------------------------

    pub fn perf_snapshot(&self) -> Option<PerfSnapshot> {
        let recorder = self.perf.lock().ok()?;
        let stats = recorder.stats()?;
        let render_distance = self
            .active_render_distance
            .unwrap_or(self.settings.graphics.render_distance);
        Some(PerfSnapshot::from_stats(&stats, render_distance))
    }

    pub fn storage_root(&self) -> &StorageRoot {
        &self.root
    }
}

fn built_in_profile(name: &str) -> Result<ControlProfile, AppError> {
    match name {
        "default" | "" => Ok(ControlProfile::default_profile()),
        "left-handed" => Ok(ControlProfile::default_left_handed()),
        other => Err(AppError::InvalidArg(format!(
            "no control profile named {other:?}"
        ))),
    }
}

fn os_name() -> String {
    match std::env::consts::OS {
        "linux" => "Linux".into(),
        "android" => "Android".into(),
        "macos" => "macOS".into(),
        "ios" => "iOS".into(),
        "windows" => "Windows".into(),
        other => other.to_owned(),
    }
}

/// Total/available memory from /proc/meminfo on Linux; `None` elsewhere.
fn meminfo() -> Option<MemoryInfo> {
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let mut total: Option<u64> = None;
        let mut available: Option<u64> = None;
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("MemTotal:") {
                total = v.trim().split(' ').next().and_then(|s| s.parse().ok());
            } else if let Some(v) = line.strip_prefix("MemAvailable:") {
                available = v.trim().split(' ').next().and_then(|s| s.parse().ok());
            }
        }
        Some(MemoryInfo {
            total_kb: total?,
            available_kb: available?,
        })
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}
