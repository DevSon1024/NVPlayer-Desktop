use serde::Serialize;

use crate::errors::{AppError, AppResult};

pub const PROGID: &str = "NosvedPlayer.Video";
pub const APP_NAME: &str = "Nosved Player Desktop";
pub const APP_USER_MODEL_ID: &str = "com.nosved.player";
pub const CAPABILITIES_KEY: &str = "Software\\NosvedPlayer\\Capabilities";

pub const VIDEO_EXTENSIONS: &[&str] = &[
    ".mp4", ".mkv", ".avi", ".mov", ".webm", ".m4v", ".flv", ".wmv", ".ts", ".mpg", ".mpeg",
    ".3gp", ".ogv",
];

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DefaultPlayerStatus {
    pub registered: bool,
    pub is_default: bool,
    pub default_extensions: Vec<String>,
    pub total_extensions: usize,
    pub executable_path: Option<String>,
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, KEY_READ, REG_SZ,
    };

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn set_sz_value(subkey: &str, value_name: Option<&str>, data: &str) -> Result<(), String> {
        let subkey_w = to_wide(subkey);
        let mut hkey: HKEY = null_mut();
        // SAFETY: Opens or creates a per-user HKCU registry key and writes a UTF-16 REG_SZ value.
        let status = unsafe { RegCreateKeyW(HKEY_CURRENT_USER, subkey_w.as_ptr(), &mut hkey) };
        if status != ERROR_SUCCESS {
            return Err(format!("RegCreateKeyW failed for {subkey}: {status}"));
        }

        let name_w = value_name.map(to_wide);
        let name_ptr = name_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
        let data_w = to_wide(data);
        let byte_len = (data_w.len() * std::mem::size_of::<u16>()) as u32;

        // SAFETY: `hkey` is valid; `data_w` is null-terminated UTF-16.
        let set_status = unsafe {
            RegSetValueExW(
                hkey,
                name_ptr,
                0,
                REG_SZ,
                data_w.as_ptr() as *const u8,
                byte_len,
            )
        };
        // SAFETY: `hkey` was opened by RegCreateKeyExW.
        unsafe {
            RegCloseKey(hkey);
        }

        if set_status != ERROR_SUCCESS {
            return Err(format!("RegSetValueExW failed for {subkey}: {set_status}"));
        }
        Ok(())
    }

    fn read_sz_value(subkey: &str, value_name: Option<&str>) -> Option<String> {
        let subkey_w = to_wide(subkey);
        let mut hkey: HKEY = null_mut();
        // SAFETY: Opens an existing HKCU registry key read-only.
        let status =
            unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
        if status != ERROR_SUCCESS {
            return None;
        }

        let name_w = value_name.map(to_wide);
        let name_ptr = name_w.as_ref().map_or(std::ptr::null(), |v| v.as_ptr());
        let mut buf = vec![0u16; 512];
        let mut byte_len = (buf.len() * std::mem::size_of::<u16>()) as u32;
        let mut val_type: u32 = 0;

        // SAFETY: Reads UTF-16 string from valid `hkey` into `buf`.
        let q_status = unsafe {
            RegQueryValueExW(
                hkey,
                name_ptr,
                null_mut(),
                &mut val_type,
                buf.as_mut_ptr() as *mut u8,
                &mut byte_len,
            )
        };
        // SAFETY: `hkey` was opened by RegOpenKeyExW.
        unsafe {
            RegCloseKey(hkey);
        }

        if q_status != ERROR_SUCCESS || val_type != REG_SZ {
            return None;
        }
        let char_len = (byte_len as usize) / std::mem::size_of::<u16>();
        let slice = &buf[..char_len.min(buf.len())];
        let trimmed = slice.split(|&c| c == 0).next().unwrap_or(slice);
        Some(String::from_utf16_lossy(trimmed))
    }

    pub fn notify_shell_assoc_changed() {
        type ShChangeNotifyFn =
            unsafe extern "system" fn(i32, u32, *const std::ffi::c_void, *const std::ffi::c_void);
        const SHCNE_ASSOCCHANGED: i32 = 0x0800_0000;
        const SHCNF_IDLIST: u32 = 0x0000;

        // SAFETY: Calls Shell32 SHChangeNotify so Explorer refreshes file icons and thumbnail badges.
        unsafe {
            if let Ok(shell32) = libloading::Library::new("shell32.dll") {
                if let Ok(sh_notify) = shell32.get::<ShChangeNotifyFn>(b"SHChangeNotify\0") {
                    sh_notify(
                        SHCNE_ASSOCCHANGED,
                        SHCNF_IDLIST,
                        std::ptr::null(),
                        std::ptr::null(),
                    );
                }
            }
        }
    }

    pub fn register_associations(exe_path: &str) -> Result<(), String> {
        let icon_ref = format!("{exe_path},0");
        let open_cmd = format!("\"{exe_path}\" \"%1\"");

        let progid_root = format!("Software\\Classes\\{PROGID}");
        set_sz_value(&progid_root, None, "Nosved Player Video")?;
        set_sz_value(
            &progid_root,
            Some("FriendlyTypeName"),
            "Nosved Player Video",
        )?;
        set_sz_value(&progid_root, Some("AppUserModelID"), APP_USER_MODEL_ID)?;
        set_sz_value(&format!("{progid_root}\\DefaultIcon"), None, &icon_ref)?;
        set_sz_value(
            &format!("{progid_root}\\shell\\open"),
            Some("FriendlyAppName"),
            APP_NAME,
        )?;
        set_sz_value(
            &format!("{progid_root}\\shell\\open\\command"),
            None,
            &open_cmd,
        )?;

        set_sz_value(CAPABILITIES_KEY, Some("ApplicationName"), APP_NAME)?;
        set_sz_value(
            CAPABILITIES_KEY,
            Some("ApplicationDescription"),
            "High-performance native desktop video player powered by libmpv",
        )?;
        set_sz_value(CAPABILITIES_KEY, Some("ApplicationIcon"), &icon_ref)?;

        let assoc_key = format!("{CAPABILITIES_KEY}\\FileAssociations");
        for ext in VIDEO_EXTENSIONS {
            set_sz_value(&assoc_key, Some(ext), PROGID)?;
            let open_with_key = format!("Software\\Classes\\{ext}\\OpenWithProgids");
            set_sz_value(&open_with_key, Some(PROGID), "")?;
        }

        set_sz_value(
            "Software\\RegisteredApplications",
            Some(APP_NAME),
            CAPABILITIES_KEY,
        )?;

        notify_shell_assoc_changed();
        Ok(())
    }

    pub fn query_status(exe_path: Option<String>) -> DefaultPlayerStatus {
        let registered = read_sz_value("Software\\RegisteredApplications", Some(APP_NAME))
            .map(|v| v.eq_ignore_ascii_case(CAPABILITIES_KEY))
            .unwrap_or(false);

        let mut default_extensions = Vec::new();
        for ext in VIDEO_EXTENSIONS {
            let user_choice_key = format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\{ext}\\UserChoice"
            );
            let prog_id = read_sz_value(&user_choice_key, Some("ProgId"))
                .or_else(|| read_sz_value(&format!("Software\\Classes\\{ext}"), None));
            if prog_id.as_deref() == Some(PROGID) {
                default_extensions.push((*ext).to_string());
            }
        }

        DefaultPlayerStatus {
            registered,
            is_default: !default_extensions.is_empty(),
            default_extensions,
            total_extensions: VIDEO_EXTENSIONS.len(),
            executable_path: exe_path,
        }
    }

    pub fn open_default_apps_ui() -> Result<(), String> {
        type ShellExecuteWFn = unsafe extern "system" fn(
            *mut std::ffi::c_void,
            *const u16,
            *const u16,
            *const u16,
            *const u16,
            i32,
        ) -> isize;

        let verb = to_wide("open");
        let target = to_wide("ms-settings:defaultapps");

        // SAFETY: Invokes ShellExecuteW on ms-settings:defaultapps to open Windows Default Apps settings.
        unsafe {
            let shell32 = libloading::Library::new("shell32.dll")
                .map_err(|e| format!("Failed to load shell32.dll: {e}"))?;
            let shell_exec = shell32
                .get::<ShellExecuteWFn>(b"ShellExecuteW\0")
                .map_err(|e| format!("Failed to resolve ShellExecuteW: {e}"))?;
            let res = shell_exec(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1, // SW_SHOWNORMAL
            );
            if res <= 32 {
                return Err(format!("ShellExecuteW returned error code {res}"));
            }
        }
        Ok(())
    }
}

pub fn get_default_player_status() -> DefaultPlayerStatus {
    let exe_path = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().into_owned());

    #[cfg(windows)]
    {
        win32::query_status(exe_path)
    }
    #[cfg(not(windows))]
    {
        DefaultPlayerStatus {
            registered: false,
            is_default: false,
            default_extensions: Vec::new(),
            total_extensions: VIDEO_EXTENSIONS.len(),
            executable_path: exe_path,
        }
    }
}

pub fn register_default_player() -> AppResult<DefaultPlayerStatus> {
    let exe_path = std::env::current_exe()
        .map_err(|e| AppError::Internal(format!("Failed to resolve current executable: {e}")))?;
    let exe_str = exe_path.to_string_lossy().into_owned();

    #[cfg(windows)]
    {
        win32::register_associations(&exe_str).map_err(AppError::Internal)?;
        Ok(win32::query_status(Some(exe_str)))
    }
    #[cfg(not(windows))]
    {
        Err(AppError::Unsupported(
            "Default video player registration is only supported on Windows".to_string(),
        ))
    }
}

pub fn open_windows_default_apps_settings() -> AppResult<DefaultPlayerStatus> {
    let status = register_default_player()?;

    #[cfg(windows)]
    {
        win32::open_default_apps_ui().map_err(AppError::Internal)?;
    }
    Ok(status)
}
