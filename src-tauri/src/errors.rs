use serde::Serialize;
use thiserror::Error;

/// Typed, serializable backend errors returned across the Tauri IPC boundary.
/// Raw pointers, OS handles, and internal stack details are never exposed.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize)]
#[serde(tag = "code", content = "message")]
pub enum AppError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Validation failed: {0}")]
    ValidationFailed(String),
    #[error("Duplicate initialization rejected: {0}")]
    AlreadyInitialized(String),
    #[error("Service is not initialized: {0}")]
    NotInitialized(String),
    #[error("Application is shutting down: {0}")]
    ShuttingDown(String),
    #[error("Service unavailable after shutdown: {0}")]
    AlreadyShutdown(String),
    #[error("Initialization failed in {service}: {reason}")]
    InitializationFailed { service: String, reason: String },
    #[error("Window unavailable: {0}")]
    WindowUnavailable(String),
    #[error("Internal runtime error: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;
