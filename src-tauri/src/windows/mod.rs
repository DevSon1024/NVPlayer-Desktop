use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub mod cursor_tracker;
pub mod dialogs;
pub mod file_association;
pub mod media_keys;
pub mod title_bar;
pub mod video_surface;

use crate::errors::{AppError, AppResult};
use crate::services::ManagedService;
use cursor_tracker::FullscreenCursorTracker;
use video_surface::{NativeSurfaceStatus, NativeVideoSurface};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TitleBarThemeMode {
    Light,
    Dark,
    System,
}

impl TitleBarThemeMode {
    pub fn parse(raw: &str) -> AppResult<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Ok(Self::Light),
            "dark" => Ok(Self::Dark),
            "system" => Ok(Self::System),
            _ => Err(AppError::InvalidInput(
                "themeMode must be \"light\", \"dark\", or \"system\"".to_string(),
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WindowSurfaceBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
}

impl WindowSurfaceBounds {
    pub fn validate(self) -> AppResult<Self> {
        if !(-32768..=32768).contains(&self.x) || !(-32768..=32768).contains(&self.y) {
            return Err(AppError::ValidationFailed(
                "Window surface coordinates exceed supported desktop virtual bounds".to_string(),
            ));
        }
        if self.width > 16384 || self.height > 16384 {
            return Err(AppError::ValidationFailed(
                "Window surface bounds exceed supported display dimensions".to_string(),
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WindowStateSnapshot {
    pub is_fullscreen: bool,
    pub is_maximized: bool,
    pub minimized: bool,
    pub title_bar_theme: TitleBarThemeMode,
    pub is_amoled: bool,
    pub overlay_visible: bool,
    pub cursor_tracker_active: bool,
    pub video_bounds: WindowSurfaceBounds,
    pub video_surface_attached: bool,
}

struct WindowInnerState {
    parent_hwnd: isize,
    is_fullscreen: bool,
    is_maximized: bool,
    title_bar_theme: TitleBarThemeMode,
    is_amoled: bool,
    overlay_visible: bool,
    video_bounds: WindowSurfaceBounds,
    minimized: bool,
    video_surface: NativeVideoSurface,
    cursor_tracker: FullscreenCursorTracker,
}

impl Default for WindowInnerState {
    fn default() -> Self {
        Self {
            parent_hwnd: 0,
            is_fullscreen: false,
            is_maximized: false,
            title_bar_theme: TitleBarThemeMode::System,
            is_amoled: false,
            overlay_visible: false,
            video_bounds: WindowSurfaceBounds::default(),
            minimized: false,
            video_surface: NativeVideoSurface::new(),
            cursor_tracker: FullscreenCursorTracker::new(),
        }
    }
}

pub type UserActiveCallback = Arc<dyn Fn() + Send + Sync + 'static>;

/// Abstracted window, fullscreen, title-bar, and native surface coordinator.
pub struct WindowService {
    active: AtomicBool,
    inner: Mutex<WindowInnerState>,
    active_emitter: Arc<Mutex<Option<UserActiveCallback>>>,
}

impl WindowService {
    pub fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            inner: Mutex::new(WindowInnerState::default()),
            active_emitter: Arc::new(Mutex::new(None)),
        }
    }

    pub fn set_user_active_emitter(&self, emitter: Option<UserActiveCallback>) {
        if let Ok(mut lock) = self.active_emitter.lock() {
            *lock = emitter;
        }
    }

    pub fn set_parent_hwnd(&self, hwnd: isize) -> AppResult<()> {
        self.ensure_active()?;
        let (theme, amoled) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
            guard.parent_hwnd = hwnd;
            (guard.title_bar_theme, guard.is_amoled)
        };

        if hwnd != 0 {
            let _ = title_bar::apply_native_dwm_title_bar(hwnd, theme, amoled);
        }
        Ok(())
    }

    pub fn parent_hwnd(&self) -> isize {
        self.inner
            .lock()
            .map(|guard| guard.parent_hwnd)
            .unwrap_or(0)
    }

    pub fn snapshot(&self) -> AppResult<WindowStateSnapshot> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(WindowStateSnapshot {
            is_fullscreen: guard.is_fullscreen,
            is_maximized: guard.is_maximized,
            minimized: guard.minimized,
            title_bar_theme: guard.title_bar_theme,
            is_amoled: guard.is_amoled,
            overlay_visible: guard.overlay_visible,
            cursor_tracker_active: guard.cursor_tracker.is_running(),
            video_bounds: guard.video_bounds,
            video_surface_attached: guard.video_surface.is_valid(),
        })
    }

    pub fn set_fullscreen(&self, fullscreen: bool) -> AppResult<bool> {
        self.ensure_active()?;
        let (parent_hwnd, emitter_opt) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
            guard.is_fullscreen = fullscreen;
            if !fullscreen {
                guard.overlay_visible = false;
                guard.cursor_tracker.stop();
            }
            (
                guard.parent_hwnd,
                self.active_emitter.lock().ok().and_then(|g| g.clone()),
            )
        };

        if fullscreen {
            if let Some(emitter) = emitter_opt {
                if parent_hwnd != 0 {
                    if let Ok(mut guard) = self.inner.lock() {
                        guard.cursor_tracker.start(parent_hwnd, emitter);
                    }
                }
            }
        }

        Ok(fullscreen)
    }

    pub fn is_fullscreen(&self) -> AppResult<bool> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(guard.is_fullscreen)
    }

    pub fn set_maximized(&self, maximized: bool) -> AppResult<bool> {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.is_maximized = maximized;
        Ok(guard.is_maximized)
    }

    pub fn is_maximized(&self) -> AppResult<bool> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(guard.is_maximized)
    }

    pub fn set_title_bar_theme(
        &self,
        theme_mode: TitleBarThemeMode,
        is_amoled: bool,
    ) -> AppResult<TitleBarThemeMode> {
        self.set_title_bar_theme_with_colors(theme_mode, is_amoled, None, None)
    }

    pub fn set_title_bar_theme_with_colors(
        &self,
        theme_mode: TitleBarThemeMode,
        is_amoled: bool,
        caption_hex: Option<&str>,
        text_hex: Option<&str>,
    ) -> AppResult<TitleBarThemeMode> {
        self.ensure_active()?;
        let parent_hwnd = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
            guard.title_bar_theme = theme_mode;
            guard.is_amoled = is_amoled;
            guard.parent_hwnd
        };

        if parent_hwnd != 0 {
            let _ = title_bar::apply_native_dwm_title_bar_with_colors(
                parent_hwnd,
                theme_mode,
                is_amoled,
                caption_hex,
                text_hex,
            );
        }

        Ok(theme_mode)
    }

    pub fn set_overlay_visible(&self, visible: bool) -> AppResult<bool> {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        let changed = guard.overlay_visible != visible;
        guard.overlay_visible = visible;
        Ok(changed)
    }

    pub fn sync_system_theme(&self) -> AppResult<bool> {
        self.ensure_active()?;
        let (mode, amoled, parent_hwnd) = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
            (guard.title_bar_theme, guard.is_amoled, guard.parent_hwnd)
        };

        if mode == TitleBarThemeMode::System && parent_hwnd != 0 {
            let _ = title_bar::apply_native_dwm_title_bar(parent_hwnd, mode, amoled);
            return Ok(true);
        }
        Ok(false)
    }

    pub fn create_video_surface(&self, parent_hwnd: isize) -> AppResult<isize> {
        self.ensure_active()?;
        let (theme, amoled) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
            guard.parent_hwnd = parent_hwnd;
            (guard.title_bar_theme, guard.is_amoled)
        };

        if parent_hwnd != 0 {
            let _ = title_bar::apply_native_dwm_title_bar(parent_hwnd, theme, amoled);
        }

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.video_surface.create(parent_hwnd)
    }

    pub fn video_hwnd(&self) -> isize {
        self.inner
            .lock()
            .map(|guard| guard.video_surface.hwnd())
            .unwrap_or(0)
    }

    pub fn set_minimized(&self, minimized: bool) -> AppResult<bool> {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.minimized = minimized;
        if guard.video_surface.is_valid() {
            let _ = guard.video_surface.set_visible(!minimized);
        }
        Ok(guard.minimized)
    }

    pub fn is_minimized(&self) -> AppResult<bool> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(guard.minimized)
    }

    pub fn set_video_visible(&self, visible: bool) -> AppResult<bool> {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        if guard.minimized && visible {
            return guard.video_surface.set_visible(false);
        }
        guard.video_surface.set_visible(visible)
    }

    pub fn hide_video_surface(&self) -> AppResult<bool> {
        self.set_video_visible(false)
    }

    pub fn show_video_surface(&self) -> AppResult<bool> {
        self.set_video_visible(true)
    }

    pub fn video_surface_status(&self) -> AppResult<NativeSurfaceStatus> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(guard.video_surface.status())
    }

    pub fn destroy_video_surface(&self) -> bool {
        if let Ok(mut guard) = self.inner.lock() {
            guard.video_surface.destroy()
        } else {
            false
        }
    }

    pub fn set_video_bounds(&self, bounds: WindowSurfaceBounds) -> AppResult<WindowSurfaceBounds> {
        self.ensure_active()?;
        let validated = bounds.validate()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.video_bounds = validated;

        if guard.video_surface.is_valid() {
            let effective = if guard.minimized {
                WindowSurfaceBounds {
                    visible: false,
                    ..validated
                }
            } else {
                validated
            };
            guard.video_surface.apply_bounds(effective)?;
        }

        Ok(guard.video_bounds)
    }

    fn ensure_active(&self) -> AppResult<()> {
        if !self.active.load(Ordering::SeqCst) {
            return Err(AppError::NotInitialized(
                "WindowService is not active".to_string(),
            ));
        }
        Ok(())
    }
}

impl Default for WindowService {
    fn default() -> Self {
        Self::new()
    }
}

impl ManagedService for WindowService {
    fn name(&self) -> &'static str {
        "window"
    }

    fn initialize(&self) -> AppResult<()> {
        if self.active.swap(true, Ordering::SeqCst) {
            return Err(AppError::AlreadyInitialized(
                "WindowService is already initialized".to_string(),
            ));
        }
        if let Ok(mut guard) = self.inner.lock() {
            guard.cursor_tracker.stop();
            *guard = WindowInnerState::default();
        }
        Ok(())
    }

    fn shutdown(&self) -> AppResult<()> {
        let _was_active = self.active.swap(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.inner.lock() {
            guard.cursor_tracker.stop();
            guard.overlay_visible = false;
            guard.video_bounds.visible = false;
            guard.is_fullscreen = false;
            guard.minimized = false;
            guard.is_maximized = false;
            let _ = guard.video_surface.destroy();
        }
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst) || self.video_hwnd() != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_title_bar_theme_mode() {
        assert!(matches!(
            TitleBarThemeMode::parse("sepia"),
            Err(AppError::InvalidInput(_))
        ));
        assert_eq!(
            TitleBarThemeMode::parse("DARK"),
            Ok(TitleBarThemeMode::Dark)
        );
    }

    #[test]
    fn rejects_oversized_bounds_and_uninitialized_access() {
        let svc = WindowService::new();
        assert!(svc.is_fullscreen().is_err());

        svc.initialize().expect("init should succeed");
        let bad = WindowSurfaceBounds {
            x: 0,
            y: 0,
            width: 50000,
            height: 100,
            visible: true,
        };
        assert!(matches!(
            svc.set_video_bounds(bad),
            Err(AppError::ValidationFailed(_))
        ));

        let bad_coord = WindowSurfaceBounds {
            x: 99999,
            y: 0,
            width: 100,
            height: 100,
            visible: true,
        };
        assert!(matches!(
            svc.set_video_bounds(bad_coord),
            Err(AppError::ValidationFailed(_))
        ));
    }

    #[cfg(windows)]
    #[test]
    fn window_service_manages_video_surface_bounds_minimize_and_shutdown() {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
            WS_OVERLAPPEDWINDOW,
        };

        unsafe extern "system" fn svc_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        let parent = unsafe {
            let cls: Vec<u16> = "NosvedSvcTestParent\0".encode_utf16().collect();
            let ttl: Vec<u16> = "NosvedSvcTest\0".encode_utf16().collect();
            let h_inst = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(svc_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: h_inst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls.as_ptr(),
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                0,
                cls.as_ptr(),
                ttl.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                1280,
                720,
                null_mut(),
                null_mut(),
                h_inst,
                null(),
            ) as isize
        };
        assert_ne!(parent, 0);

        let svc = WindowService::new();
        svc.initialize().expect("init succeeds");
        let child = svc
            .create_video_surface(parent)
            .expect("attach surface succeeds");
        assert_eq!(svc.video_hwnd(), child);

        svc.set_video_bounds(WindowSurfaceBounds {
            x: 0,
            y: 40,
            width: 1280,
            height: 600,
            visible: true,
        })
        .expect("set bounds succeeds");
        assert!(svc.video_surface_status().unwrap().visible);

        // Minimizing hides child HWND; restore re-shows it.
        svc.set_minimized(true).expect("minimize succeeds");
        assert!(!svc.video_surface_status().unwrap().visible);
        svc.set_minimized(false).expect("restore succeeds");
        assert!(svc.video_surface_status().unwrap().visible);

        // Fullscreen state toggle + restore preserves valid attached surface.
        assert!(svc.set_fullscreen(true).unwrap());
        svc.set_video_bounds(WindowSurfaceBounds {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            visible: true,
        })
        .unwrap();
        assert!(!svc.set_fullscreen(false).unwrap());

        svc.shutdown().expect("shutdown succeeds");
        assert_eq!(svc.video_hwnd(), 0);
        unsafe {
            DestroyWindow(parent as HWND);
        }
    }
}
