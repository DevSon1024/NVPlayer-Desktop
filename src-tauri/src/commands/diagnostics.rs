use serde::Serialize;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoResponse {
    pub name: String,
    pub version: String,
    pub is_packaged: bool,
    pub platform: String,
    pub arch: String,
    pub runtime: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PingResponse {
    pub status: String,
    pub timestamp: u64,
    pub runtime: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeDiagnosticsResponse {
    pub runtime: String,
    pub tauri_version: String,
    pub app_name: String,
    pub app_version: String,
    pub identifier: String,
    pub platform: String,
    pub arch: String,
    pub debug_build: bool,
    pub native_dll_loaded: bool,
}

pub fn current_timestamp_ms() -> AppResult<u64> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| AppError::Internal(format!("System clock error: {err}")))?;
    u64::try_from(duration.as_millis())
        .map_err(|err| AppError::Internal(format!("Timestamp overflow: {err}")))
}

pub fn build_ping_response() -> AppResult<PingResponse> {
    Ok(PingResponse {
        status: "pong".to_string(),
        timestamp: current_timestamp_ms()?,
        runtime: "tauri".to_string(),
    })
}

pub fn build_app_info(app: &AppHandle) -> AppInfoResponse {
    let pkg = app.package_info();
    AppInfoResponse {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
        is_packaged: !cfg!(debug_assertions),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        runtime: "tauri".to_string(),
    }
}

pub fn build_runtime_diagnostics(app: &AppHandle) -> RuntimeDiagnosticsResponse {
    let pkg = app.package_info();
    RuntimeDiagnosticsResponse {
        runtime: "tauri".to_string(),
        tauri_version: tauri::VERSION.to_string(),
        app_name: pkg.name.clone(),
        app_version: pkg.version.to_string(),
        identifier: app.config().identifier.clone(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        debug_build: cfg!(debug_assertions),
        native_dll_loaded: false,
    }
}

#[tauri::command]
pub fn app_ping() -> AppResult<PingResponse> {
    build_ping_response()
}

#[tauri::command]
pub fn app_get_info(app: AppHandle) -> AppInfoResponse {
    build_app_info(&app)
}

#[tauri::command]
pub fn app_runtime_diagnostics(app: AppHandle) -> RuntimeDiagnosticsResponse {
    build_runtime_diagnostics(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_response_contains_pong_and_timestamp() {
        let ping = build_ping_response().expect("ping response should succeed");
        assert_eq!(ping.status, "pong");
        assert_eq!(ping.runtime, "tauri");
        assert!(ping.timestamp > 0);
    }

    #[test]
    fn ping_response_serializes_with_camel_case_fields() {
        let ping = build_ping_response().expect("ping response should succeed");
        let json = serde_json::to_value(&ping).expect("should serialize");
        assert_eq!(json["status"], "pong");
        assert_eq!(json["runtime"], "tauri");
        assert!(json["timestamp"].as_u64().unwrap_or(0) > 0);
    }
}

