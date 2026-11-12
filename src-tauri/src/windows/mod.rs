use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use crate::errors::{AppError, AppResult};
use crate::services::ManagedService;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSurfaceBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
}

impl Default for WindowSurfaceBounds {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            visible: false,
        }
    }
}

impl WindowSurfaceBounds {
    pub fn validate(self) -> AppResult<Self> {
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
    pub title_bar_theme: TitleBarThemeMode,
    pub is_amoled: bool,
    pub overlay_visible: bool,
    pub cursor_tracker_active: bool,
    pub video_bounds: WindowSurfaceBounds,
}

#[derive(Debug)]
struct WindowInnerState {
    is_fullscreen: bool,
    title_bar_theme: TitleBarThemeMode,
    is_amoled: bool,
    overlay_visible: bool,
    cursor_tracker_active: bool,
    video_bounds: WindowSurfaceBounds,
}

impl Default for WindowInnerState {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            title_bar_theme: TitleBarThemeMode::System,
            is_amoled: false,
            overlay_visible: false,
            cursor_tracker_active: false,
            video_bounds: WindowSurfaceBounds::default(),
        }
    }
}

/// Abstracted window, fullscreen, title-bar, and native surface coordinator.
/// Win32 HWND ownership and DWM calls will bind into this service in later phases.
pub struct WindowService {
    active: AtomicBool,
    inner: Mutex<WindowInnerState>,
}

impl WindowService {
    pub fn new() -> Self {
        Self {
            active: AtomicBool::new(false),
            inner: Mutex::new(WindowInnerState::default()),
        }
    }

    pub fn snapshot(&self) -> AppResult<WindowStateSnapshot> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(WindowStateSnapshot {
            is_fullscreen: guard.is_fullscreen,
            title_bar_theme: guard.title_bar_theme,
            is_amoled: guard.is_amoled,
            overlay_visible: guard.overlay_visible,
            cursor_tracker_active: guard.cursor_tracker_active,
            video_bounds: guard.video_bounds,
        })
    }

    pub fn set_fullscreen(&self, fullscreen: bool) -> AppResult<bool> {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.is_fullscreen = fullscreen;
        guard.cursor_tracker_active = fullscreen;
        if !fullscreen {
            guard.overlay_visible = false;
        }
        Ok(guard.is_fullscreen)
    }

    pub fn is_fullscreen(&self) -> AppResult<bool> {
        self.ensure_active()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        Ok(guard.is_fullscreen)
    }

    pub fn set_title_bar_theme(
        &self,
        theme_mode: TitleBarThemeMode,
        is_amoled: bool,
    ) -> AppResult<TitleBarThemeMode> {
        self.ensure_active()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.title_bar_theme = theme_mode;
        guard.is_amoled = is_amoled;
        Ok(guard.title_bar_theme)
    }

    pub fn set_video_bounds(&self, bounds: WindowSurfaceBounds) -> AppResult<WindowSurfaceBounds> {
        self.ensure_active()?;
        let validated = bounds.validate()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("WindowService mutex poisoned".to_string()))?;
        guard.video_bounds = validated;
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
            *guard = WindowInnerState::default();
        }
        Ok(())
    }

    fn shutdown(&self) -> AppResult<()> {
        if self.active.swap(false, Ordering::SeqCst) {
            if let Ok(mut guard) = self.inner.lock() {
                guard.cursor_tracker_active = false;
                guard.overlay_visible = false;
                guard.video_bounds.visible = false;
                guard.is_fullscreen = false;
            }
        }
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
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
        assert_eq!(TitleBarThemeMode::parse("DARK"), Ok(TitleBarThemeMode::Dark));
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
    }
}

