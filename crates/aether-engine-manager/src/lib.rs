//! # aether-engine-manager
//!
//! Selects and manages game engines (MTS-001 sections 3 and 5).
//!
//! Three hard rules enforced here, straight from the spec:
//!
//! 1. **No silent engine switching** ("The application must not silently
//!    switch engines if a game installation is incompatible"): selecting
//!    an incompatible engine is an explicit `Err`.
//! 2. **One active engine**: a `Box<dyn GameEngine>` has exactly one owner
//!    — this manager. No UI component may call engine internals (P1).
//! 3. **Lifecycle discipline**: `pause`/`resume`/`send_input` are only
//!    valid in the states that can honor them; everything else is a typed
//!    error, never a crash.
//!
//! The manager also owns the event pipeline: engines report
//! [`EngineEvent`]s through the handler installed at select-time, the
//! manager serializes them for the FFI poll channel (`aether_poll_event`)
//! and forwards them to the application callback.

use aether_api::{
    compatible, EngineConfig, EngineError, EngineEvent, EngineId, EngineInfo, EngineStatus,
    EventHandler, GameEngine, GameSession, InputEvent,
};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Callback used by the application (FFI layer) for engine events:
/// typed event; the FFI layer serializes to `(kind_code, json)` itself.
pub type EventForwarder = Box<dyn Fn(EngineEvent) + Send + Sync>;

#[derive(Default)]
struct SharedEvents {
    queue: Mutex<VecDeque<String>>,
    forwarder: Mutex<Option<EventForwarder>>,
}

impl SharedEvents {
    fn deliver(&self, event: EngineEvent) {
        // Envelope for the poll channel: {"kind":"frame","kind_code":2,
        // "payload":{...}} — payload rides along so frontends can route
        // with one parser.
        let payload = serde_json::to_string(&event).unwrap_or_default();
        let envelope = serde_json::json!({
            "kind": event.kind(),
            "kind_code": event.kind_code(),
            "payload": payload,
        })
        .to_string();
        if let Ok(mut queue) = self.queue.lock() {
            // bound the queue: a stuck frontend must not leak memory
            if queue.len() > 4096 {
                queue.pop_front();
            }
            queue.push_back(envelope);
        }
        if let Ok(guard) = self.forwarder.lock() {
            if let Some(fwd) = guard.as_ref() {
                fwd(event);
            }
        }
    }
}

/// Selects, configures and supervises registered engines.
pub struct EngineManager {
    engines: Vec<Box<dyn GameEngine>>,
    active_index: Option<usize>,
    events: Arc<SharedEvents>,
    /// The last session handed to the engine (for diagnostics).
    last_session: Option<GameSession>,
}

impl Default for EngineManager {
    fn default() -> Self {
        EngineManager::new()
    }
}

impl EngineManager {
    pub fn new() -> EngineManager {
        EngineManager {
            engines: Vec::new(),
            active_index: None,
            events: Arc::new(SharedEvents::default()),
            last_session: None,
        }
    }

    /// Register an engine (application wiring at startup).
    pub fn register(&mut self, engine: Box<dyn GameEngine>) {
        self.engines.push(engine);
    }

    /// Identity cards of every registered engine (JSON shape for FFI).
    pub fn engine_infos(&self) -> Vec<EngineInfo> {
        self.engines.iter().map(|e| e.engine_info()).collect()
    }

    /// Install the application-level event forwarder. Every engine event
    /// is both queued (for polling) and forwarded (for callbacks).
    pub fn set_forwarder(&mut self, forwarder: EventForwarder) {
        if let Ok(mut guard) = self.events.forwarder.lock() {
            *guard = Some(forwarder);
        }
    }

    /// The engine chosen by the user's profile, if any.
    pub fn active_engine(&self) -> Option<&dyn GameEngine> {
        self.active_index.map(|i| self.engines[i].as_ref())
    }

    pub fn active_status(&self) -> EngineStatus {
        self.active_engine()
            .map(|e| e.status())
            .unwrap_or(EngineStatus::Uninitialized)
    }

    pub fn last_session(&self) -> Option<&GameSession> {
        self.last_session.as_ref()
    }

    /// Select an engine *explicitly* by id. Incompatible configurations
    /// are a hard error — never a fallback to another engine.
    pub fn select(&mut self, id: EngineId, config: EngineConfig) -> Result<(), EngineError> {
        let index = self
            .engines
            .iter()
            .position(|e| e.engine_info().id == id)
            .ok_or_else(|| EngineError::Unavailable(format!("engine {id} not registered")))?;

        // validate config range first so engines see only sane values
        config.validate()?;

        let info = self.engines[index].engine_info();
        compatible(&info, &config)?;

        // switching engines mid-session is refused: stop first.
        if let Some(active) = self.active_index {
            match self.engines[active].status() {
                EngineStatus::Running | EngineStatus::Paused => {
                    return Err(EngineError::AlreadyRunning(
                        "stop the active session before selecting another engine".into(),
                    ));
                }
                _ => {}
            }
        }

        // install the shared event handler that feeds queue + forwarder
        let events = Arc::clone(&self.events);
        let handler: EventHandler = Box::new(move |event: EngineEvent| {
            events.deliver(event);
        });
        self.engines[index].set_event_handler(handler);
        self.engines[index].initialize(config)?;
        self.active_index = Some(index);
        Ok(())
    }

    /// Start a session on the selected engine.
    pub fn start_session(&mut self, session: GameSession) -> Result<(), EngineError> {
        let index = self.active_index.ok_or(EngineError::NotInitialized)?;
        self.engines[index].start_session(session.clone())?;
        self.last_session = Some(session);
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), EngineError> {
        let index = self.active_index.ok_or(EngineError::NotRunning)?;
        self.engines[index].pause()
    }

    pub fn resume(&mut self) -> Result<(), EngineError> {
        let index = self.active_index.ok_or(EngineError::NotRunning)?;
        self.engines[index].resume()
    }

    pub fn stop(&mut self) -> Result<(), EngineError> {
        let index = self.active_index.ok_or(EngineError::NotRunning)?;
        self.engines[index].shutdown()
    }

    /// Route an input event to the active engine (Running or Paused only).
    pub fn send_input(&mut self, event: InputEvent) -> Result<(), EngineError> {
        let index = self.active_index.ok_or(EngineError::NotRunning)?;
        let status = self.engines[index].status();
        match status {
            EngineStatus::Running | EngineStatus::Paused => self.engines[index].send_input(event),
            _ => Err(EngineError::NotRunning),
        }
    }

    /// Drain one queued event for the FFI poll channel.
    pub fn poll_event(&mut self) -> Option<String> {
        self.events
            .queue
            .lock()
            .ok()
            .and_then(|mut q| q.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_test_engine::LoopbackEngine;

    fn manager_with_loopback() -> EngineManager {
        let mut m = EngineManager::new();
        m.register(Box::new(LoopbackEngine::new()));
        m
    }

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
    fn select_initialize_and_lifecycle() {
        let mut m = manager_with_loopback();
        m.select(EngineId::Test, EngineConfig::default()).unwrap();
        assert_eq!(m.active_status(), EngineStatus::Initialized);

        m.start_session(session("w")).unwrap();
        assert_eq!(m.active_status(), EngineStatus::Running);

        m.pause().unwrap();
        assert_eq!(m.active_status(), EngineStatus::Paused);
        m.resume().unwrap();
        m.stop().unwrap();
        assert_eq!(m.active_status(), EngineStatus::Stopped);
    }

    #[test]
    fn incompatible_config_is_an_error_never_a_fallback() {
        let mut m = manager_with_loopback();
        let mut cfg = EngineConfig::default();
        // LoopbackEngine max_render_distance is 32 (see aether-test-engine)
        cfg.render_distance = 32;
        assert!(m.select(EngineId::Test, cfg).is_ok());

        let mut m2 = manager_with_loopback();
        let mut bad = EngineConfig::default();
        bad.render_distance = 33; // > 32 -> hard error, no fallback
        assert!(matches!(
            m2.select(EngineId::Test, bad),
            Err(EngineError::InvalidConfig(_))
        ));
    }

    #[test]
    fn unregistered_engine_is_unavailable() {
        let mut m = manager_with_loopback();
        assert!(matches!(
            m.select(EngineId::Native, EngineConfig::default()),
            Err(EngineError::Unavailable(_))
        ));
    }

    #[test]
    fn input_requires_running_session() {
        let mut m = manager_with_loopback();
        assert!(matches!(
            m.send_input(InputEvent::look(1.0, 1.0)),
            Err(EngineError::NotRunning)
        ));
        m.select(EngineId::Test, EngineConfig::default()).unwrap();
        assert!(m.send_input(InputEvent::look(1.0, 1.0)).is_err());
    }

    #[test]
    fn events_are_queued_for_polling() {
        let mut m = manager_with_loopback();
        m.select(EngineId::Test, EngineConfig::default()).unwrap();
        m.start_session(session("w")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(120));
        let mut seen = 0;
        while let Some(_json) = m.poll_event() {
            seen += 1;
        }
        assert!(seen > 0, "loopback engine emitted {seen} events");
    }

    #[test]
    fn events_forward_to_the_application_callback() {
        let hits = Arc::new(Mutex::new(0));
        let sink = Arc::clone(&hits);
        let mut m = manager_with_loopback();
        m.set_forwarder(Box::new(move |_event| {
            let mut g = sink.lock().unwrap();
            *g += 1;
        }));
        m.select(EngineId::Test, EngineConfig::default()).unwrap();
        m.start_session(session("w")).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(80));
        m.stop().unwrap();
        let got = *hits.lock().unwrap();
        assert!(got > 0, "forwarder saw {got} events");
    }
}
