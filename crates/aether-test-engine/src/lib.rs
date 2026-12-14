//! # aether-test-engine
//!
//! **Diagnostic harness, not gameplay.** The `LoopbackEngine` implements
//! the [`GameEngine`] contract with a self-timed thread that emits frame
//! events at ~60 FPS and records every input it receives. It exists so
//! that:
//!
//! * the engine manager's lifecycle state machine can be integration-
//!   tested without a real game engine;
//! * the FFI layer, CLI selftest and performance telemetry can be
//!   exercised end-to-end on a build host with **zero** game code;
//! * the mobile frontends can develop against a predictable engine.
//!
//! It renders nothing, simulates no world, and is compiled out of release
//! mobile builds (the `aether-ffi` crate gates it behind the
//! `test-engine` feature, off for Android/iOS distribution).

use aether_api::{
    EngineCapabilities, EngineConfig, EngineError, EngineEvent, EngineId, EngineInfo,
    EngineStatus, EventHandler, GameEngine, GameSession, InputEvent,
};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

pub const ENGINE_NAME: &str = "LoopbackEngine (diagnostic harness)";
pub const ENGINE_VERSION: &str = "0.1.0";

/// Shared handler cell: the manager installs one, the engine thread calls
/// it. `Arc<dyn Fn>` keeps one closure usable from both owners.
#[derive(Default)]
struct SharedHandler(Mutex<Option<Arc<dyn Fn(EngineEvent) + Send + Sync>>>);

impl SharedHandler {
    fn call(&self, event: EngineEvent) {
        if let Ok(guard) = self.0.lock() {
            if let Some(handler) = guard.as_ref() {
                handler(event);
            }
        }
    }
}

/// Shared thread control: stop + paused flags.
#[derive(Default)]
struct LoopbackControl {
    stop: AtomicBool,
    paused: AtomicBool,
}

impl LoopbackControl {
    fn snapshot(&self) -> (bool, bool) {
        (
            self.stop.load(Ordering::SeqCst),
            self.paused.load(Ordering::SeqCst),
        )
    }
}

/// A loopback engine: emits synthetic frame events on a thread and records
/// inputs for inspection.
pub struct LoopbackEngine {
    status: EngineStatus,
    inputs: Arc<Mutex<Vec<InputEvent>>>,
    frame_count: Arc<AtomicU64>,
    control: Arc<LoopbackControl>,
    handler: Arc<SharedHandler>,
    thread: Option<JoinHandle<()>>,
}

impl Default for LoopbackEngine {
    fn default() -> Self {
        LoopbackEngine::new()
    }
}

impl LoopbackEngine {
    pub fn new() -> LoopbackEngine {
        LoopbackEngine {
            status: EngineStatus::Uninitialized,
            inputs: Arc::new(Mutex::new(Vec::new())),
            frame_count: Arc::new(AtomicU64::new(0)),
            control: Arc::new(LoopbackControl::default()),
            handler: Arc::new(SharedHandler::default()),
            thread: None,
        }
    }

    /// Inputs received since session start (used by tests and the selftest
    /// to prove the input pipeline works end-to-end).
    pub fn recorded_inputs(&self) -> Vec<InputEvent> {
        self.inputs.lock().unwrap().clone()
    }

    /// Frames emitted since session start.
    pub fn frame_count(&self) -> u64 {
        self.frame_count.load(Ordering::SeqCst)
    }
}

impl GameEngine for LoopbackEngine {
    fn engine_info(&self) -> EngineInfo {
        EngineInfo {
            id: EngineId::Test,
            name: ENGINE_NAME.into(),
            version: ENGINE_VERSION.into(),
            capabilities: EngineCapabilities {
                rendering_backends: Vec::new(), // harness: no real rendering
                max_render_distance: 32,
                supports_simulation_distance: false,
                supports_resource_packs: false,
                supports_native_mods: false,
                supports_java_mods: false,
                supports_offline_singleplayer: true,
                min_memory_mb: 0,
            },
        }
    }

    fn initialize(&mut self, config: EngineConfig) -> Result<(), EngineError> {
        config.validate()?;
        if !matches!(self.status, EngineStatus::Uninitialized | EngineStatus::Stopped) {
            return Err(EngineError::AlreadyInitialized);
        }
        self.status = EngineStatus::Initialized;
        self.handler.call(EngineEvent::Log {
            level: "info".into(),
            message: format!(
                "loopback engine initialized (rd={}, scale={})",
                config.render_distance, config.resolution_scale
            ),
        });
        Ok(())
    }

    fn start_session(&mut self, session: GameSession) -> Result<(), EngineError> {
        if matches!(self.status, EngineStatus::Running | EngineStatus::Paused) {
            return Err(EngineError::AlreadyRunning(session.world_id));
        }
        if !matches!(
            self.status,
            EngineStatus::Initialized | EngineStatus::Stopped | EngineStatus::Failed(_)
        ) {
            return Err(EngineError::NotInitialized);
        }

        self.control.stop.store(false, Ordering::SeqCst);
        self.control.paused.store(false, Ordering::SeqCst);
        self.inputs.lock().unwrap().clear();
        self.frame_count.store(0, Ordering::SeqCst);
        self.status = EngineStatus::Running;

        let control = Arc::clone(&self.control);
        let frames = Arc::clone(&self.frame_count);
        let handler = Arc::clone(&self.handler);
        let world_id = session.world_id.clone();

        let spawned = std::thread::Builder::new()
            .name("aether-loopback".into())
            .spawn(move || {
                loop {
                    let (stop, paused) = control.snapshot();
                    if stop {
                        break;
                    }
                    if paused {
                        std::thread::sleep(Duration::from_millis(20));
                        continue;
                    }
                    let frames_done = frames.fetch_add(1, Ordering::SeqCst);
                    handler.call(EngineEvent::Frame {
                        fps: 60.0,
                        frame_time_ms: 1000.0 / 60.0,
                    });
                    // periodic world save: exercises the WorldSaved event path
                    if frames_done > 0 && frames_done % 600 == 599 {
                        handler.call(EngineEvent::WorldSaved { world_id: world_id.clone() });
                    }
                    std::thread::sleep(Duration::from_millis(16));
                }
            })
            .map_err(|e| EngineError::Internal(format!("spawn loopback thread: {e}")))?;
        self.thread = Some(spawned);

        self.handler.call(EngineEvent::State {
            status: EngineStatus::Running,
        });
        Ok(())
    }

    fn send_input(&mut self, event: InputEvent) -> Result<(), EngineError> {
        if !matches!(self.status, EngineStatus::Running | EngineStatus::Paused) {
            return Err(EngineError::NotRunning);
        }
        self.inputs.lock().unwrap().push(event);
        Ok(())
    }

    fn pause(&mut self) -> Result<(), EngineError> {
        if self.status != EngineStatus::Running {
            return Err(EngineError::NotRunning);
        }
        self.control.paused.store(true, Ordering::SeqCst);
        self.status = EngineStatus::Paused;
        self.handler.call(EngineEvent::State {
            status: EngineStatus::Paused,
        });
        Ok(())
    }

    fn resume(&mut self) -> Result<(), EngineError> {
        if self.status != EngineStatus::Paused {
            return Err(EngineError::NotRunning);
        }
        self.control.paused.store(false, Ordering::SeqCst);
        self.status = EngineStatus::Running;
        self.handler.call(EngineEvent::State {
            status: EngineStatus::Running,
        });
        Ok(())
    }

    fn shutdown(&mut self) -> Result<(), EngineError> {
        if !matches!(
            self.status,
            EngineStatus::Running | EngineStatus::Paused | EngineStatus::Failed(_)
        ) {
            return Err(EngineError::NotRunning);
        }
        self.control.stop.store(true, Ordering::SeqCst);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.status = EngineStatus::Stopped;
        self.handler.call(EngineEvent::State {
            status: EngineStatus::Stopped,
        });
        Ok(())
    }

    fn status(&self) -> EngineStatus {
        self.status.clone()
    }

    fn set_event_handler(&mut self, handler: EventHandler) {
        // The manager's handler is Box<dyn Fn ... + Send + Sync>; share it
        // with the engine thread through an Arc.
        let arc: Arc<dyn Fn(EngineEvent) + Send + Sync> = Arc::from(handler);
        if let Ok(mut guard) = self.handler.0.lock() {
            *guard = Some(arc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(world: &str) -> GameSession {
        GameSession {
            world_id: world.into(),
            world_name: world.into(),
            mode: aether_api::SessionMode::Singleplayer,
            render_distance: 8,
            account: None,
        }
    }

    #[test]
    fn lifecycle_and_events() {
        let mut engine = LoopbackEngine::new();
        engine.initialize(EngineConfig::default()).unwrap();
        engine.start_session(session("w1")).unwrap();

        std::thread::sleep(Duration::from_millis(80));
        let frames = engine.frame_count();
        assert!(frames >= 3, "emitted {frames} frames in 80ms");

        engine.send_input(InputEvent::look(0.5, 0.5)).unwrap();
        engine.pause().unwrap();
        engine.send_input(InputEvent::key("Space", true)).unwrap();
        engine.resume().unwrap();
        engine.shutdown().unwrap();

        assert_eq!(engine.status(), EngineStatus::Stopped);
        assert_eq!(engine.recorded_inputs().len(), 2);
    }

    #[test]
    fn wrong_state_operations_are_errors() {
        let mut engine = LoopbackEngine::new();
        assert!(matches!(
            engine.start_session(session("w")),
            Err(EngineError::NotInitialized)
        ));
        engine.initialize(EngineConfig::default()).unwrap();
        assert!(matches!(engine.pause(), Err(EngineError::NotRunning)));
    }

    #[test]
    fn event_handler_receives_frames() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        let mut engine = LoopbackEngine::new();
        engine.set_event_handler(Box::new(move |ev| {
            sink.lock().unwrap().push(ev);
        }));
        engine.initialize(EngineConfig::default()).unwrap();
        engine.start_session(session("w")).unwrap();
        std::thread::sleep(Duration::from_millis(60));
        engine.shutdown().unwrap();
        let got = events.lock().unwrap();
        assert!(
            got.iter().any(|e| matches!(e, EngineEvent::Frame { .. })),
            "handler saw {got:?}"
        );
        assert!(
            got.iter().any(|e| matches!(e, EngineEvent::State { status: EngineStatus::Stopped, .. })),
            "handler saw stop state"
        );
    }
}
