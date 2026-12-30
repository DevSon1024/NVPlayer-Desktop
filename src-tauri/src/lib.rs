pub mod app;
pub mod commands;
pub mod db;
pub mod errors;
pub mod library;
pub mod metadata;
pub mod player;
pub mod services;
pub mod windows;

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use tauri::{Emitter, Manager};

use app::state::AppState;
use commands::database::{
    db_backup_create, db_backup_restore, db_get_status, db_library_add_or_update,
    db_library_clear_thumbnail_keys, db_library_get_all, db_library_get_recent, db_library_remove,
    db_library_search, db_library_update_metadata, db_library_update_position,
    db_library_update_thumbnail_key, db_playlist_add_files, db_playlist_add_items,
    db_playlist_create, db_playlist_delete, db_playlist_get_all, db_playlist_get_details,
    db_playlist_remove_item, db_playlist_rename, db_playlist_reorder_items,
    db_settings_export_json, db_settings_get_all, db_settings_import_json, db_settings_reset,
    db_settings_set, db_settings_set_all,
};
use commands::diagnostics::{
    app_get_info, app_get_logs, app_get_poc_video, app_get_security_state, app_ping,
    app_runtime_diagnostics, app_system_hardware_info,
};
use commands::dialogs::{
    dialog_export_settings_file, dialog_import_settings_file, dialog_pick_files,
    dialog_pick_folder, dialog_save_file, shell_show_item_in_folder,
};
use commands::library::{
    add_library_root, get_library_roots, hydrate_video_metadata, list_explorer_directory,
    prune_deleted_library_data, remove_library_root, scan_library, select_library_folder,
};
use commands::lifecycle::{
    app_get_lifecycle_status, app_initialize, app_shutdown, app_take_pending_open_file,
    app_validate_path,
};
use commands::metadata::{
    metadata_cleanup_cache, metadata_clear_cache, metadata_extract_media, metadata_get_status,
    metadata_get_thumbnail_path, metadata_refresh_all,
};
use commands::player::{
    app_test_native_mpv, player_add_subtitle_file, player_capture_frame,
    player_check_ytdlp_available, player_frame_back_step, player_frame_step, player_get_media_info,
    player_get_playback_status, player_get_property, player_get_status, player_get_tracks,
    player_initialize, player_load_file, player_load_network_stream, player_pause, player_play,
    player_seek, player_set_audio_delay, player_set_audio_track, player_set_muted,
    player_set_property, player_set_speed, player_set_subtitle_color, player_set_subtitle_delay,
    player_set_subtitle_font_size, player_set_subtitle_track, player_set_subtitles_visible,
    player_set_volume, player_shutdown, player_toggle_mute, player_toggle_pause,
    player_update_ytdlp,
};
use commands::window::{
    overlay_notify_interaction, overlay_send_action, overlay_send_activity,
    overlay_set_ignore_mouse, overlay_sync_state, window_close, window_get_default_player_status,
    window_get_state, window_get_system_theme, window_get_video_surface_status,
    window_is_fullscreen, window_is_maximized, window_is_minimized, window_maximize,
    window_minimize, window_open_default_apps_settings, window_register_default_player,
    window_set_fullscreen, window_set_title_bar_theme, window_set_video_bounds,
    window_show_video_context_menu, window_toggle_fullscreen, window_unmaximize,
};
use services::diagnostics::LogLevel;

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Closes the named mutex handle created by CreateMutexW.
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance_or_focus() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    let mutex_name: Vec<u16> = "Local\\NosvedPlayerDesktop_SingleInstance\0"
        .encode_utf16()
        .collect();
    // SAFETY: Creates or opens a per-session named mutex to prevent duplicate instances.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if handle.is_null() {
        return Some(SingleInstanceGuard(std::ptr::null_mut()));
    }
    // SAFETY: Reads thread-local Win32 error immediately after CreateMutexW.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title: Vec<u16> = "Nosved Player Desktop\0".encode_utf16().collect();
        // SAFETY: Finds and restores the existing main application window.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(handle);
            let existing_hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !existing_hwnd.is_null() {
                if IsIconic(existing_hwnd) != 0 {
                    let _ = ShowWindow(existing_hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(existing_hwnd);
            }
        }
        return None;
    }
    Some(SingleInstanceGuard(handle))
}

/// Configures and launches the Tauri 2 desktop runtime with deterministic lifecycle hooks.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance_or_focus() {
        Some(guard) => guard,
        None => return,
    };

    let app = tauri::Builder::default()
        .manage(AppState::new())
        .register_asynchronous_uri_scheme_protocol("nosved-thumb", |_ctx, request, responder| {
            let uri = request.uri().to_string();
            tauri::async_runtime::spawn_blocking(move || {
                let key_opt = crate::metadata::extract_thumbnail_key_from_uri(&uri);
                match key_opt {
                    None => {
                        let res = tauri::http::Response::builder()
                            .status(tauri::http::StatusCode::BAD_REQUEST)
                            .header(tauri::http::header::CONTENT_TYPE, "text/plain")
                            .header(tauri::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                            .body(b"Invalid thumbnail key".to_vec())
                            .unwrap();
                        responder.respond(res);
                    }
                    Some(key) => {
                        let thumb_path_opt = crate::metadata::resolve_thumbnail_path(&key).ok().flatten();
                        match thumb_path_opt {
                            None => {
                                let res = tauri::http::Response::builder()
                                    .status(tauri::http::StatusCode::NOT_FOUND)
                                    .header(tauri::http::header::CONTENT_TYPE, "text/plain")
                                    .header(tauri::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                    .body(b"Thumbnail not found".to_vec())
                                    .unwrap();
                                responder.respond(res);
                            }
                            Some(thumb_path) => match std::fs::read(&thumb_path) {
                                Ok(bytes) => {
                                    let res = tauri::http::Response::builder()
                                        .status(tauri::http::StatusCode::OK)
                                        .header(tauri::http::header::CONTENT_TYPE, "image/jpeg")
                                        .header(tauri::http::header::CACHE_CONTROL, "no-cache, must-revalidate")
                                        .header(tauri::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                        .body(bytes)
                                        .unwrap();
                                    responder.respond(res);
                                }
                                Err(_) => {
                                    let res = tauri::http::Response::builder()
                                        .status(tauri::http::StatusCode::INTERNAL_SERVER_ERROR)
                                        .header(tauri::http::header::CONTENT_TYPE, "text/plain")
                                        .header(tauri::http::header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                                        .body(b"Failed to read thumbnail file".to_vec())
                                        .unwrap();
                                    responder.respond(res);
                                }
                            },
                        }
                    }
                }
            });
        })
        .setup(|app| {
            let state = app.state::<AppState>();
            state.initialize().map_err(|err| {
                std::io::Error::other(err.to_string())
            })?;

            if let Ok(res_dir) = app.path().resource_dir() {
                state.player().set_resource_dir(res_dir);
            }

            #[cfg(windows)]
            {
                let _ = crate::windows::file_association::register_default_player();
                for arg in std::env::args().skip(1) {
                    if arg.starts_with('-') {
                        continue;
                    }
                    if let Ok(valid_path) = crate::app::paths::validate_local_path_syntax(&arg, "cliFile") {
                        if valid_path.is_file() {
                            state.set_pending_open_file(Some(valid_path.to_string_lossy().into_owned()));
                            break;
                        }
                    }
                }
            }

            #[cfg(windows)]
            if let Some(main_win) = app.get_webview_window("main") {
                let _ = main_win.set_icon(tauri::include_image!("icons/icon.png"));
                match main_win.hwnd() {
                    Ok(raw_hwnd) => {
                        let parent_hwnd = raw_hwnd.0 as isize;
                        let initially_focused = main_win.is_focused().unwrap_or(true);
                        let media_key_handle = app.handle().clone();
                        crate::windows::media_keys::install(
                            parent_hwnd,
                            Arc::new(move |action: &str| {
                                let _ = media_key_handle.emit("media:hardware-key", action);
                            }),
                            initially_focused,
                        );
                        match state.windows().create_video_surface(parent_hwnd) {
                            Ok(child_hwnd) => {
                                state.player().set_video_window_hwnd(Some(child_hwnd));
                                state.diagnostics().record(
                                    LogLevel::Info,
                                    "window",
                                    format!(
                                        "Native video child surface attached (parent={parent_hwnd}, child={child_hwnd})"
                                    ),
                                );
                            }
                            Err(err) => {
                                state.diagnostics().record(
                                    LogLevel::Error,
                                    "window",
                                    format!("Failed to attach native video surface: {err}"),
                                );
                            }
                        }
                    }
                    Err(err) => {
                        state.diagnostics().record(
                            LogLevel::Error,
                            "window",
                            format!("Failed to resolve main window HWND: {err}"),
                        );
                    }
                }
            }

            let cursor_active_handle = app.handle().clone();
            state.windows().set_user_active_emitter(Some(Arc::new(move || {
                let _ = cursor_active_handle.emit("window:user-active", ());
            })));

            let status_handle = app.handle().clone();
            let fs_handle = app.handle().clone();
            let db_for_events = Arc::clone(state.database());
            let last_saved_pos_ms = Arc::new(AtomicI64::new(0));
            let skip_poc_persist =
                cfg!(debug_assertions) && std::env::var_os("NOSVED_POC_VIDEO").is_some();

            state.player().set_emitters(
                Some(Arc::new(move |status| {
                    if !skip_poc_persist {
                        if let Some(ref current_file) = status.current_file {
                            if !crate::app::paths::is_network_url(current_file) {
                                let has_meta = status.duration.is_some()
                                    || status.video_width.is_some()
                                    || status.video_height.is_some();
                                let pos_to_save = match status.position {
                                    Some(pos) if pos > 1.0 => {
                                        let now_ms = crate::db::current_epoch_millis();
                                        let prev_ms = last_saved_pos_ms.load(Ordering::Relaxed);
                                        let ended = matches!(
                                            status.media_state,
                                            crate::player::state::MediaPlaybackState::Ended
                                        );
                                        if now_ms - prev_ms > 4000 || status.paused || ended {
                                            last_saved_pos_ms.store(now_ms, Ordering::Relaxed);
                                            Some(pos)
                                        } else {
                                            None
                                        }
                                    }
                                    _ => None,
                                };

                                if has_meta || pos_to_save.is_some() {
                                    let db_clone = Arc::clone(&db_for_events);
                                    let file_clone = current_file.clone();
                                    let dur = status.duration;
                                    let vw = status.video_width.map(i64::from);
                                    let vh = status.video_height.map(i64::from);
                                    tauri::async_runtime::spawn_blocking(move || {
                                        if has_meta {
                                            let _ = db_clone.add_or_update_media(
                                                &file_clone,
                                                Some(crate::db::AddOrUpdateMediaMetadata {
                                                    duration: dur,
                                                    video_width: vw,
                                                    video_height: vh,
                                                }),
                                            );
                                        }
                                        if let Some(pos) = pos_to_save {
                                            let _ = db_clone.update_playback_position(
                                                &file_clone,
                                                pos,
                                                dur,
                                            );
                                        }
                                    });
                                }
                            }
                        }
                    }
                    let _ = status_handle.emit("player:playback-status-update", status);
                })),
                Some(Arc::new(move || {
                    let _ = fs_handle.emit("window:video-double-clicked", ());
                })),
            );

            let meta_status_handle = app.handle().clone();
            let meta_update_handle = app.handle().clone();
            state.metadata().set_emitters(
                Some(Arc::new(move |status| {
                    let _ = meta_status_handle.emit("metadata:status-updated", status);
                })),
                Some(Arc::new(move |media| {
                    let _ = meta_update_handle.emit("media:metadata-updated", media);
                })),
            );

            let lib_meta_handle = app.handle().clone();
            state.library_hydrator().set_emitter(Some(Arc::new(move |ev| {
                let _ = lib_meta_handle.emit("library:metadata-updated", ev);
            })));

            let lib_fs_handle = app.handle().clone();
            state.library_watcher().set_emitter(Some(Arc::new(move |ev| {
                let _ = lib_fs_handle.emit("library:fs-changed", ev);
            })));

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
            app_system_hardware_info,
            app_get_logs,
            app_get_poc_video,
            app_test_native_mpv,
            app_initialize,
            app_shutdown,
            app_get_lifecycle_status,
            app_validate_path,
            app_take_pending_open_file,
            player_initialize,
            player_get_status,
            player_shutdown,
            player_load_file,
            player_load_network_stream,
            player_check_ytdlp_available,
            player_update_ytdlp,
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
            player_capture_frame,
            player_get_tracks,
            player_get_media_info,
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
            window_show_video_context_menu,
            overlay_set_ignore_mouse,
            overlay_notify_interaction,
            overlay_sync_state,
            overlay_send_action,
            overlay_send_activity,
            window_set_title_bar_theme,
            window_set_video_bounds,
            window_get_state,
            window_get_video_surface_status,
            window_minimize,
            window_maximize,
            window_unmaximize,
            window_close,
            window_is_maximized,
            window_is_minimized,
            window_get_system_theme,
            window_get_default_player_status,
            window_register_default_player,
            window_open_default_apps_settings,
            db_get_status,
            db_library_get_all,
            db_library_get_recent,
            db_library_search,
            db_library_add_or_update,
            db_library_remove,
            db_library_update_position,
            db_library_update_metadata,
            db_library_update_thumbnail_key,
            db_library_clear_thumbnail_keys,
            db_playlist_create,
            db_playlist_rename,
            db_playlist_delete,
            db_playlist_get_all,
            db_playlist_get_details,
            db_playlist_add_items,
            db_playlist_add_files,
            db_playlist_remove_item,
            db_playlist_reorder_items,
            db_settings_get_all,
            db_settings_set,
            db_settings_set_all,
            db_settings_reset,
            db_settings_export_json,
            db_settings_import_json,
            db_backup_create,
            db_backup_restore,
            metadata_extract_media,
            metadata_refresh_all,
            metadata_cleanup_cache,
            metadata_clear_cache,
            metadata_get_status,
            metadata_get_thumbnail_path,
            dialog_pick_files,
            dialog_pick_folder,
            dialog_save_file,
            dialog_export_settings_file,
            dialog_import_settings_file,
            shell_show_item_in_folder,
            select_library_folder,
            get_library_roots,
            add_library_root,
            remove_library_root,
            scan_library,
            list_explorer_directory,
            hydrate_video_metadata,
            prune_deleted_library_data,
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
                        format!(
                            "Blocked window close while active resources failed teardown: {err}"
                        ),
                    );
                    return;
                }
            }
            crate::windows::overlay_window::destroy_overlay(app_handle);
        }
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Resized(size),
            ..
        } if label == "main" => {
            let state = app_handle.state::<AppState>();
            let was_min = state.windows().is_minimized().unwrap_or(false);
            let is_min = size.width == 0
                || size.height == 0
                || app_handle
                    .get_webview_window("main")
                    .and_then(|w| w.is_minimized().ok())
                    .unwrap_or(false);
            let _ = state.windows().set_minimized(is_min);
            if was_min && !is_min {
                let _ = app_handle.emit("window:restored", ());
            }
            let is_max = app_handle
                .get_webview_window("main")
                .and_then(|w| w.is_maximized().ok())
                .unwrap_or(false);
            let _ = state.windows().set_maximized(is_max);
            let _ = app_handle.emit("window:resized", (size.width, size.height));
            if state.windows().is_fullscreen().unwrap_or(false) {
                let _ = crate::windows::overlay_window::sync_overlay_bounds(app_handle);
            }
        }
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Focused(focused),
            ..
        } if label == "main" => {
            crate::windows::media_keys::set_foreground_hotkeys(focused);
            let _ = app_handle.emit("window:focus-change", focused);
        }
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::ThemeChanged(_theme),
            ..
        } if label == "main" => {
            let state = app_handle.state::<AppState>();
            let _ = state.windows().sync_system_theme();
            let _ = app_handle.emit("window:theme-changed", ());
        }
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::ScaleFactorChanged { scale_factor, .. },
            ..
        } if label == "main" => {
            let state = app_handle.state::<AppState>();
            state.diagnostics().record(
                LogLevel::Info,
                "window",
                format!("Display scale factor changed to {scale_factor}"),
            );
            let _ = app_handle.emit("window:scale-factor-changed", scale_factor);
            if state.windows().is_fullscreen().unwrap_or(false) {
                let _ = crate::windows::overlay_window::sync_overlay_bounds(app_handle);
            }
        }
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::Destroyed,
            ..
        } if label == "main" => {
            crate::windows::media_keys::uninstall();
            crate::windows::overlay_window::destroy_overlay(app_handle);
            let state = app_handle.state::<AppState>();
            if state.has_active_resources() {
                let _ = state.shutdown();
            }
            app_handle.exit(0);
        }
        tauri::RunEvent::ExitRequested { api, .. } => {
            let state = app_handle.state::<AppState>();
            if state.has_active_resources() {
                if let Err(err) = state.shutdown() {
                    api.prevent_exit();
                    state.diagnostics().record(
                        LogLevel::Error,
                        "shutdown",
                        format!(
                            "Blocked process exit while native resources remained active: {err}"
                        ),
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
