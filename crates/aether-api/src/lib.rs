//! # aether-api
//!
//! Shared contracts and types for Project Aether (MTS-001 section 5).
//!
//! This crate is the *only* place where the application core and the game
//! engines meet (principle P1: engine independence). Everything crossing an
//! engine boundary is defined here: [`EngineError`], [`EngineInfo`],
//! [`EngineCapabilities`], [`EngineConfig`], [`GameSession`], [`InputEvent`]
//! and the [`GameEngine`] trait.
//!
//! The trait is the conceptual contract from MTS-001 section 5.1, extended
//! with `status()` and an event handler so that asynchronous engine execution
//! (frames, logs, world saves) can reach the application without the engine
//! knowing anything about the platform it runs on.

pub mod error;
pub mod engine;
pub mod input;
pub mod session;

pub use error::EngineError;
pub use engine::{
    compatible, EngineCapabilities, EngineConfig, EngineEvent, EngineId, EngineInfo,
    EngineStatus, EventHandler, GameEngine, GraphicsPreset, RenderingBackend,
};
pub use input::{InputEvent, PlayerAction, TouchPhase};
pub use session::{GameSession, SessionMode, WorldRef};
