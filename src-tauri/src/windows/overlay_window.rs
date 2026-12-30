use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

use crate::errors::AppResult;

pub const OVERLAY_LABEL: &str = "overlay";
pub const OVERLAY_LOGICAL_WIDTH: f64 = 580.0;
pub const OVERLAY_LOGICAL_HEIGHT: f64 = 310.0;

#[cfg(windows)]
mod win32 {
    use super::*;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongPtrW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        GWLP_HWNDPARENT, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_FRAMECHANGED,
        SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
    };

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_TASKBAR_LIST: Guid = Guid {
        data1: 0x56FDF344,
        data2: 0xFD6D,
        data3: 0x11d0,
        data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
    };

    const IID_ITASKBAR_LIST2: Guid = Guid {
        data1: 0x602D4995,
        data2: 0xB13A,
        data3: 0x429b,
        data4: [0xA6, 0x6E, 0x19, 0x35, 0xE4, 0x4F, 0x43, 0x17],
    };

    pub fn mark_fullscreen_window(hwnd: HWND, fullscreen: bool) {
        #[repr(C)]
        struct ITaskbarList2Raw {
            vtbl: *const *const std::ffi::c_void,
        }

        type CoInitializeExFn = unsafe extern "system" fn(*mut std::ffi::c_void, u32) -> i32;
        type CoCreateInstanceFn = unsafe extern "system" fn(
            *const Guid,
            *mut std::ffi::c_void,
            u32,
            *const Guid,
            *mut *mut ITaskbarList2Raw,
        ) -> i32;
        type CoUninitializeFn = unsafe extern "system" fn();

        // SAFETY: Dynamically loads ole32.dll on Windows and calls ITaskbarList2::MarkFullscreenWindow
        // so Windows Explorer keeps the taskbar hidden behind the fullscreen main window.
        unsafe {
            let Ok(ole32) = libloading::Library::new("ole32.dll") else {
                return;
            };
            let Ok(co_init) = ole32.get::<CoInitializeExFn>(b"CoInitializeEx\0") else {
                return;
            };
            let Ok(co_create) = ole32.get::<CoCreateInstanceFn>(b"CoCreateInstance\0") else {
                return;
            };
            let Ok(co_uninit) = ole32.get::<CoUninitializeFn>(b"CoUninitialize\0") else {
                return;
            };

            let hr_init = co_init(std::ptr::null_mut(), 0x2);
            let did_init = hr_init >= 0;

            let mut list_ptr: *mut ITaskbarList2Raw = std::ptr::null_mut();
            let hr = co_create(
                &CLSID_TASKBAR_LIST,
                std::ptr::null_mut(),
                1,
                &IID_ITASKBAR_LIST2,
                &mut list_ptr,
            );
            if hr >= 0 && !list_ptr.is_null() {
                let vtbl = (*list_ptr).vtbl;
                let hr_init_fn: unsafe extern "system" fn(*mut ITaskbarList2Raw) -> i32 =
                    std::mem::transmute(*vtbl.add(3));
                let mark_fn: unsafe extern "system" fn(*mut ITaskbarList2Raw, HWND, i32) -> i32 =
                    std::mem::transmute(*vtbl.add(8));
                let release_fn: unsafe extern "system" fn(*mut ITaskbarList2Raw) -> u32 =
                    std::mem::transmute(*vtbl.add(2));

                if hr_init_fn(list_ptr) >= 0 {
                    let _ = mark_fn(list_ptr, hwnd, if fullscreen { 1 } else { 0 });
                }
                let _ = release_fn(list_ptr);
            }

            if did_init {
                co_uninit();
            }
        }
    }

    pub fn set_main_fullscreen_zorder(window: &WebviewWindow, fullscreen: bool) {
        if let Ok(hwnd_val) = window.hwnd() {
            let hwnd = hwnd_val.0 as HWND;
            // SAFETY: Updates main window monitor bounds, topmost band, and ITaskbarList2 fullscreen state.
            unsafe {
                if fullscreen {
                    let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                    let mut mi: MONITORINFO = std::mem::zeroed();
                    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                    if !hmon.is_null() && GetMonitorInfoW(hmon, &mut mi) != 0 {
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            mi.rcMonitor.left,
                            mi.rcMonitor.top,
                            mi.rcMonitor.right - mi.rcMonitor.left,
                            mi.rcMonitor.bottom - mi.rcMonitor.top,
                            SWP_FRAMECHANGED | SWP_SHOWWINDOW,
                        );
                    } else {
                        SetWindowPos(
                            hwnd,
                            HWND_TOPMOST,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE | SWP_NOSIZE | SWP_FRAMECHANGED,
                        );
                    }
                    let _ = SetForegroundWindow(hwnd);
                } else {
                    SetWindowPos(
                        hwnd,
                        HWND_NOTOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
            }
            mark_fullscreen_window(hwnd, fullscreen);
        }
    }

    pub fn attach_owner(overlay: &WebviewWindow, owner: &WebviewWindow) {
        if let (Ok(ov_hwnd), Ok(main_hwnd)) = (overlay.hwnd(), owner.hwnd()) {
            let ov = ov_hwnd.0 as HWND;
            let main = main_hwnd.0 as HWND;
            // SAFETY: Setting GWLP_HWNDPARENT keeps overlay owned by main.
            unsafe {
                let cur_owner = GetWindowLongPtrW(ov, GWLP_HWNDPARENT);
                if cur_owner != main as isize {
                    SetWindowLongPtrW(ov, GWLP_HWNDPARENT, main as isize);
                }
            }
        }
    }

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

/// Lazily creates the fullscreen overlay WebView2 window on demand so normal
/// windowed usage does not pay the RAM/GPU cost of a second WebView2 process.
pub fn ensure_overlay_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(existing) = get_overlay_window(app) {
        return Some(existing);
    }

    let builder = tauri::WebviewWindowBuilder::new(
        app,
        OVERLAY_LABEL,
        tauri::WebviewUrl::App("index.html?window=overlay".into()),
    )
    .title("Nosved Floating Island Overlay")
    .inner_size(OVERLAY_LOGICAL_WIDTH, OVERLAY_LOGICAL_HEIGHT)
    .transparent(true)
    .decorations(false)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(false)
    .focusable(false)
    .focused(false)
    .visible(false)
    .accept_first_mouse(true);

    builder.build().ok()
}

pub fn destroy_overlay(app: &AppHandle) {
    if let Some(overlay_win) = get_overlay_window(app) {
        let _ = overlay_win.destroy();
    }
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
        win32::attach_owner(&overlay_win, &main_win);
    }

    Ok(())
}

pub fn set_main_fullscreen_zorder(app: &AppHandle, fullscreen: bool) {
    #[cfg(windows)]
    if let Some(main_win) = app.get_webview_window("main") {
        win32::set_main_fullscreen_zorder(&main_win, fullscreen);
    }
    #[cfg(not(windows))]
    {
        let _ = (app, fullscreen);
    }
}

pub fn show_overlay(app: &AppHandle) -> AppResult<()> {
    if let Some(overlay_win) = ensure_overlay_window(app) {
        sync_overlay_bounds(app)?;
        let _ = overlay_win.set_always_on_top(true);
        let _ = overlay_win.set_ignore_cursor_events(false);

        #[cfg(windows)]
        {
            if let Some(main_win) = app.get_webview_window("main") {
                win32::attach_owner(&overlay_win, &main_win);
            }
            win32::apply_non_activating_style(&overlay_win, false);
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
