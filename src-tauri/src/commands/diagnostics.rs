use serde::Serialize;
use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::errors::{AppError, AppResult};
use crate::services::diagnostics::{current_timestamp_ms, DiagnosticLogEntry};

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
pub struct SecurityStateResponse {
    pub context_isolated: bool,
    pub node_integration_disabled: bool,
    pub sandbox_enabled: bool,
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

pub fn build_security_state() -> SecurityStateResponse {
    SecurityStateResponse {
        context_isolated: true,
        node_integration_disabled: true,
        sandbox_enabled: true,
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

pub fn query_logs(state: &AppState, limit: Option<usize>) -> AppResult<Vec<DiagnosticLogEntry>> {
    state.require_active()?;
    let max_entries = match limit {
        Some(0) => {
            return Err(AppError::InvalidInput(
                "limit must be greater than 0".to_string(),
            ));
        }
        Some(n) if n > 500 => {
            return Err(AppError::ValidationFailed(
                "limit cannot exceed 500 log entries".to_string(),
            ));
        }
        Some(n) => n,
        None => 50,
    };
    state.diagnostics().recent_entries(max_entries)
}

#[tauri::command]
pub fn app_ping(state: State<'_, AppState>) -> AppResult<PingResponse> {
    state.require_active()?;
    build_ping_response()
}

#[tauri::command]
pub fn app_get_info(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppInfoResponse> {
    state.require_active()?;
    Ok(build_app_info(&app))
}

#[tauri::command]
pub fn app_get_security_state(state: State<'_, AppState>) -> AppResult<SecurityStateResponse> {
    state.require_active()?;
    Ok(build_security_state())
}

#[tauri::command]
pub fn app_runtime_diagnostics(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<RuntimeDiagnosticsResponse> {
    state.require_active()?;
    Ok(build_runtime_diagnostics(&app))
}

#[tauri::command]
pub fn app_get_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<DiagnosticLogEntry>> {
    query_logs(&state, limit)
}

#[tauri::command]
pub fn app_get_poc_video(state: State<'_, AppState>) -> AppResult<Option<String>> {
    state.require_active()?;
    if cfg!(debug_assertions) {
        Ok(std::env::var("NOSVED_POC_VIDEO")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()))
    } else {
        Ok(None)
    }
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

    #[test]
    fn rejects_invalid_log_limits_and_access_after_shutdown() {
        let state = AppState::new_in_memory();
        assert!(matches!(
            query_logs(&state, Some(10)),
            Err(AppError::NotInitialized(_))
        ));

        state.initialize().expect("init succeeds");
        assert!(matches!(
            query_logs(&state, Some(0)),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            query_logs(&state, Some(999)),
            Err(AppError::ValidationFailed(_))
        ));
        assert!(!query_logs(&state, Some(10)).unwrap().is_empty());

        state.shutdown().expect("shutdown succeeds");
        assert!(matches!(
            query_logs(&state, Some(10)),
            Err(AppError::AlreadyShutdown(_))
        ));
    }
}
