use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::errors::AppResult;

pub const OVERLAY_LABEL: &str = "overlay";
pub const OVERLAY_LOGICAL_WIDTH: f64 = 580.0;
pub const OVERLAY_LOGICAL_HEIGHT: f64 = 310.0;

#[cfg(windows)]
mod win32 {
    use super::*;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOPMOST,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    pub fn apply_non_activating_style(window: &WebviewWindow, transparent_click_through: bool) {
        if let Ok(hwnd_val) = window.hwnd() {
            let hwnd = hwnd_val.0 as HWND;
            // SAFETY: hwnd refers to a live Tauri window HWND; styles configure non-activating topmost overlay.
            unsafe {
                let cur_ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
                let mut target = cur_ex | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
                if transparent_click_through {
                    target |= WS_EX_TRANSPARENT;
                } else {
                    target &= !WS_EX_TRANSPARENT;
                }
                if cur_ex != target {
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, target as isize);
                    SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }
        }
    }

    pub fn show_no_activate(window: &WebviewWindow) {
        if let Ok(hwnd_val) = window.hwnd() {
            let hwnd = hwnd_val.0 as HWND;
            // SAFETY: ShowWindow with SW_SHOWNOACTIVATE prevents focus theft from main window.
            unsafe {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
        }
    }

    pub fn hide_window(window: &WebviewWindow) {
        if let Ok(hwnd_val) = window.hwnd() {
            let hwnd = hwnd_val.0 as HWND;
            // SAFETY: ShowWindow with SW_HIDE hides the overlay window cleanly.
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
}

pub fn get_overlay_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(OVERLAY_LABEL)
}

pub fn sync_overlay_bounds(app: &AppHandle) -> AppResult<()> {
    let overlay_win = match get_overlay_window(app) {
        Some(w) => w,
        None => return Ok(()),
    };
    let main_win = match app.get_webview_window("main") {
        Some(w) => w,
        None => return Ok(()),
    };

    let monitor = main_win
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| main_win.primary_monitor().ok().flatten());

    if let Some(mon) = monitor {
        let scale = mon.scale_factor();
        let mon_pos = mon.position();
        let mon_size = mon.size();

        let width_px = (OVERLAY_LOGICAL_WIDTH * scale).round() as u32;
        let height_px = (OVERLAY_LOGICAL_HEIGHT * scale).round() as u32;

        let x_px = mon_pos.x + (mon_size.width as i32 - width_px as i32) / 2;
        let y_px = mon_pos.y + mon_size.height as i32 - height_px as i32;

        let _ = overlay_win.set_size(PhysicalSize::new(width_px, height_px));
        let _ = overlay_win.set_position(PhysicalPosition::new(x_px, y_px));
        let _ = overlay_win.set_always_on_top(true);

        #[cfg(windows)]
        win32::apply_non_activating_style(&overlay_win, true);
    }

    Ok(())
}

pub fn show_overlay(app: &AppHandle) -> AppResult<()> {
    if let Some(overlay_win) = get_overlay_window(app) {
        sync_overlay_bounds(app)?;
        let _ = overlay_win.set_always_on_top(true);
        let _ = overlay_win.set_ignore_cursor_events(true);

        #[cfg(windows)]
        {
            win32::apply_non_activating_style(&overlay_win, true);
            win32::show_no_activate(&overlay_win);
        }

        #[cfg(not(windows))]
        {
            let _ = overlay_win.show();
        }
    }
    Ok(())
}

pub fn hide_overlay(app: &AppHandle) -> AppResult<()> {
    if let Some(overlay_win) = get_overlay_window(app) {
        let _ = overlay_win.set_ignore_cursor_events(true);

        #[cfg(windows)]
        {
            win32::hide_window(&overlay_win);
        }

        #[cfg(not(windows))]
        {
            let _ = overlay_win.hide();
        }
    }
    Ok(())
}

pub fn set_overlay_ignore_mouse(
    app: &AppHandle,
    ignore: bool,
    _forward: Option<bool>,
) -> AppResult<()> {
    if let Some(overlay_win) = get_overlay_window(app) {
        let _ = overlay_win.set_ignore_cursor_events(ignore);

        #[cfg(windows)]
        win32::apply_non_activating_style(&overlay_win, ignore);
    }
    Ok(())
}

