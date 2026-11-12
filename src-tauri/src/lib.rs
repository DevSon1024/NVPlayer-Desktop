pub mod app;
pub mod commands;
pub mod errors;
pub mod player;
pub mod services;
pub mod windows;

use std::sync::Arc;
use tauri::{Emitter, Manager};

use app::state::AppState;
use commands::diagnostics::{
    app_get_info, app_get_logs, app_get_security_state, app_ping, app_runtime_diagnostics,
};
use commands::lifecycle::{
    app_get_lifecycle_status, app_initialize, app_shutdown, app_validate_path,
};
use commands::player::{
    app_test_native_mpv, player_add_subtitle_file, player_frame_back_step, player_frame_step,
    player_get_playback_status, player_get_property, player_get_status, player_get_tracks,
    player_initialize, player_load_file, player_pause, player_play, player_seek,
    player_set_audio_delay, player_set_audio_track, player_set_muted, player_set_property,
    player_set_speed, player_set_subtitle_color, player_set_subtitle_delay,
    player_set_subtitle_font_size, player_set_subtitle_track, player_set_subtitles_visible,
    player_set_volume, player_shutdown, player_toggle_mute, player_toggle_pause,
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

            if let Ok(res_dir) = app.path().resource_dir() {
                state.player().set_resource_dir(res_dir);
            }

            let status_handle = app.handle().clone();
            let fs_handle = app.handle().clone();
            state.player().set_emitters(
                Some(Arc::new(move |status| {
                    let _ = status_handle.emit("player:playback-status-update", status);
                })),
                Some(Arc::new(move || {
                    let _ = fs_handle.emit("window:video-double-clicked", ());
                })),
            );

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
            app_test_native_mpv,
            app_initialize,
            app_shutdown,
            app_get_lifecycle_status,
            app_validate_path,
            player_initialize,
            player_get_status,
            player_shutdown,
            player_load_file,
            player_play,
            player_pause,
            player_toggle_pause,
            player_seek,
            player_set_volume,
            player_set_muted,
            player_toggle_mute,
            player_get_playback_status,
            player_set_speed,
            player_frame_step,
            player_frame_back_step,
            player_get_tracks,
            player_set_audio_track,
            player_set_subtitle_track,
            player_set_subtitles_visible,
            player_add_subtitle_file,
            player_set_subtitle_delay,
            player_set_subtitle_font_size,
            player_set_subtitle_color,
            player_set_audio_delay,
            player_get_property,
            player_set_property,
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
