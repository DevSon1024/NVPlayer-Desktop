use serde::Serialize;
use thiserror::Error;

/// Typed, serializable backend errors returned across the Tauri IPC boundary.
#[derive(Debug, Error, Serialize)]
#[serde(tag = "code", content = "message")]
pub enum AppError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Internal runtime error: {0}")]
    Internal(String),
}

pub type AppResult<T> = Result<T, AppError>;

