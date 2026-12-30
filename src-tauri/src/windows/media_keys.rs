use std::sync::{Arc, Mutex, OnceLock};

pub type MediaKeyCallback = Arc<dyn Fn(&str) + Send + Sync + 'static>;

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, IsWindow, SetWindowLongPtrW, GWLP_WNDPROC, WM_NCDESTROY,
        WNDPROC,
    };

    const MOD_NOREPEAT: u32 = 0x4000;
    const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
    const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
    const VK_MEDIA_STOP: u32 = 0xB2;
    const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;

    const WM_HOTKEY: u32 = 0x0312;
    const WM_APPCOMMAND: u32 = 0x0319;

    const APPCOMMAND_MEDIA_NEXTTRACK: u16 = 11;
    const APPCOMMAND_MEDIA_PREVIOUSTRACK: u16 = 12;
    const APPCOMMAND_MEDIA_STOP: u16 = 13;
    const APPCOMMAND_MEDIA_PLAY_PAUSE: u16 = 14;
    const APPCOMMAND_MEDIA_PLAY: u16 = 46;
    const APPCOMMAND_MEDIA_PAUSE: u16 = 47;

    const HOTKEY_ID_PLAY_PAUSE: i32 = 0x4E56_0001;
    const HOTKEY_ID_NEXT: i32 = 0x4E56_0002;
    const HOTKEY_ID_PREV: i32 = 0x4E56_0003;
    const HOTKEY_ID_STOP: i32 = 0x4E56_0004;

    #[link(name = "user32")]
    extern "system" {
        fn RegisterHotKey(hwnd: HWND, id: i32, fs_modifiers: u32, vk: u32) -> i32;
        fn UnregisterHotKey(hwnd: HWND, id: i32) -> i32;
    }

    struct HookState {
        hwnd: isize,
        orig_wndproc: isize,
        on_action: MediaKeyCallback,
        hotkeys_registered: bool,
    }

    static HOOK_STATE: OnceLock<Mutex<Option<HookState>>> = OnceLock::new();

    fn state_lock() -> &'static Mutex<Option<HookState>> {
        HOOK_STATE.get_or_init(|| Mutex::new(None))
    }

    fn emit_media_action(action: &str) {
        if let Ok(guard) = state_lock().lock() {
            if let Some(ref st) = *guard {
                (st.on_action)(action);
            }
        }
    }

    fn register_hotkeys_for_hwnd(hwnd: HWND) {
        unsafe {
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_ID_PLAY_PAUSE,
                MOD_NOREPEAT,
                VK_MEDIA_PLAY_PAUSE,
            );
            let _ = RegisterHotKey(hwnd, HOTKEY_ID_NEXT, MOD_NOREPEAT, VK_MEDIA_NEXT_TRACK);
            let _ = RegisterHotKey(hwnd, HOTKEY_ID_PREV, MOD_NOREPEAT, VK_MEDIA_PREV_TRACK);
            let _ = RegisterHotKey(hwnd, HOTKEY_ID_STOP, MOD_NOREPEAT, VK_MEDIA_STOP);
        }
    }

    fn unregister_hotkeys_for_hwnd(hwnd: HWND) {
        unsafe {
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_PLAY_PAUSE);
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_NEXT);
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_PREV);
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID_STOP);
        }
    }

    unsafe extern "system" fn media_key_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_HOTKEY {
            let id = wparam as i32;
            let action = match id {
                HOTKEY_ID_PLAY_PAUSE => Some("play-pause"),
                HOTKEY_ID_NEXT => Some("next"),
                HOTKEY_ID_PREV => Some("previous"),
                HOTKEY_ID_STOP => Some("stop"),
                _ => None,
            };
            if let Some(act) = action {
                emit_media_action(act);
                return 0;
            }
        } else if msg == WM_APPCOMMAND {
            let cmd = ((lparam as usize >> 16) & 0x0FFF) as u16;
            let action = match cmd {
                APPCOMMAND_MEDIA_PLAY_PAUSE => Some("play-pause"),
                APPCOMMAND_MEDIA_PLAY => Some("play"),
                APPCOMMAND_MEDIA_PAUSE => Some("pause"),
                APPCOMMAND_MEDIA_NEXTTRACK => Some("next"),
                APPCOMMAND_MEDIA_PREVIOUSTRACK => Some("previous"),
                APPCOMMAND_MEDIA_STOP => Some("stop"),
                _ => None,
            };
            if let Some(act) = action {
                emit_media_action(act);
                return 1;
            }
        } else if msg == WM_NCDESTROY {
            unregister_hotkeys_for_hwnd(hwnd);
        }

        let orig = state_lock()
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|s| s.orig_wndproc))
            .unwrap_or(0);

        if msg == WM_NCDESTROY {
            if orig != 0 {
                SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig);
            }
            if let Ok(mut guard) = state_lock().lock() {
                *guard = None;
            }
        }

        if orig != 0 {
            let prev_proc: WNDPROC = std::mem::transmute(orig as *const c_void);
            CallWindowProcW(prev_proc, hwnd, msg, wparam, lparam)
        } else {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }

    pub fn install(hwnd: isize, on_action: MediaKeyCallback, initially_focused: bool) {
        if hwnd == 0 {
            return;
        }
        let target = hwnd as HWND;
        unsafe {
            if IsWindow(target) == 0 {
                return;
            }
            let new_proc = media_key_wndproc as *const c_void as isize;
            let orig = SetWindowLongPtrW(target, GWLP_WNDPROC, new_proc);
            if let Ok(mut guard) = state_lock().lock() {
                *guard = Some(HookState {
                    hwnd,
                    orig_wndproc: orig,
                    on_action,
                    hotkeys_registered: initially_focused,
                });
            }
            if initially_focused {
                register_hotkeys_for_hwnd(target);
            }
        }
    }

    pub fn set_foreground_hotkeys(active: bool) {
        if let Ok(mut guard) = state_lock().lock() {
            if let Some(ref mut st) = *guard {
                if st.hotkeys_registered == active {
                    return;
                }
                let target = st.hwnd as HWND;
                unsafe {
                    if IsWindow(target) != 0 {
                        if active {
                            register_hotkeys_for_hwnd(target);
                        } else {
                            unregister_hotkeys_for_hwnd(target);
                        }
                    }
                }
                st.hotkeys_registered = active;
            }
        }
    }

    pub fn uninstall() {
        if let Ok(mut guard) = state_lock().lock() {
            if let Some(st) = guard.take() {
                let target = st.hwnd as HWND;
                unsafe {
                    if IsWindow(target) != 0 {
                        unregister_hotkeys_for_hwnd(target);
                        if st.orig_wndproc != 0 {
                            SetWindowLongPtrW(target, GWLP_WNDPROC, st.orig_wndproc);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
pub fn install(hwnd: isize, on_action: MediaKeyCallback, initially_focused: bool) {
    win32::install(hwnd, on_action, initially_focused);
}

#[cfg(windows)]
pub fn set_foreground_hotkeys(active: bool) {
    win32::set_foreground_hotkeys(active);
}

#[cfg(windows)]
pub fn uninstall() {
    win32::uninstall();
}

#[cfg(not(windows))]
pub fn install(_hwnd: isize, _on_action: MediaKeyCallback, _initially_focused: bool) {}

#[cfg(not(windows))]
pub fn set_foreground_hotkeys(_active: bool) {}

#[cfg(not(windows))]
pub fn uninstall() {}
