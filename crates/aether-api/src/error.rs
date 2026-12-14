//! Engine and application errors.

/// Errors returned by engine operations. Each variant maps onto the C ABI
/// status codes of `platform/include/aether.h` (see `aether-ffi`).
#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("engine not available: {0}")]
    Unavailable(String),

    #[error("engine not initialized")]
    NotInitialized,

    #[error("engine already initialized")]
    AlreadyInitialized,

    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("session failure: {0}")]
    SessionFailed(String),

    #[error("no session is running")]
    NotRunning,

    #[error("a session is already running: {0}")]
    AlreadyRunning(String),

    #[error("unsupported: {0}")]
    Unsupported(String),

    #[error("world incompatible: {0}")]
    WorldIncompatible(String),

    #[error("internal error: {0}")]
    Internal(String),
}

impl EngineError {
    /// Numeric code matching `aether.h` status codes, used by the FFI layer.
    pub fn status_code(&self) -> i32 {
        match self {
            EngineError::Unavailable(_) => 3,
            EngineError::NotInitialized
            | EngineError::AlreadyInitialized
            | EngineError::NotRunning
            | EngineError::AlreadyRunning(_) => 4,
            EngineError::InvalidConfig(_) | EngineError::WorldIncompatible(_) => 2,
            EngineError::Internal(_) => 1,
            EngineError::SessionFailed(_) | EngineError::Unsupported(_) => 1,
        }
    }
}
