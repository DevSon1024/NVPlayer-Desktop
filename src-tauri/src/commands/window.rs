use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::app::state::AppState;
use crate::errors::{AppError, AppResult};
use crate::services::diagnostics::LogLevel;
use crate::windows::file_association::DefaultPlayerStatus;
use crate::windows::{TitleBarThemeMode, WindowStateSnapshot, WindowSurfaceBounds};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct VideoSurfaceInfo {
    pub attached: bool,
    pub valid: bool,
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

pub fn apply_fullscreen_state(
    app: &AppHandle,
    state: &AppState,
    fullscreen: bool,
) -> AppResult<bool> {
    state.require_active()?;
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::WindowUnavailable("Main window not found".to_string()))?;

    win.set_fullscreen(fullscreen)
        .map_err(|err| AppError::Internal(format!("Failed to set fullscreen: {err}")))?;
    crate::windows::overlay_window::set_main_fullscreen_zorder(app, fullscreen);
    if fullscreen {
        let _ = win.set_focus();
    }

    let updated = state.windows().set_fullscreen(fullscreen)?;
    state.diagnostics().record(
        LogLevel::Info,
        "window",
        format!("Fullscreen updated to {updated}"),
    );
    if !updated {
        let _ = crate::windows::overlay_window::hide_overlay(app);
    }
    let _ = app.emit("window:fullscreen-change", updated);
    Ok(updated)
}

pub fn apply_title_bar_theme(
    state: &AppState,
    theme_mode: &str,
    is_amoled: Option<bool>,
) -> AppResult<TitleBarThemeMode> {
    apply_title_bar_theme_with_colors(state, theme_mode, is_amoled, None, None)
}

pub fn apply_title_bar_theme_with_colors(
    state: &AppState,
    theme_mode: &str,
    is_amoled: Option<bool>,
    caption_color: Option<&str>,
    text_color: Option<&str>,
) -> AppResult<TitleBarThemeMode> {
    state.require_active()?;
    let parsed = TitleBarThemeMode::parse(theme_mode)?;
    let amoled = is_amoled.unwrap_or(false);
    let updated = state.windows().set_title_bar_theme_with_colors(
        parsed,
        amoled,
        caption_color,
        text_color,
    )?;
    state.diagnostics().record(
        LogLevel::Info,
        "window",
        format!("Title bar theme updated: {updated:?} (amoled={amoled})"),
    );
    Ok(updated)
}

pub fn apply_video_bounds(
    state: &AppState,
    bounds: WindowSurfaceBounds,
) -> AppResult<WindowSurfaceBounds> {
    state.require_active()?;
    state.windows().set_video_bounds(bounds)
}

#[tauri::command]
pub fn window_is_fullscreen(state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    state.windows().is_fullscreen()
}

#[tauri::command]
pub fn window_set_fullscreen(
    app: AppHandle,
    state: State<'_, AppState>,
    fullscreen: bool,
) -> AppResult<bool> {
    apply_fullscreen_state(&app, &state, fullscreen)
}

#[tauri::command]
pub fn window_toggle_fullscreen(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    let current = app
        .get_webview_window("main")
        .and_then(|w| w.is_fullscreen().ok())
        .unwrap_or_else(|| state.windows().is_fullscreen().unwrap_or(false));
    apply_fullscreen_state(&app, &state, !current)
}

#[tauri::command]
pub fn window_set_title_bar_theme(
    state: State<'_, AppState>,
    theme_mode: String,
    is_amoled: Option<bool>,
    caption_color: Option<String>,
    text_color: Option<String>,
) -> AppResult<TitleBarThemeMode> {
    apply_title_bar_theme_with_colors(
        &state,
        &theme_mode,
        is_amoled,
        caption_color.as_deref(),
        text_color.as_deref(),
    )
}

#[tauri::command]
pub fn window_set_video_bounds(
    state: State<'_, AppState>,
    bounds: WindowSurfaceBounds,
) -> AppResult<WindowSurfaceBounds> {
    apply_video_bounds(&state, bounds)
}

#[tauri::command]
pub fn window_get_state(state: State<'_, AppState>) -> AppResult<WindowStateSnapshot> {
    state.require_active()?;
    state.windows().snapshot()
}

#[tauri::command]
pub fn window_get_video_surface_status(state: State<'_, AppState>) -> AppResult<VideoSurfaceInfo> {
    state.require_active()?;
    let st = state.windows().video_surface_status()?;
    Ok(VideoSurfaceInfo {
        attached: st.hwnd != 0,
        valid: st.valid,
        visible: st.visible,
        x: st.x,
        y: st.y,
        width: st.width,
        height: st.height,
    })
}

#[tauri::command]
pub fn window_minimize(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::WindowUnavailable("Main window not found".to_string()))?;
    win.minimize()
        .map_err(|err| AppError::Internal(format!("Failed to minimize window: {err}")))?;
    state.windows().set_minimized(true)?;
    Ok(true)
}

#[tauri::command]
pub fn window_maximize(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::WindowUnavailable("Main window not found".to_string()))?;
    win.maximize()
        .map_err(|err| AppError::Internal(format!("Failed to maximize window: {err}")))?;
    state.windows().set_maximized(true)?;
    let _ = app.emit("window:maximized-change", true);
    Ok(true)
}

#[tauri::command]
pub fn window_unmaximize(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::WindowUnavailable("Main window not found".to_string()))?;
    win.unmaximize()
        .map_err(|err| AppError::Internal(format!("Failed to unmaximize window: {err}")))?;
    state.windows().set_maximized(false)?;
    let _ = app.emit("window:maximized-change", false);
    let _ = app.emit("window:restored", ());
    Ok(true)
}

#[tauri::command]
pub fn window_close(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    let win = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::WindowUnavailable("Main window not found".to_string()))?;
    win.close()
        .map_err(|err| AppError::Internal(format!("Failed to close window: {err}")))?;
    Ok(true)
}

#[tauri::command]
pub fn window_is_maximized(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    if let Some(win) = app.get_webview_window("main") {
        win.is_maximized()
            .map_err(|err| AppError::Internal(format!("Failed to check maximized state: {err}")))
    } else {
        state.windows().is_maximized()
    }
}

#[tauri::command]
pub fn window_is_minimized(app: AppHandle, state: State<'_, AppState>) -> AppResult<bool> {
    state.require_active()?;
    if let Some(win) = app.get_webview_window("main") {
        win.is_minimized()
            .map_err(|err| AppError::Internal(format!("Failed to check minimized state: {err}")))
    } else {
        state.windows().is_minimized()
    }
}

#[tauri::command]
pub fn window_get_system_theme() -> AppResult<String> {
    let is_dark = crate::windows::title_bar::query_system_is_dark_mode();
    Ok(if is_dark {
        "dark".to_string()
    } else {
        "light".to_string()
    })
}

#[tauri::command]
pub async fn window_show_video_context_menu(
    app: AppHandle,
    items: Vec<crate::windows::video_context_menu::NativeMenuItem>,
) -> AppResult<Option<String>> {
    crate::windows::video_context_menu::show_video_context_menu(app, items).await
}

#[tauri::command]
pub fn overlay_set_ignore_mouse(
    app: AppHandle,
    ignore: bool,
    forward: Option<bool>,
) -> AppResult<bool> {
    crate::windows::overlay_window::set_overlay_ignore_mouse(&app, ignore, forward)?;
    Ok(true)
}

#[tauri::command]
pub fn overlay_notify_interaction(app: AppHandle, is_interacting: bool) -> AppResult<bool> {
    let _ = app.emit("overlay:interaction-changed", is_interacting);
    Ok(true)
}

#[tauri::command]
pub fn overlay_sync_state(
    app: AppHandle,
    app_state: State<'_, AppState>,
    state: serde_json::Value,
) -> AppResult<bool> {
    if let Some(is_player_fs) = state.get("isPlayerFullscreen").and_then(|v| v.as_bool()) {
        if let Ok(changed) = app_state.windows().set_overlay_visible(is_player_fs) {
            if changed {
                if is_player_fs {
                    let _ = crate::windows::overlay_window::show_overlay(&app);
                } else {
                    let _ = crate::windows::overlay_window::hide_overlay(&app);
                }
            }
        }
        if is_player_fs {
            let show_overlay = state
                .get("showOverlay")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let _ =
                crate::windows::overlay_window::set_overlay_ignore_mouse(&app, !show_overlay, None);
        }
    }
    let _ = app.emit("overlay:state-update", state);
    Ok(true)
}

#[tauri::command]
pub fn overlay_send_action(
    app: AppHandle,
    action: String,
    data: Option<serde_json::Value>,
) -> AppResult<bool> {
    let _ = app.emit(
        "overlay:action",
        serde_json::json!({ "action": action, "data": data }),
    );
    Ok(true)
}

#[tauri::command]
pub fn overlay_send_activity(app: AppHandle) -> AppResult<bool> {
    let _ = app.emit("window:user-active", ());
    Ok(true)
}

#[tauri::command]
pub fn window_get_default_player_status(
    state: State<'_, AppState>,
) -> AppResult<DefaultPlayerStatus> {
    state.require_active()?;
    Ok(crate::windows::file_association::get_default_player_status())
}

#[tauri::command]
pub fn window_register_default_player(
    state: State<'_, AppState>,
) -> AppResult<DefaultPlayerStatus> {
    state.require_active()?;
    let status = crate::windows::file_association::register_default_player()?;
    state.diagnostics().record(
        LogLevel::Info,
        "window",
        "Registered Nosved Player Desktop file associations and Explorer thumbnail icon",
    );
    Ok(status)
}

#[tauri::command]
pub fn window_open_default_apps_settings(
    state: State<'_, AppState>,
) -> AppResult<DefaultPlayerStatus> {
    state.require_active()?;
    let status = crate::windows::file_association::open_windows_default_apps_settings()?;
    state.diagnostics().record(
        LogLevel::Info,
        "window",
        "Opened Windows Default Apps settings for file association selection",
    );
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_bar_theme_validates_arguments_and_blocks_after_shutdown() {
        let state = AppState::new_in_memory();
        state.initialize().expect("init succeeds");

        let invalid = apply_title_bar_theme(&state, "neon", Some(false));
        assert!(matches!(invalid, Err(AppError::InvalidInput(_))));

        let ok = apply_title_bar_theme(&state, "dark", Some(true));
        assert_eq!(ok, Ok(TitleBarThemeMode::Dark));

        state.shutdown().expect("shutdown succeeds");
        let after_shut = apply_title_bar_theme(&state, "light", Some(false));
        assert!(matches!(after_shut, Err(AppError::AlreadyShutdown(_))));
    }

    #[test]
    fn video_bounds_validates_dimensions_and_blocks_after_shutdown() {
        let state = AppState::new_in_memory();
        state.initialize().expect("init succeeds");

        let invalid = apply_video_bounds(
            &state,
            WindowSurfaceBounds {
                x: 0,
                y: 0,
                width: 99999,
                height: 720,
                visible: true,
            },
        );
        assert!(matches!(invalid, Err(AppError::ValidationFailed(_))));

        let valid = apply_video_bounds(
            &state,
            WindowSurfaceBounds {
                x: 10,
                y: 20,
                width: 1280,
                height: 720,
                visible: true,
            },
        );
        assert!(valid.is_ok());

        state.shutdown().expect("shutdown succeeds");
        assert!(matches!(
            apply_video_bounds(&state, WindowSurfaceBounds::default()),
            Err(AppError::AlreadyShutdown(_))
        ));
    }

    #[test]
    fn window_system_theme_query_succeeds() {
        let res = window_get_system_theme();
        assert!(res.is_ok());
        let theme = res.unwrap();
        assert!(theme == "dark" || theme == "light");
    }
}
