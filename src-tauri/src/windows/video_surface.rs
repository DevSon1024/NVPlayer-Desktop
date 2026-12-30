use crate::errors::{AppError, AppResult};
use crate::windows::WindowSurfaceBounds;

/// Normalized geometry snapshot of the native child video surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeSurfaceStatus {
    pub hwnd: isize,
    pub parent_hwnd: isize,
    pub valid: bool,
    pub visible: bool,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ptr::{null, null_mut};
    use windows_sys::core::BOOL;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, EnumChildWindows, GetClassNameW, GetClientRect, GetParent,
        GetWindowLongPtrW, IsWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_STYLE,
        HWND_TOP, SWP_ASYNCWINDOWPOS, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SW_HIDE, SW_SHOWNOACTIVATE, WS_CHILD, WS_CLIPCHILDREN, WS_CLIPSIBLINGS,
        WS_DISABLED, WS_EX_NOACTIVATE,
    };

    const SURFACE_TITLE: &str = "NosvedNativeVideoSurface";

    fn to_wide_null(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn is_valid_hwnd(raw: isize) -> bool {
        if raw == 0 {
            return false;
        }
        // SAFETY: IsWindow safely probes whether an arbitrary HWND handle refers to a live window.
        unsafe { IsWindow(raw as HWND) != 0 }
    }

    pub fn client_rect(raw: isize) -> Option<(i32, i32)> {
        if !is_valid_hwnd(raw) {
            return None;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: rect is stack-allocated and parent HWND validity was verified above.
        let ok = unsafe { GetClientRect(raw as HWND, &mut rect) };
        if ok != 0 {
            Some((
                (rect.right - rect.left).max(0),
                (rect.bottom - rect.top).max(0),
            ))
        } else {
            None
        }
    }

    #[derive(Clone, Copy)]
    struct EnumSiblingsCtx {
        parent: HWND,
        video_hwnd: HWND,
        sibling_count: usize,
        clipped_wry_sibling: bool,
    }

    unsafe extern "system" fn configure_sibling_proc(child: HWND, lparam: LPARAM) -> BOOL {
        if lparam == 0 {
            return 0;
        }
        let ctx = &mut *(lparam as *mut EnumSiblingsCtx);
        // Only inspect direct children of parent (skip nested Chromium/WebView2 grandchildren).
        if GetParent(child) != ctx.parent || child == ctx.video_hwnd {
            return 1;
        }
        ctx.sibling_count += 1;

        let mut class_buf = [0u16; 128];
        let len = GetClassNameW(child, class_buf.as_mut_ptr(), class_buf.len() as i32);
        let class_name = if len > 0 {
            String::from_utf16_lossy(&class_buf[..len as usize])
        } else {
            String::new()
        };

        // Wry hosts WebView2 inside a child HWND ("WRY_WEBVIEW") created without WS_CLIPSIBLINGS.
        // Adding WS_CLIPSIBLINGS lets WebView2 clip around the video rect when placed underneath.
        if class_name == "WRY_WEBVIEW" || class_name.contains("WEBVIEW") {
            let style = GetWindowLongPtrW(child, GWL_STYLE) as u32;
            if (style & WS_CLIPSIBLINGS) == 0 {
                SetWindowLongPtrW(child, GWL_STYLE, (style | WS_CLIPSIBLINGS) as isize);
                SetWindowPos(
                    child,
                    null_mut(),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
            ctx.clipped_wry_sibling = true;
        }
        1
    }

    pub fn ensure_parent_clip_children(parent_hwnd: isize) {
        if !is_valid_hwnd(parent_hwnd) {
            return;
        }
        let parent = parent_hwnd as HWND;
        // SAFETY: parent is a validated live HWND; setting WS_CLIPCHILDREN prevents parent erase over children.
        unsafe {
            let style = GetWindowLongPtrW(parent, GWL_STYLE) as u32;
            if (style & WS_CLIPCHILDREN) == 0 {
                SetWindowLongPtrW(parent, GWL_STYLE, (style | WS_CLIPCHILDREN) as isize);
            }
        }
    }

    pub fn ensure_wry_sibling_clipping(parent_hwnd: isize, video_hwnd: isize) -> (usize, bool) {
        if !is_valid_hwnd(parent_hwnd) || !is_valid_hwnd(video_hwnd) {
            return (0, false);
        }
        let mut ctx = EnumSiblingsCtx {
            parent: parent_hwnd as HWND,
            video_hwnd: video_hwnd as HWND,
            sibling_count: 0,
            clipped_wry_sibling: false,
        };
        let ptr = (&mut ctx as *mut EnumSiblingsCtx) as LPARAM;
        // SAFETY: ctx lives for the synchronous duration of EnumChildWindows.
        unsafe {
            EnumChildWindows(parent_hwnd as HWND, Some(configure_sibling_proc), ptr);
        }
        (ctx.sibling_count, ctx.clipped_wry_sibling)
    }

    pub fn create_child_surface(parent_hwnd: isize) -> AppResult<isize> {
        if !is_valid_hwnd(parent_hwnd) {
            return Err(AppError::ValidationFailed(format!(
                "Cannot create video surface: parent HWND {parent_hwnd} is invalid or destroyed"
            )));
        }

        ensure_parent_clip_children(parent_hwnd);

        let class_name = to_wide_null("STATIC");
        let window_name = to_wide_null(SURFACE_TITLE);

        let ex_style = WS_EX_NOACTIVATE;
        let style = WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | WS_DISABLED;

        // SAFETY: class/title buffers are null-terminated UTF-16; parent_hwnd was verified with IsWindow.
        let child = unsafe {
            let h_instance = GetModuleHandleW(null());
            CreateWindowExW(
                ex_style,
                class_name.as_ptr(),
                window_name.as_ptr(),
                style,
                0,
                0,
                0,
                0,
                parent_hwnd as HWND,
                null_mut(),
                h_instance,
                null(),
            )
        };

        if child.is_null() {
            return Err(AppError::Internal(
                "CreateWindowExW returned null creating native video child HWND".to_string(),
            ));
        }

        let child_raw = child as isize;
        // SAFETY: child was just returned non-null from CreateWindowExW; keep initially hidden until bounds sync.
        unsafe {
            ShowWindow(child, SW_HIDE);
        }
        let _ = ensure_wry_sibling_clipping(parent_hwnd, child_raw);

        Ok(child_raw)
    }

    pub fn apply_bounds(
        parent_hwnd: isize,
        child_hwnd: isize,
        bounds: WindowSurfaceBounds,
    ) -> AppResult<bool> {
        if !is_valid_hwnd(child_hwnd) {
            return Err(AppError::WindowUnavailable(format!(
                "Cannot update video bounds: child HWND {child_hwnd} is invalid"
            )));
        }

        let child = child_hwnd as HWND;

        if !bounds.visible || bounds.width == 0 || bounds.height == 0 {
            // SAFETY: child was verified live with IsWindow.
            unsafe {
                ShowWindow(child, SW_HIDE);
            }
            return Ok(false);
        }

        ensure_parent_clip_children(parent_hwnd);
        let _ = ensure_wry_sibling_clipping(parent_hwnd, child_hwnd);

        // Place video_hwnd at HWND_TOP within the sibling stack so WebView2 (with WS_CLIPSIBLINGS)
        // clips cleanly around the exact video rectangle without covering active React UI around it.
        // SAFETY: child is a validated live HWND; SWP_NOACTIVATE preserves application focus.
        let positioned = unsafe {
            let ok = SetWindowPos(
                child,
                HWND_TOP,
                bounds.x,
                bounds.y,
                bounds.width as i32,
                bounds.height as i32,
                SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
            ShowWindow(child, SW_SHOWNOACTIVATE);
            ok != 0
        };

        if !positioned {
            return Err(AppError::Internal(
                "SetWindowPos failed while updating native video surface bounds".to_string(),
            ));
        }

        Ok(true)
    }

    pub fn set_visible(parent_hwnd: isize, child_hwnd: isize, visible: bool) -> AppResult<bool> {
        if !is_valid_hwnd(child_hwnd) {
            return Ok(false);
        }
        let child = child_hwnd as HWND;
        if visible {
            ensure_parent_clip_children(parent_hwnd);
        let _ = ensure_wry_sibling_clipping(parent_hwnd, child_hwnd);
            // SAFETY: child is a validated live HWND; SWP_NOACTIVATE/SW_SHOWNOACTIVATE avoid stealing focus.
            unsafe {
                SetWindowPos(
                    child,
                    HWND_TOP,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                );
                ShowWindow(child, SW_SHOWNOACTIVATE);
            }
            Ok(true)
        } else {
            // SAFETY: child is a validated live HWND.
            unsafe {
                ShowWindow(child, SW_HIDE);
            }
            Ok(false)
        }
    }

    pub fn destroy_child_surface(child_hwnd: isize) -> bool {
        if !is_valid_hwnd(child_hwnd) {
            return false;
        }
        // SAFETY: child_hwnd was verified live with IsWindow.
        unsafe { DestroyWindow(child_hwnd as HWND) != 0 }
    }
}

#[cfg(not(windows))]
mod win32 {
    use super::*;

    pub fn is_valid_hwnd(_raw: isize) -> bool {
        false
    }

    pub fn client_rect(_raw: isize) -> Option<(i32, i32)> {
        None
    }

    pub fn ensure_wry_sibling_clipping(_parent_hwnd: isize, _video_hwnd: isize) -> (usize, bool) {
        (0, false)
    }

    pub fn create_child_surface(_parent_hwnd: isize) -> AppResult<isize> {
        Err(AppError::WindowUnavailable(
            "Native Win32 video surface is only supported on Windows".to_string(),
        ))
    }

    pub fn apply_bounds(
        _parent_hwnd: isize,
        _child_hwnd: isize,
        _bounds: WindowSurfaceBounds,
    ) -> AppResult<bool> {
        Ok(false)
    }

    pub fn set_visible(_parent_hwnd: isize, _child_hwnd: isize, _visible: bool) -> AppResult<bool> {
        Ok(false)
    }

    pub fn destroy_child_surface(_child_hwnd: isize) -> bool {
        false
    }
}

/// Manages the single native Win32 child HWND attached to the Tauri main window.
#[derive(Debug)]
pub struct NativeVideoSurface {
    parent_hwnd: isize,
    child_hwnd: isize,
    visible: bool,
    visibility_gate: std::sync::atomic::AtomicBool,
    bounds: WindowSurfaceBounds,
}

impl Default for NativeVideoSurface {
    fn default() -> Self {
        Self {
            parent_hwnd: 0,
            child_hwnd: 0,
            visible: false,
            visibility_gate: std::sync::atomic::AtomicBool::new(true),
            bounds: WindowSurfaceBounds::default(),
        }
    }
}

impl NativeVideoSurface {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the child HWND once for a valid parent HWND. Repeated calls with a live handle are idempotent.
    pub fn create(&mut self, parent_hwnd: isize) -> AppResult<isize> {
        if self.child_hwnd != 0 && win32::is_valid_hwnd(self.child_hwnd) {
            return Ok(self.child_hwnd);
        }

        self.child_hwnd = 0;
        self.visible = false;

        let child = win32::create_child_surface(parent_hwnd)?;
        self.parent_hwnd = parent_hwnd;
        self.child_hwnd = child;
        self.bounds = WindowSurfaceBounds::default();
        Ok(child)
    }

    pub fn hwnd(&self) -> isize {
        if self.child_hwnd != 0 && win32::is_valid_hwnd(self.child_hwnd) {
            self.child_hwnd
        } else {
            0
        }
    }

    pub fn parent_hwnd(&self) -> isize {
        self.parent_hwnd
    }

    pub fn is_valid(&self) -> bool {
        self.child_hwnd != 0 && win32::is_valid_hwnd(self.child_hwnd)
    }

    pub fn parent_is_valid(&self) -> bool {
        self.parent_hwnd != 0 && win32::is_valid_hwnd(self.parent_hwnd)
    }

    pub fn parent_client_size(&self) -> Option<(i32, i32)> {
        win32::client_rect(self.parent_hwnd)
    }

    pub fn apply_bounds(&mut self, bounds: WindowSurfaceBounds) -> AppResult<WindowSurfaceBounds> {
        let validated = bounds.validate()?;
        self.bounds = validated;

        if self.child_hwnd == 0 {
            return Ok(validated);
        }

        if !win32::is_valid_hwnd(self.child_hwnd) {
            self.child_hwnd = 0;
            self.visible = false;
            return Err(AppError::WindowUnavailable(
                "Native video child HWND is no longer valid (parent may have been destroyed)"
                    .to_string(),
            ));
        }

        let mut effective = validated;
        if !self
            .visibility_gate
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            effective.visible = false;
        }
        let shown = win32::apply_bounds(self.parent_hwnd, self.child_hwnd, effective)?;
        self.visible = shown;
        Ok(validated)
    }

    pub fn set_visible(&mut self, visible: bool) -> AppResult<bool> {
        self.visibility_gate
            .store(visible, std::sync::atomic::Ordering::SeqCst);
        if self.child_hwnd == 0 || !win32::is_valid_hwnd(self.child_hwnd) {
            self.child_hwnd = 0;
            self.visible = false;
            return Ok(false);
        }

        let effective_visible =
            visible && self.bounds.visible && self.bounds.width > 0 && self.bounds.height > 0;
        let shown = win32::set_visible(self.parent_hwnd, self.child_hwnd, effective_visible)?;
        self.visible = shown;
        Ok(shown)
    }

    pub fn hide_video_surface(&mut self) -> AppResult<bool> {
        self.set_visible(false)
    }

    pub fn show_video_surface(&mut self) -> AppResult<bool> {
        self.set_visible(true)
    }

    pub fn ensure_sibling_clipping(&self) -> (usize, bool) {
        win32::ensure_wry_sibling_clipping(self.parent_hwnd, self.child_hwnd)
    }

    pub fn status(&self) -> NativeSurfaceStatus {
        let valid = self.is_valid();
        NativeSurfaceStatus {
            hwnd: if valid { self.child_hwnd } else { 0 },
            parent_hwnd: self.parent_hwnd,
            valid,
            visible: valid && self.visible,
            x: self.bounds.x,
            y: self.bounds.y,
            width: self.bounds.width,
            height: self.bounds.height,
        }
    }

    pub fn destroy(&mut self) -> bool {
        let destroyed = if self.child_hwnd != 0 {
            win32::destroy_child_surface(self.child_hwnd)
        } else {
            false
        };
        self.child_hwnd = 0;
        self.parent_hwnd = 0;
        self.visible = false;
        self.bounds = WindowSurfaceBounds::default();
        destroyed
    }
}

impl Drop for NativeVideoSurface {
    fn drop(&mut self) {
        let _ = self.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    mod win32_test_host {
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
            WS_OVERLAPPEDWINDOW,
        };

        unsafe extern "system" fn test_wnd_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        pub fn create_test_parent() -> isize {
            let class_name: Vec<u16> = "NosvedTestParentHost\0".encode_utf16().collect();
            let title: Vec<u16> = "NosvedTestParent\0".encode_utf16().collect();
            unsafe {
                let h_instance = GetModuleHandleW(null());
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(test_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: h_instance,
                    hIcon: null_mut(),
                    hCursor: null_mut(),
                    hbrBackground: null_mut(),
                    lpszMenuName: null(),
                    lpszClassName: class_name.as_ptr(),
                };
                let _ = RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    0,
                    class_name.as_ptr(),
                    title.as_ptr(),
                    WS_OVERLAPPEDWINDOW,
                    0,
                    0,
                    1200,
                    800,
                    null_mut(),
                    null_mut(),
                    h_instance,
                    null(),
                );
                assert!(!hwnd.is_null(), "test parent HWND creation must succeed");
                hwnd as isize
            }
        }

        pub fn destroy_test_parent(hwnd: isize) {
            if hwnd != 0 {
                unsafe {
                    DestroyWindow(hwnd as HWND);
                }
            }
        }
    }

    #[test]
    fn rejects_zero_or_invalid_parent_hwnd() {
        let mut surface = NativeVideoSurface::new();
        let err = surface.create(0).expect_err("zero parent HWND must fail");
        assert!(matches!(err, AppError::ValidationFailed(_)));

        let err2 = surface
            .create(0x7FFF_1234)
            .expect_err("bogus parent HWND must fail");
        assert!(matches!(err2, AppError::ValidationFailed(_)));
    }

    #[cfg(windows)]
    #[test]
    fn creates_once_resizes_hides_and_destroys_cleanly() {
        let parent = win32_test_host::create_test_parent();
        let mut surface = NativeVideoSurface::new();

        let hwnd1 = surface
            .create(parent)
            .expect("create child surface succeeds");
        assert_ne!(hwnd1, 0);
        assert!(surface.is_valid());

        // Single-create idempotency: repeated create must return the same child HWND.
        let hwnd2 = surface.create(parent).expect("idempotent create succeeds");
        assert_eq!(hwnd1, hwnd2);

        let bounds = WindowSurfaceBounds {
            x: 16,
            y: 48,
            width: 1168,
            height: 620,
            visible: true,
        };
        surface
            .apply_bounds(bounds)
            .expect("apply_bounds succeeds on live surface");
        let status = surface.status();
        assert!(status.visible);
        assert_eq!(status.width, 1168);
        assert_eq!(status.height, 620);

        // Hide via set_visible and zero-dimension bounds.
        assert!(!surface.set_visible(false).expect("hide succeeds"));
        assert!(!surface.status().visible);

        assert!(surface.set_visible(true).expect("restore visible succeeds"));
        assert!(surface.status().visible);

        surface
            .apply_bounds(WindowSurfaceBounds {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
                visible: true,
            })
            .expect("zero bounds hide succeeds");
        assert!(!surface.status().visible);

        assert!(surface.destroy());
        assert!(!surface.is_valid());
        // Repeated destroy is safe and returns false.
        assert!(!surface.destroy());

        win32_test_host::destroy_test_parent(parent);
    }

    #[cfg(windows)]
    #[test]
    fn detects_parent_destruction_gracefully_without_panicking() {
        let parent = win32_test_host::create_test_parent();
        let mut surface = NativeVideoSurface::new();
        let child = surface.create(parent).expect("child create succeeds");
        assert_ne!(child, 0);

        // Simulate OS destroying top-level parent before surface.destroy().
        win32_test_host::destroy_test_parent(parent);
        assert!(!surface.is_valid());

        let err = surface
            .apply_bounds(WindowSurfaceBounds {
                x: 10,
                y: 10,
                width: 100,
                height: 100,
                visible: true,
            })
            .expect_err("apply_bounds after parent destroy must fail cleanly");
        assert!(matches!(err, AppError::WindowUnavailable(_)));

        // After failed apply_bounds detects stale HWND, destroy returns false safely.
        assert!(!surface.destroy());
    }
}
