use crate::errors::{AppError, AppResult};
use crate::windows::TitleBarThemeMode;

pub const DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1: u32 = 19;
pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
pub const DWMWA_CAPTION_COLOR: u32 = 35;
pub const DWMWA_TEXT_COLOR: u32 = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleBarPalette {
    pub bg_hex: &'static str,
    pub text_hex: &'static str,
}

pub const TITLE_BAR_DARK: TitleBarPalette = TitleBarPalette {
    bg_hex: "#12141a",
    text_hex: "#e2e2e9",
};

pub const TITLE_BAR_AMOLED: TitleBarPalette = TitleBarPalette {
    bg_hex: "#000000",
    text_hex: "#ffffff",
};

pub const TITLE_BAR_LIGHT: TitleBarPalette = TitleBarPalette {
    bg_hex: "#f8fafc",
    text_hex: "#0f172a",
};

/// Converts a hex string (#RRGGBB or #RGB) into a Win32 COLORREF (0x00BBGGRR).
pub fn hex_to_color_ref(hex: &str) -> u32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 3 {
        let chars: Vec<char> = clean.chars().collect();
        let r_str = format!("{}{}", chars[0], chars[0]);
        let g_str = format!("{}{}", chars[1], chars[1]);
        let b_str = format!("{}{}", chars[2], chars[2]);
        let r = u32::from_str_radix(&r_str, 16).unwrap_or(0);
        let g = u32::from_str_radix(&g_str, 16).unwrap_or(0);
        let b = u32::from_str_radix(&b_str, 16).unwrap_or(0);
        return (b << 16) | (g << 8) | r;
    }
    if clean.len() >= 6 {
        let r = u32::from_str_radix(&clean[0..2], 16).unwrap_or(0);
        let g = u32::from_str_radix(&clean[2..4], 16).unwrap_or(0);
        let b = u32::from_str_radix(&clean[4..6], 16).unwrap_or(0);
        return (b << 16) | (g << 8) | r;
    }
    0
}

/// Detects whether Windows OS is currently using Dark Mode for apps.
#[cfg(windows)]
pub fn query_system_is_dark_mode() -> bool {
    use std::ptr::null_mut;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };

    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "AppsUseLightTheme\0".encode_utf16().collect();

    unsafe {
        let mut hkey: HKEY = null_mut();
        let status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey);
        if status != 0 {
            // Default to dark mode on failure or older systems
            return true;
        }

        let mut data_type: u32 = 0;
        let mut data: u32 = 0;
        let mut data_size: u32 = std::mem::size_of::<u32>() as u32;

        let query_res = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            &mut data_type,
            &mut data as *mut u32 as *mut u8,
            &mut data_size,
        );
        RegCloseKey(hkey);

        if query_res == 0 && data_type == REG_DWORD {
            data == 0
        } else {
            true
        }
    }
}

#[cfg(not(windows))]
pub fn query_system_is_dark_mode() -> bool {
    true
}

/// Applies DWM window attributes directly to the native HWND on Windows.
#[cfg(windows)]
pub fn apply_native_dwm_title_bar(
    hwnd: isize,
    mode: TitleBarThemeMode,
    is_amoled: bool,
) -> AppResult<bool> {
    apply_native_dwm_title_bar_with_colors(hwnd, mode, is_amoled, None, None)
}

/// Applies DWM window attributes with optional explicit hex caption/text colors.
#[cfg(windows)]
pub fn apply_native_dwm_title_bar_with_colors(
    hwnd: isize,
    mode: TitleBarThemeMode,
    is_amoled: bool,
    caption_hex: Option<&str>,
    text_hex: Option<&str>,
) -> AppResult<bool> {
    if hwnd == 0 {
        return Err(AppError::WindowUnavailable(
            "Cannot apply title bar theme to null HWND".to_string(),
        ));
    }

    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    type DwmSetWindowAttributeFn = unsafe extern "system" fn(
        hwnd: HWND,
        dw_attribute: u32,
        pv_attribute: *const c_void,
        cb_attribute: u32,
    ) -> i32;

    let is_effective_dark = match mode {
        TitleBarThemeMode::Dark => true,
        TitleBarThemeMode::Light => false,
        TitleBarThemeMode::System => query_system_is_dark_mode(),
    };

    let palette = if is_effective_dark {
        if is_amoled {
            &TITLE_BAR_AMOLED
        } else {
            &TITLE_BAR_DARK
        }
    } else {
        &TITLE_BAR_LIGHT
    };

    let resolved_bg_hex = caption_hex
        .map(str::trim)
        .filter(|s| s.starts_with('#') && (s.len() == 4 || s.len() >= 7))
        .unwrap_or(palette.bg_hex);
    let resolved_text_hex = text_hex
        .map(str::trim)
        .filter(|s| s.starts_with('#') && (s.len() == 4 || s.len() >= 7))
        .unwrap_or(palette.text_hex);

    let dll_name: Vec<u16> = "dwmapi.dll\0".encode_utf16().collect();
    let proc_name = b"DwmSetWindowAttribute\0";

    unsafe {
        let h_module = LoadLibraryW(dll_name.as_ptr());
        if h_module.is_null() {
            return Ok(false);
        }

        let proc_addr = GetProcAddress(h_module, proc_name.as_ptr());
        if proc_addr.is_none() {
            return Ok(false);
        }

        let dwm_set_attr: DwmSetWindowAttributeFn = std::mem::transmute(proc_addr.unwrap());
        let target_hwnd = hwnd as HWND;

        // 1. Immersive dark mode (attribute 20 for 20H1+, fallback to 19 for 1809-1909)
        let dark_val: i32 = if is_effective_dark { 1 } else { 0 };
        let res20 = dwm_set_attr(
            target_hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const i32 as *const c_void,
            std::mem::size_of::<i32>() as u32,
        );
        if res20 != 0 {
            let _ = dwm_set_attr(
                target_hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1,
                &dark_val as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            );
        }

        // 2. Caption color (Windows 11 Build 22000+)
        let caption_color = hex_to_color_ref(resolved_bg_hex);
        let _ = dwm_set_attr(
            target_hwnd,
            DWMWA_CAPTION_COLOR,
            &caption_color as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );

        // 3. Text color (Windows 11 Build 22000+)
        let text_color = hex_to_color_ref(resolved_text_hex);
        let _ = dwm_set_attr(
            target_hwnd,
            DWMWA_TEXT_COLOR,
            &text_color as *const u32 as *const c_void,
            std::mem::size_of::<u32>() as u32,
        );
    }

    Ok(true)
}

#[cfg(not(windows))]
pub fn apply_native_dwm_title_bar(
    _hwnd: isize,
    _mode: TitleBarThemeMode,
    _is_amoled: bool,
) -> AppResult<bool> {
    Ok(true)
}

#[cfg(not(windows))]
pub fn apply_native_dwm_title_bar_with_colors(
    _hwnd: isize,
    _mode: TitleBarThemeMode,
    _is_amoled: bool,
    _caption_hex: Option<&str>,
    _text_hex: Option<&str>,
) -> AppResult<bool> {
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hex_to_color_ref() {
        assert_eq!(
            hex_to_color_ref("#12141a"),
            (0x1a << 16) | (0x14 << 8) | 0x12
        );
        assert_eq!(hex_to_color_ref("#000000"), 0);
        assert_eq!(hex_to_color_ref("#ffffff"), 0x00ffffff);
        assert_eq!(
            hex_to_color_ref("#f8fafc"),
            (0xfc << 16) | (0xfa << 8) | 0xf8
        );
        assert_eq!(hex_to_color_ref("#fff"), 0x00ffffff);
        assert_eq!(hex_to_color_ref("#000"), 0);
    }

    #[test]
    fn test_palettes_defined_correctly() {
        assert_eq!(TITLE_BAR_DARK.bg_hex, "#12141a");
        assert_eq!(TITLE_BAR_DARK.text_hex, "#e2e2e9");
        assert_eq!(TITLE_BAR_AMOLED.bg_hex, "#000000");
        assert_eq!(TITLE_BAR_AMOLED.text_hex, "#ffffff");
        assert_eq!(TITLE_BAR_LIGHT.bg_hex, "#f8fafc");
        assert_eq!(TITLE_BAR_LIGHT.text_hex, "#0f172a");
    }

    #[test]
    fn test_system_theme_query_does_not_panic() {
        let is_dark = query_system_is_dark_mode();
        let _ = is_dark;
    }
}
