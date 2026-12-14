//! Engine identity, capabilities, configuration, lifecycle status and the
//! `GameEngine` contract.

use crate::error::EngineError;
use crate::input::InputEvent;
use crate::session::GameSession;
use serde::{Deserialize, Serialize};

/// Identifies a game engine. Discriminants are a wire contract:
/// `0` native (Horizon), `1` Java (Rust JVM research), `2` diagnostic harness.
///
/// Serialized as the numeric discriminant (matches the C ABI and the
/// mobile frontends' models); not as the variant name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EngineId {
    Native = 0,
    Java = 1,
    Test = 2,
}

impl serde::Serialize for EngineId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_i32(*self as i32)
    }
}

impl<'de> serde::Deserialize<'de> for EngineId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = i32::deserialize(deserializer)?;
        EngineId::try_from(value)
            .map_err(|_| serde::de::Error::custom(format!("unknown engine id {value}")))
    }
}

impl EngineId {
    pub fn key(&self) -> &'static str {
        match self {
            EngineId::Native => "native",
            EngineId::Java => "java",
            EngineId::Test => "test",
        }
    }
}

impl std::fmt::Display for EngineId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.key())
    }
}

impl TryFrom<i32> for EngineId {
    type Error = EngineError;
    fn try_from(v: i32) -> Result<Self, EngineError> {
        match v {
            0 => Ok(EngineId::Native),
            1 => Ok(EngineId::Java),
            2 => Ok(EngineId::Test),
            other => Err(EngineError::InvalidConfig(format!(
                "unknown engine id {other}"
            ))),
        }
    }
}

/// Rendering backends an engine can drive on mobile.
/// Filled from the M0 audit: Horizon/Starling use wgpu with Vulkan primary
/// and an OpenGL ES 3 fallback on Android, Metal on iOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RenderingBackend {
    Vulkan,
    GlEs3,
    Metal,
}

impl RenderingBackend {
    pub fn key(&self) -> &'static str {
        match self {
            RenderingBackend::Vulkan => "vulkan",
            RenderingBackend::GlEs3 => "gl_es3",
            RenderingBackend::Metal => "metal",
        }
    }
}

/// What an engine can do. Populated from real audits, never guessed:
/// the Horizon adapter reports `max_render_distance: 1024` because Horizon
/// documents "terrain up to 1,024 chunks away", and `supports_java_mods:
/// false` because "Java mod jars do not run" on Horizon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EngineCapabilities {
    pub rendering_backends: Vec<RenderingBackend>,
    pub max_render_distance: u8,
    pub supports_simulation_distance: bool,
    pub supports_resource_packs: bool,
    pub supports_native_mods: bool,
    pub supports_java_mods: bool,
    pub supports_offline_singleplayer: bool,
    /// Minimum practical device memory in megabytes, from engine audits.
    pub min_memory_mb: u32,
}

/// Identity card of a registered engine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EngineInfo {
    pub id: EngineId,
    pub name: String,
    pub version: String,
    pub capabilities: EngineCapabilities,
}

/// Lifecycle state of an engine instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineStatus {
    Uninitialized,
    Initialized,
    Running,
    Paused,
    Stopped,
    Failed(String),
}

impl EngineStatus {
    pub fn key(&self) -> &'static str {
        match self {
            EngineStatus::Uninitialized => "uninitialized",
            EngineStatus::Initialized => "initialized",
            EngineStatus::Running => "running",
            EngineStatus::Paused => "paused",
            EngineStatus::Stopped => "stopped",
            EngineStatus::Failed(_) => "failed",
        }
    }
}

/// Graphics quality preset shared by settings and engine configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsPreset {
    Performance,
    Balanced,
    Fancy,
}

/// Configuration handed to an engine at initialization. Validated before
/// the engine ever sees it, so engines can assume in-range values.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct EngineConfig {
    pub render_distance: u8,
    /// Render scale in [0.5, 1.0]: 1.0 is native resolution.
    pub resolution_scale: f32,
    pub fps_limit: Option<u16>,
    pub vsync: bool,
    pub graphics_preset: GraphicsPreset,
    pub audio_volume: f32,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            render_distance: 8,
            resolution_scale: 1.0,
            fps_limit: Some(60),
            vsync: true,
            graphics_preset: GraphicsPreset::Balanced,
            audio_volume: 1.0,
        }
    }
}

impl EngineConfig {
    pub fn validate(&self) -> Result<(), EngineError> {
        if self.render_distance < 2 || self.render_distance > 32 {
            return Err(EngineError::InvalidConfig(format!(
                "render_distance {} out of range 2..=32",
                self.render_distance
            )));
        }
        if !(0.5..=1.0).contains(&self.resolution_scale) {
            return Err(EngineError::InvalidConfig(format!(
                "resolution_scale {} out of range 0.5..=1.0",
                self.resolution_scale
            )));
        }
        if let Some(limit) = self.fps_limit {
            if limit == 0 {
                return Err(EngineError::InvalidConfig("fps_limit must be > 0".into()));
            }
        }
        if !(0.0..=1.0).contains(&self.audio_volume) {
            return Err(EngineError::InvalidConfig(format!(
                "audio_volume {} out of range 0.0..=1.0",
                self.audio_volume
            )));
        }
        Ok(())
    }
}

/// Asynchronous events an engine reports to the application.
/// The JSON serialization is the FFI event payload format:
/// `{"fps":60.0,"frame_time_ms":16.7,"kind":"frame"}` — kind rides along
/// so mobile frontends can route one envelope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EngineEvent {
    Log {
        level: String,
        message: String,
    },
    State {
        status: EngineStatus,
    },
    Frame {
        fps: f64,
        frame_time_ms: f64,
    },
    WorldSaved {
        world_id: String,
    },
    Error {
        message: String,
    },
    Exit {
        reason: String,
    },
}

impl EngineEvent {
    /// Event kind key used on the wire and mapped to
    /// `aether_event_kind` discriminants in the C ABI.
    pub fn kind(&self) -> &'static str {
        match self {
            EngineEvent::Log { .. } => "log",
            EngineEvent::State { .. } => "state",
            EngineEvent::Frame { .. } => "frame",
            EngineEvent::WorldSaved { .. } => "world_saved",
            EngineEvent::Error { .. } => "error",
            EngineEvent::Exit { .. } => "exit",
        }
    }

    /// `aether_event_kind` discriminant (see aether.h).
    pub fn kind_code(&self) -> i32 {
        match self {
            EngineEvent::Log { .. } => 0,
            EngineEvent::State { .. } => 1,
            EngineEvent::Frame { .. } => 2,
            EngineEvent::WorldSaved { .. } => 3,
            EngineEvent::Error { .. } => 4,
            EngineEvent::Exit { .. } => 5,
        }
    }
}

/// Handler installed by the application to receive [`EngineEvent`]s.
/// Called from engine-owned threads: never block inside it.
pub type EventHandler = Box<dyn Fn(EngineEvent) + Send + Sync>;

/// The application-facing engine contract (MTS-001 section 5.1).
///
/// Conceptually identical to the MTS-001 interface, with two documented
/// extensions for asynchronous execution: [`GameEngine::status`] and
/// [`GameEngine::set_event_handler`]. Actual implementations run their own
/// threads, own their graphics surface and talk to the platform through
/// their own backend; nothing in this trait knows about Kotlin, Swift,
/// winit, wgpu or the JVM.
///
/// No UI component may call engine internals directly (P1) — they go
/// through `aether-engine-manager`, which is the only owner of a
/// `Box<dyn GameEngine>`.
pub trait GameEngine: Send {
    fn engine_info(&self) -> EngineInfo;

    fn initialize(&mut self, config: EngineConfig) -> Result<(), EngineError>;

    fn start_session(&mut self, session: GameSession) -> Result<(), EngineError>;

    fn send_input(&mut self, event: InputEvent) -> Result<(), EngineError>;

    fn pause(&mut self) -> Result<(), EngineError>;

    fn resume(&mut self) -> Result<(), EngineError>;

    fn shutdown(&mut self) -> Result<(), EngineError>;

    /// Current lifecycle status (MTS-001 5.1 note: the real implementation
    /// must account for asynchronous execution).
    fn status(&self) -> EngineStatus;

    /// Install the event callback used for frames, logs and lifecycle
    /// transitions. Called once by the engine manager before any session.
    fn set_event_handler(&mut self, _handler: EventHandler) {}
}

/// Compatibility gate between a configuration and an engine's
/// capabilities. Used by the engine manager so that a mismatch is an
/// explicit error instead of a silent engine switch (MTS-001 section 3,
/// "Engine selection").
pub fn compatible(info: &EngineInfo, config: &EngineConfig) -> Result<(), EngineError> {
    if config.render_distance > info.capabilities.max_render_distance {
        return Err(EngineError::Unsupported(format!(
            "render distance {} exceeds engine {} maximum {}",
            config.render_distance, info.name, info.capabilities.max_render_distance
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_id_wire_discriminants_are_stable() {
        assert_eq!(EngineId::Native as i32, 0);
        assert_eq!(EngineId::Java as i32, 1);
        assert_eq!(EngineId::Test as i32, 2);
        assert_eq!(EngineId::try_from(1).unwrap(), EngineId::Java);
        assert!(EngineId::try_from(9).is_err());
    }

    #[test]
    fn config_validation_rejects_out_of_range() {
        let mut cfg = EngineConfig::default();
        assert!(cfg.validate().is_ok());
        cfg.render_distance = 33;
        assert!(matches!(cfg.validate(), Err(EngineError::InvalidConfig(_))));
        cfg.render_distance = 8;
        cfg.resolution_scale = 0.4;
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn compatibility_gate_rejects_render_distance() {
        let info = EngineInfo {
            id: EngineId::Native,
            name: "x".into(),
            version: "1".into(),
            capabilities: EngineCapabilities {
                rendering_backends: vec![],
                max_render_distance: 16,
                supports_simulation_distance: false,
                supports_resource_packs: true,
                supports_native_mods: true,
                supports_java_mods: false,
                supports_offline_singleplayer: true,
                min_memory_mb: 2048,
            },
        };
        let mut cfg = EngineConfig::default();
        assert!(compatible(&info, &cfg).is_ok());
        cfg.render_distance = 32;
        assert!(matches!(compatible(&info, &cfg), Err(EngineError::Unsupported(_))));
    }

    #[test]
    fn event_serialization_shape_matches_the_wire_contract() {
        let ev = EngineEvent::Frame {
            fps: 60.0,
            frame_time_ms: 16.7,
        };
        let json = serde_json::to_string(&ev).unwrap();
        assert!(json.contains("\"fps\":60.0"));
        assert_eq!(ev.kind_code(), 2);
    }
}
