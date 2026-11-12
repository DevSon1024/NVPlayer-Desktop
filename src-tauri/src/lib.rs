pub mod app;
pub mod commands;
pub mod errors;
pub mod services;
pub mod windows;

use tauri::Manager;

use app::state::AppState;
use commands::diagnostics::{
    app_get_info, app_get_logs, app_get_security_state, app_ping, app_runtime_diagnostics,
};
use commands::lifecycle::{
    app_get_lifecycle_status, app_initialize, app_shutdown, app_validate_path,
};
use commands::window::{
    window_get_state, window_is_fullscreen, window_set_fullscreen, window_set_title_bar_theme,
    window_set_video_bounds, window_toggle_fullscreen,
};
use services::diagnostics::LogLevel;

/// Configures and launches the Tauri 2 desktop runtime with deterministic lifecycle hooks.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .manage(AppState::new())
        .setup(|app| {
            let state = app.state::<AppState>();
            state.initialize().map_err(|err| {
                std::io::Error::new(std::io::ErrorKind::Other, err.to_string())
            })?;
            state.diagnostics().record(
                LogLevel::Info,
                "core",
                "Nosved Player Desktop Tauri core started",
            );
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_ping,
            app_get_info,
            app_get_security_state,
            app_runtime_diagnostics,
            app_get_logs,
            app_initialize,
            app_shutdown,
            app_get_lifecycle_status,
            app_validate_path,
            window_is_fullscreen,
            window_set_fullscreen,
            window_toggle_fullscreen,
            window_set_title_bar_theme,
            window_set_video_bounds,
            window_get_state,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Nosved Player Desktop Tauri application");

    app.run(|app_handle, event| match event {
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::CloseRequested { api, .. },
            ..
        } if label == "main" => {
            let state = app_handle.state::<AppState>();
            if state.has_active_resources() {
                if let Err(err) = state.shutdown() {
                    api.prevent_close();
                    state.diagnostics().record(
                        LogLevel::Error,
                        "shutdown",
                        format!("Blocked window close while active resources failed teardown: {err}"),
                    );
                }
            }
        }
        tauri::RunEvent::ExitRequested { api, .. } => {
            let state = app_handle.state::<AppState>();
            if state.has_active_resources() {
                if let Err(err) = state.shutdown() {
                    api.prevent_exit();
                    state.diagnostics().record(
                        LogLevel::Error,
                        "shutdown",
                        format!("Blocked process exit while native resources remained active: {err}"),
                    );
                }
            }
        }
        tauri::RunEvent::Exit => {
            let state = app_handle.state::<AppState>();
            let _ = state.shutdown();
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::errors::AppError;

    #[test]
    fn app_error_serializes_without_panicking() {
        let err = AppError::InvalidInput("bad argument".to_string());
        let value = serde_json::to_value(&err).expect("error should serialize cleanly");
        assert_eq!(value["code"], "InvalidInput");
        assert_eq!(value["message"], "bad argument");
    }
}
