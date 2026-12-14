//! # aether-settings
//!
//! The application settings model (MTS-001 sections 11 and 12):
//!
//! * adjustable render distance, resolution scale, frame-rate limit,
//!   graphics quality, particle effects, entity distance;
//! * validated ranges so the engine can trust every value;
//! * TOML persistence with a **malformed-file guarantee**: a corrupt
//!   settings file produces a typed error, never a crash — the caller
//!   falls back to defaults and rewrites the file.
//!
//! The same model crosses the FFI boundary as JSON
//! (`aether_get_settings` / `aether_save_settings`).

use aether_api::GraphicsPreset;
use serde::{Deserialize, Serialize};

pub const SETTINGS_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
/// Wire: variant names ("All", "Decreased", "Minimal") — matches the
/// mobile frontends’ models.
pub enum Particles {
    All,
    Decreased,
    Minimal,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct GraphicsSettings {
    /// 2..=32 chunks (engine may cap further, see EngineCapabilities).
    pub render_distance: u8,
    pub simulation_distance: Option<u8>,
    /// 0.5..=1.0 render scale.
    pub resolution_scale: f32,
    /// `None` = unlimited (bounded by engine/vsync).
    pub fps_limit: Option<u16>,
    pub vsync: bool,
    pub graphics_preset: GraphicsPreset,
    pub particles: Particles,
    /// Multiplier 0.5..=2.0 for entity render distance.
    pub entity_distance: f32,
}

impl Default for GraphicsSettings {
    fn default() -> Self {
        GraphicsSettings {
            render_distance: 8,
            simulation_distance: None,
            resolution_scale: 1.0,
            fps_limit: Some(60),
            vsync: true,
            graphics_preset: GraphicsPreset::Balanced,
            particles: Particles::All,
            entity_distance: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AudioSettings {
    /// 0.0..=1.0 each.
    pub master: f32,
    pub music: f32,
    pub sfx: f32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        AudioSettings {
            master: 1.0,
            music: 0.5,
            sfx: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct InputSettings {
    /// Camera look sensitivity 0.1..=2.0 (applied by LookFilter).
    pub sensitivity: f32,
    pub invert_y: bool,
    /// Handedness seeds which control profile is default; the profile
    /// itself stores its own mirrored layout.
    pub left_handed: bool,
    /// Prefer D-pad over analog stick movement when a profile allows.
    pub prefer_dpad: bool,
}

impl Default for InputSettings {
    fn default() -> Self {
        InputSettings {
            sensitivity: 1.0,
            invert_y: false,
            left_handed: false,
            prefer_dpad: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct StorageSettings {
    /// Backups kept per world before rotation deletes the oldest.
    pub backups_per_world: u32,
}

impl Default for StorageSettings {
    fn default() -> Self {
        StorageSettings {
            backups_per_world: 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct DiagnosticsSettings {
    /// Show the in-session performance overlay (FPS, frame time, memory).
    pub performance_overlay: bool,
}

impl Default for DiagnosticsSettings {
    fn default() -> Self {
        DiagnosticsSettings {
            performance_overlay: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct Settings {
    pub settings_version: u32,
    pub graphics: GraphicsSettings,
    pub audio: AudioSettings,
    pub input: InputSettings,
    pub storage: StorageSettings,
    pub diagnostics: DiagnosticsSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            settings_version: SETTINGS_VERSION,
            graphics: GraphicsSettings::default(),
            audio: AudioSettings::default(),
            input: InputSettings::default(),
            storage: StorageSettings::default(),
            diagnostics: DiagnosticsSettings::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("value out of range: {0}")]
    OutOfRange(String),
    #[error("malformed settings file: {0}")]
    Malformed(String),
    #[error("io: {0}")]
    Io(String),
}

impl From<toml::de::Error> for SettingsError {
    fn from(e: toml::de::Error) -> Self {
        SettingsError::Malformed(e.to_string())
    }
}

impl From<toml::ser::Error> for SettingsError {
    fn from(e: toml::ser::Error) -> Self {
        SettingsError::Io(format!("serialize: {e}"))
    }
}

impl Settings {
    /// Validate every value so the engine can trust the whole struct.
    pub fn validate(&self) -> Result<(), SettingsError> {
        let g = &self.graphics;
        if !(2..=32).contains(&g.render_distance) {
            return Err(SettingsError::OutOfRange("render_distance".into()));
        }
        if let Some(sim) = g.simulation_distance {
            if !(2..=32).contains(&sim) {
                return Err(SettingsError::OutOfRange("simulation_distance".into()));
            }
        }
        if !(0.5..=1.0).contains(&g.resolution_scale) {
            return Err(SettingsError::OutOfRange("resolution_scale".into()));
        }
        if let Some(limit) = g.fps_limit {
            if limit == 0 {
                return Err(SettingsError::OutOfRange("fps_limit".into()));
            }
        }
        if !(0.5..=2.0).contains(&g.entity_distance) {
            return Err(SettingsError::OutOfRange("entity_distance".into()));
        }
        let volumes = [
            ("master", self.audio.master),
            ("music", self.audio.music),
            ("sfx", self.audio.sfx),
        ];
        for (name, v) in volumes {
            if !(0.0..=1.0).contains(&v) {
                return Err(SettingsError::OutOfRange(name.into()));
            }
        }
        if !(0.1..=2.0).contains(&self.input.sensitivity) {
            return Err(SettingsError::OutOfRange("sensitivity".into()));
        }
        if self.storage.backups_per_world == 0 || self.storage.backups_per_world > 50 {
            return Err(SettingsError::OutOfRange("backups_per_world".into()));
        }
        Ok(())
    }

    pub fn to_toml_string(&self) -> Result<String, SettingsError> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Parse TOML text. Malformed input is a typed error, never a panic
    /// (MTS-001 12: "Prevent malformed configuration files from crashing
    /// the application").
    pub fn from_toml_str(text: &str) -> Result<Settings, SettingsError> {
        let settings: Settings = toml::from_str(text)?;
        settings.validate()?;
        Ok(settings)
    }

    /// Engine-facing view of the settings that matter at initialization.
    pub fn engine_config(&self) -> aether_api::EngineConfig {
        aether_api::EngineConfig {
            render_distance: self.graphics.render_distance,
            resolution_scale: self.graphics.resolution_scale,
            fps_limit: self.graphics.fps_limit,
            vsync: self.graphics.vsync,
            graphics_preset: self.graphics.graphics_preset,
            audio_volume: self.audio.master,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_validate() {
        assert!(Settings::default().validate().is_ok());
    }

    #[test]
    fn toml_round_trip() {
        let s = Settings::default();
        let text = s.to_toml_string().unwrap();
        let back = Settings::from_toml_str(&text).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn malformed_toml_is_a_typed_error_not_a_crash() {
        let bad = "graphics = [ not toml";
        assert!(matches!(
            Settings::from_toml_str(bad),
            Err(SettingsError::Malformed(_))
        ));
    }

    #[test]
    fn out_of_range_rejected() {
        let mut s = Settings::default();
        s.graphics.render_distance = 64;
        assert!(matches!(
            s.validate(),
            Err(SettingsError::OutOfRange(_))
        ));
    }

    #[test]
    fn json_wire_shape_is_snake_case() {
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert!(json.contains("\"render_distance\":8"));
        assert!(json.contains("\"settings_version\":1"));
    }

    #[test]
    fn engine_config_projection() {
        let mut s = Settings::default();
        s.graphics.render_distance = 12;
        s.graphics.fps_limit = None;
        let cfg = s.engine_config();
        assert_eq!(cfg.render_distance, 12);
        assert!(cfg.fps_limit.is_none());
    }

    #[test]
    fn shipped_default_settings_parse() {
        // config/default-settings.toml is the canonical file we ship; it
        // must always parse and validate.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config/default-settings.toml");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let settings = Settings::from_toml_str(&text)
            .unwrap_or_else(|e| panic!("parse {}: {e}", path.display()));
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn shipped_performance_profiles_parse() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../config/performance-profiles.toml");
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let parsed: toml::Table = toml::from_str(&text).unwrap();
        for expected in ["power-saver", "balanced", "high-fidelity"] {
            assert!(parsed.contains_key(expected), "profile {expected} present");
            let preset = &parsed[expected];
            let graphics = GraphicsSettings {
                render_distance: preset["render_distance"].as_integer().unwrap() as u8,
                resolution_scale: preset["resolution_scale"].as_float().unwrap() as f32,
                fps_limit: Some(preset["fps_limit"].as_integer().unwrap() as u16),
                vsync: preset["vsync"].as_bool().unwrap(),
                graphics_preset: match preset["graphics_preset"].as_str().unwrap() {
                    "Performance" => GraphicsPreset::Performance,
                    "Balanced" => GraphicsPreset::Balanced,
                    _ => GraphicsPreset::Fancy,
                },
                particles: match preset["particles"].as_str().unwrap() {
                    "All" => Particles::All,
                    "Decreased" => Particles::Decreased,
                    _ => Particles::Minimal,
                },
                entity_distance: preset["entity_distance"].as_float().unwrap() as f32,
                simulation_distance: None,
            };
            graphics
                .validate_graphics()
                .unwrap_or_else(|e| panic!("profile {expected}: {e}"));
        }
    }
}

impl GraphicsSettings {
    fn validate_graphics(&self) -> Result<(), SettingsError> {
        Settings {
            settings_version: SETTINGS_VERSION,
            graphics: *self,
            audio: AudioSettings::default(),
            input: InputSettings::default(),
            storage: StorageSettings::default(),
            diagnostics: DiagnosticsSettings::default(),
        }
        .validate()
    }
}
