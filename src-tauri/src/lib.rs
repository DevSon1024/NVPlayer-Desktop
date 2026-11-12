pub mod commands;
pub mod errors;

use commands::diagnostics::{app_get_info, app_ping, app_runtime_diagnostics};

/// Configures and launches the Tauri 2 desktop runtime.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            app_ping,
            app_get_info,
            app_runtime_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Nosved Player Desktop Tauri application");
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

