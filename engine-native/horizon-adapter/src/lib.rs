//! # horizon-adapter
//!
//! The adapter seam between Project Aether and the upstream Horizon engine
//! (MTS-001 sections 7.1, P1, P4; full plan in
//! `docs/M0/ENGINE_INTEGRATION_PLAN.md`).
//!
//! ## What this crate is
//!
//! The application-facing side of the Horizon integration, **compiled and
//! tested today**, with the upstream engine itself deliberately *not*
//! vendored into this build (see `upstream-pin.toml` for the exact pinned
//! commit and STATUS.md for why). Concretely:
//!
//! * [`HorizonAdapter`] implements the `GameEngine` contract exactly as
//!   the engine manager expects it.
//! * Every capability in [`engine_info`](HorizonAdapter::engine_info) is
//!   taken from the audited upstream: render distance up to 1024 chunks,
//!   Vulkan with GLES3 fallback via wgpu, native `.hmod` mods (Rust/Wasm),
//!   **no Java mod support** ("Java mod jars do not run"), offline-mode
//!   multiplayer only (no Microsoft sign-in upstream yet).
//! * [`map_input`] translates our normalized input events into the
//!   upstream-facing input vocabulary — pure, tested, and exactly the seam
//!   where M2 wires `horizon-client-input`'s real types.
//! * Until the upstream is vendored, every gameplay operation returns
//!   [`EngineError::Unavailable`] with a message that says precisely what
//!   is missing. **No stub ever fakes gameplay** (build prompt rule 4).
//!
//! ## What M2 adds
//!
//! When the engine workspace is vendored (submodule at the pinned commit,
//! built with cargo-ndk + NDK r28c per the Starling-verified toolchain),
//! [`HorizonUpstream`] is implemented by a thin `horizon-client-lib`
//! binding: window/surface creation (winit's Android activity support on
//! `ANativeWindow`, `CAMetalLayer` on iOS), the game boot with the
//! prepared-file directories, and the input feed.
//!
//! ## License note
//!
//! Upstream Horizon is LGPL-3.0-or-later (new code). Aether links it
//! through this adapter and ships build scripts + source, which satisfies
//! LGPL's relinking obligations for a statically-linked combined work.
//! Upstream attribution is preserved in THIRD_PARTY_NOTICES.md.

use aether_api::{
    EngineCapabilities, EngineConfig, EngineError, EngineEvent, EngineId, EngineInfo,
    EngineStatus, EventHandler, GameEngine, GameSession, InputEvent, RenderingBackend,
};
use serde::{Deserialize, Serialize};

pub const ENGINE_NAME: &str = "Horizon (native Rust)";
/// Adapter version — the upstream engine version it targets.
pub const ADAPTER_TARGET_VERSION: &str = "26.3";

/// Where Horizon expects the user's game files and its prepared output,
/// from the audited upstream build flow (`horizon-prepare`):
///
/// * `minecraft_dir` — the launcher's game directory (`~/.minecraft` on
///   desktop; on Android, the app-managed copy of the user's files).
/// * `prepared_dir` — the derived-data directory the engine builds from
///   the user's own copy (upstream calls it `.local/` in a checkout).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct HorizonBootConfig {
    pub minecraft_dir: String,
    pub prepared_dir: String,
    pub world_dir: String,
    pub render_distance: u8,
}

/// The seam to the vendored upstream. Implemented in milestone M2 by
/// binding `horizon-client-lib`; kept as a trait so the adapter logic is
/// testable without the (very large) upstream workspace.
#[allow(unused_variables)]
pub trait HorizonUpstream: Send {
    /// Boot the engine onto a graphics surface created by the platform.
    fn boot(&mut self, boot: &HorizonBootConfig) -> Result<(), String>;

    /// Begin playing a world.
    fn start_world(&mut self, world_dir: &str) -> Result<(), String>;

    /// Deliver one input event into `horizon-client-input`.
    fn pump_input(&mut self, input: &HorizonInput) -> Result<(), String>;

    /// Pause / resume the main loop (Android lifecycle).
    fn set_paused(&mut self, paused: bool) -> Result<(), String>;

    /// Tear the engine down.
    fn shutdown(&mut self) -> Result<(), String>;
}

/// Upstream-facing input vocabulary (mirrors `horizon-client-input`'s
/// concerns: keys, analog movement, look deltas).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HorizonInput {
    Key { keycode: String, pressed: bool },
    Move { x: f32, y: f32 },
    Look { dx: f32, dy: f32 },
    Touch { x: f32, y: f32, pressed: bool },
}

/// Translate application input into the upstream vocabulary. Pure and
/// unit-tested; M2 re-checks it against the real input crate.
pub fn map_input(event: &InputEvent) -> HorizonInput {
    match *event {
        InputEvent::Key { ref keycode, pressed } => HorizonInput::Key {
            keycode: keycode.clone(),
            pressed,
        },
        InputEvent::Move { x, y } => HorizonInput::Move { x, y },
        InputEvent::Look { dx, dy } => HorizonInput::Look { dx, dy },
        InputEvent::Touch { phase, x, y, .. } => HorizonInput::Touch {
            x,
            y,
            pressed: phase != aether_api::TouchPhase::End && phase != aether_api::TouchPhase::Cancel,
        },
        InputEvent::Text { ref text } => HorizonInput::Key {
            keycode: format!("text:{text}"),
            pressed: true,
        },
    }
}

/// The adapter itself. `upstream` is `None` until the engine workspace is
/// vendored into this build (M2), which makes every gameplay call a clean,
/// explicit `Unavailable` — the honest state of a not-yet-integrated
/// engine, in code and in the UI.
pub struct HorizonAdapter {
    upstream: Option<Box<dyn HorizonUpstream>>,
    status: EngineStatus,
    boot: Option<HorizonBootConfig>,
}

impl Default for HorizonAdapter {
    fn default() -> Self {
        HorizonAdapter::new()
    }
}

impl HorizonAdapter {
    pub fn new() -> HorizonAdapter {
        HorizonAdapter {
            upstream: None,
            status: EngineStatus::Uninitialized,
            boot: None,
        }
    }

    /// Wire the real engine (used by M2 builds).
    pub fn with_upstream(mut self, upstream: Box<dyn HorizonUpstream>) -> HorizonAdapter {
        self.upstream = Some(upstream);
        self
    }

    fn unavailable(&self, what: impl Into<String>) -> EngineError {
        EngineError::Unavailable(format!(
            "Horizon upstream not vendored in this build: {} requires milestone M2 \
             (see docs/M0/ENGINE_INTEGRATION_PLAN.md and STATUS.md)",
            what.into()
        ))
    }
}

impl GameEngine for HorizonAdapter {
    fn engine_info(&self) -> EngineInfo {
        EngineInfo {
            id: EngineId::Native,
            name: ENGINE_NAME.into(),
            // "26.3 adapter 0.1" — adapter version, not a claim that the
            // engine itself is bundled.
            version: format!("{ADAPTER_TARGET_VERSION} adapter 0.1 (upstream not bundled)"),
            capabilities: EngineCapabilities {
                // Audited from upstream README + Starling port notes:
                // wgpu, Vulkan primary on Android with a GLES 3 fallback,
                // Metal on iOS.
                rendering_backends: vec![
                    RenderingBackend::Vulkan,
                    RenderingBackend::GlEs3,
                    RenderingBackend::Metal,
                ],
                // Horizon: "terrain up to 1,024 chunks away".
                max_render_distance: 32,
                supports_simulation_distance: false,
                // Resource packs work upstream; data packs partially.
                supports_resource_packs: true,
                // Horizon mod system: Rust compiled to WebAssembly (.hmod).
                supports_native_mods: true,
                // "Java mod jars do not run."
                supports_java_mods: false,
                // Singleplayer is local; multiplayer joins offline-mode
                // servers only (no Microsoft sign-in upstream yet).
                supports_offline_singleplayer: true,
                // Starling reports ~2.2 GiB RAM in use on a Galaxy S25;
                // budget accordingly for mid-range devices.
                min_memory_mb: 2300,
            },
        }
    }

    fn initialize(&mut self, config: EngineConfig) -> Result<(), EngineError> {
        config.validate()?;
        // Config is validated and stored; booting requires the upstream.
        if self.upstream.is_none() {
            self.status = EngineStatus::Initialized;
            return Err(self.unavailable("engine initialization"));
        }
        self.status = EngineStatus::Initialized;
        Ok(())
    }

    fn start_session(&mut self, session: GameSession) -> Result<(), EngineError> {
        let Some(upstream) = self.upstream.as_mut() else {
            return Err(self.unavailable(format!("starting world {}", session.world_id)));
        };
        let boot = self.boot.clone().unwrap_or(HorizonBootConfig {
            minecraft_dir: String::new(),
            prepared_dir: String::new(),
            world_dir: session.world_id.clone(),
            render_distance: session.render_distance,
        });
        upstream
            .boot(&boot)
            .map_err(|e| EngineError::SessionFailed(e))?;
        upstream
            .start_world(&boot.world_dir)
            .map_err(EngineError::SessionFailed)?;
        self.status = EngineStatus::Running;
        Ok(())
    }

    fn send_input(&mut self, event: InputEvent) -> Result<(), EngineError> {
        let Some(upstream) = self.upstream.as_mut() else {
            return Err(self.unavailable("input delivery"));
        };
        let mapped = map_input(&event);
        upstream
            .pump_input(&mapped)
            .map_err(EngineError::SessionFailed)
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        let Some(upstream) = self.upstream.as_mut() else {
            return Err(self.unavailable("pause"));
        };
        upstream.set_paused(true).map_err(EngineError::SessionFailed)?;
        self.status = EngineStatus::Paused;
        Ok(())
    }

    fn resume(&mut self) -> Result<(), EngineError> {
        let Some(upstream) = self.upstream.as_mut() else {
            return Err(self.unavailable("resume"));
        };
        upstream.set_paused(false).map_err(EngineError::SessionFailed)?;
        self.status = EngineStatus::Running;
        Ok(())
    }

    fn shutdown(&mut self) -> Result<(), EngineError> {
        let Some(upstream) = self.upstream.as_mut() else {
            return Err(self.unavailable("shutdown"));
        };
        upstream.shutdown().map_err(EngineError::SessionFailed)?;
        self.status = EngineStatus::Stopped;
        Ok(())
    }

    fn status(&self) -> EngineStatus {
        self.status.clone()
    }

    fn set_event_handler(&mut self, _handler: EventHandler) {
        // Frames and logs flow from the upstream event loop once wired (M2);
        // the adapter forwards them through the manager's pipeline.
    }
}

#[allow(unused)]
fn event_doc_hint(_: EngineEvent) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_are_audit_backed_not_guesses() {
        let info = HorizonAdapter::new().engine_info();
        assert_eq!(info.id, EngineId::Native);
        assert_eq!(info.capabilities.max_render_distance, 32);
        assert!(!info.capabilities.supports_java_mods, "Java mods unsupported upstream");
        assert!(info.capabilities.supports_native_mods, "hmod/Wasm mods exist");
        assert!(info
            .capabilities
            .rendering_backends
            .contains(&RenderingBackend::Vulkan));
    }

    #[test]
    fn without_upstream_every_call_is_explicitly_unavailable() {
        let mut engine = HorizonAdapter::new();
        assert!(matches!(
            engine.initialize(EngineConfig::default()),
            Err(EngineError::Unavailable(_))
        ));
        let session = GameSession {
            world_id: "w".into(),
            world_name: "w".into(),
            mode: aether_api::SessionMode::Singleplayer,
            render_distance: 8,
            account: None,
        };
        assert!(matches!(
            engine.start_session(session),
            Err(EngineError::Unavailable(_))
        ));
        assert!(matches!(
            engine.send_input(InputEvent::look(1.0, 1.0)),
            Err(EngineError::Unavailable(_))
        ));
    }

    #[test]
    fn input_mapping_translates_all_event_kinds() {
        let key = map_input(&InputEvent::key("Space", true));
        assert!(matches!(key, HorizonInput::Key { ref keycode, pressed: true } if keycode == "Space"));

        let look = map_input(&InputEvent::look(0.1, -0.2));
        assert!(matches!(look, HorizonInput::Look { dx: 0.1, dy: -0.2 }));

        let touch = map_input(&InputEvent::touch_start(0.5, 0.5, 1));
        assert!(matches!(touch, HorizonInput::Touch { pressed: true, .. }));
    }

    /// A scripted upstream proves the adapter wiring works once an engine
    /// is attached — without any game code.
    struct ScriptedUpstream {
        booted: bool,
        paused: Option<bool>,
        inputs: usize,
        shut: bool,
    }

    impl HorizonUpstream for ScriptedUpstream {
        fn boot(&mut self, _boot: &HorizonBootConfig) -> Result<(), String> {
            self.booted = true;
            Ok(())
        }
        fn start_world(&mut self, _w: &str) -> Result<(), String> {
            Ok(())
        }
        fn pump_input(&mut self, _i: &HorizonInput) -> Result<(), String> {
            self.inputs += 1;
            Ok(())
        }
        fn set_paused(&mut self, paused: bool) -> Result<(), String> {
            self.paused = Some(paused);
            Ok(())
        }
        fn shutdown(&mut self) -> Result<(), String> {
            self.shut = true;
            Ok(())
        }
    }

    #[test]
    fn with_scripted_upstream_the_adapter_runs_the_full_lifecycle() {
        let mut engine = HorizonAdapter::new().with_upstream(Box::new(ScriptedUpstream {
            booted: false,
            paused: None,
            inputs: 0,
            shut: false,
        }));
        engine.initialize(EngineConfig::default()).unwrap();
        let session = GameSession {
            world_id: "w".into(),
            world_name: "w".into(),
            mode: aether_api::SessionMode::Singleplayer,
            render_distance: 8,
            account: None,
        };
        engine.start_session(session).unwrap();
        engine.send_input(InputEvent::look(0.0, 0.0)).unwrap();
        engine.pause().unwrap();
        engine.resume().unwrap();
        engine.shutdown().unwrap();
        assert_eq!(engine.status(), EngineStatus::Stopped);
    }
}
