#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;

use nosved_player_desktop_lib::app::state::AppState;
use nosved_player_desktop_lib::windows::TitleBarThemeMode;

slint::include_modules!();

#[cfg(windows)]
fn extract_win32_hwnd(window: &slint::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window_handle();
    if let Ok(win_handle) = handle.window_handle() {
        if let RawWindowHandle::Win32(h) = win_handle.as_raw() {
            return Some(h.hwnd.get());
        }
    }
    None
}

fn apply_saved_theme(ui: &MainWindow, state: &AppState) {
    let settings = state.database().get_all_settings().unwrap_or_default();
    let mode_str = settings
        .get("theme")
        .map(|v| v.as_str())
        .unwrap_or("dark");
    let is_amoled = settings
        .get("amoledMode")
        .map(|v| v == "true")
        .unwrap_or(false);

    let theme_mode = TitleBarThemeMode::parse(mode_str).unwrap_or(TitleBarThemeMode::Dark);
    let _ = state
        .windows()
        .set_title_bar_theme(theme_mode, is_amoled);

    let resolved_dark = match theme_mode {
        TitleBarThemeMode::Light => false,
        TitleBarThemeMode::Dark => true,
        TitleBarThemeMode::System => {
            #[cfg(windows)]
            {
                nosved_player_desktop_lib::windows::title_bar::query_system_is_dark_mode()
            }
            #[cfg(not(windows))]
            {
                true
            }
        }
    };

    let tokens = ui.global::<FluentTokens>();
    if !resolved_dark {
        tokens.set_theme(ThemeKind::Light);
    } else if is_amoled {
        tokens.set_theme(ThemeKind::Amoled);
    } else {
        tokens.set_theme(ThemeKind::Dark);
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let state = Arc::new(AppState::new());
    state.initialize()?;

    let ui = MainWindow::new()?;

    #[cfg(windows)]
    if let Some(hwnd) = extract_win32_hwnd(ui.window()) {
        let _ = state.windows().set_parent_hwnd(hwnd);
    }

    apply_saved_theme(&ui, &state);

    let roots_count = state
        .database()
        .get_library_folders()
        .map(|r| r.len())
        .unwrap_or(0);
    let playlists_count = state
        .database()
        .get_playlists()
        .map(|p| p.len() as i32)
        .unwrap_or(0);
    ui.set_playlist_count(playlists_count);
    ui.set_status_banner(
        format!(
            "Core initialized · {} library root(s) · {} playlist(s)",
            roots_count, playlists_count
        )
        .into(),
    );

    let ui_weak = ui.as_weak();
    ui.on_navigate(move |dest| {
        if let Some(app) = ui_weak.upgrade() {
            let label = match dest {
                NavDestination::Home => "Home",
                NavDestination::Library => "Library",
                NavDestination::Playlists => "Playlists",
                NavDestination::Recent => "Recent",
                NavDestination::Settings => "Settings",
                NavDestination::Player => "Player",
            };
            app.set_status_banner(format!("Active workspace: {label}").into());
        }
    });

    ui.run()?;
    let _ = state.shutdown();
    Ok(())
}
