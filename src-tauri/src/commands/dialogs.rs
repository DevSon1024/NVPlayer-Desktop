#![allow(clippy::manual_c_str_literals)]

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDialogSelection {
    pub canceled: boolean_status::CanceledStatus,
    pub file_paths: Vec<String>,
}

mod boolean_status {
    pub type CanceledStatus = bool;
}

#[cfg(windows)]
#[repr(C)]
#[allow(non_snake_case, clippy::upper_case_acronyms)]
struct OPENFILENAMEW {
    lStructSize: u32,
    hwndOwner: isize,
    hInstance: isize,
    lpstrFilter: *const u16,
    lpstrCustomFilter: *mut u16,
    nMaxCustFilter: u32,
    nFilterIndex: u32,
    lpstrFile: *mut u16,
    nMaxFile: u32,
    lpstrFileTitle: *mut u16,
    nMaxFileTitle: u32,
    lpstrInitialDir: *const u16,
    lpstrTitle: *const u16,
    Flags: u32,
    nFileOffset: u16,
    nFileExtension: u16,
    lpstrDefExt: *const u16,
    lCustData: isize,
    lpfnHook: *const std::ffi::c_void,
    lpTemplateName: *const u16,
    pvReserved: *mut std::ffi::c_void,
    dwReserved: u32,
    FlagsEx: u32,
}

#[cfg(windows)]
type DialogFn = unsafe extern "system" fn(lpofn: *mut OPENFILENAMEW) -> i32;

#[cfg(windows)]
fn build_filter_buffer(name: &str, exts: &[String]) -> Vec<u16> {
    let patterns = if exts.is_empty() {
        "*.*".to_string()
    } else {
        exts.iter()
            .map(|ext| {
                let clean = ext.trim_start_matches('.');
                format!("*.{clean}")
            })
            .collect::<Vec<_>>()
            .join(";")
    };

    let filter_str = format!("{name}\0{patterns}\0All Files (*.*)\0*.*\0\0");
    filter_str.encode_utf16().collect()
}

#[tauri::command]
pub fn dialog_pick_files(
    app: AppHandle,
    title: Option<String>,
    filter_name: Option<String>,
    extensions: Option<Vec<String>>,
    allow_multiple: Option<bool>,
) -> AppResult<Vec<String>> {
    let hwnd_owner = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    pick_files_with_hwnd(hwnd_owner, title, filter_name, extensions, allow_multiple)
}

pub fn pick_files_with_hwnd(
    hwnd_owner: isize,
    title: Option<String>,
    filter_name: Option<String>,
    extensions: Option<Vec<String>>,
    allow_multiple: Option<bool>,
) -> AppResult<Vec<String>> {
    #[cfg(windows)]
    {
        use std::path::PathBuf;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        let filter_label = filter_name.unwrap_or_else(|| "Media Files".to_string());
        let exts = extensions.unwrap_or_default();
        let filter_u16 = build_filter_buffer(&filter_label, &exts);

        let title_str = title.unwrap_or_else(|| "Select Files".to_string());
        let title_u16: Vec<u16> = format!("{title_str}\0").encode_utf16().collect();

        let multi = allow_multiple.unwrap_or(false);
        let buffer_size = if multi { 65536 } else { 4096 };
        let mut file_buf = vec![0u16; buffer_size];

        let mut flags = 0x00080000 | 0x00001000 | 0x00000800 | 0x00000008;
        if multi {
            flags |= 0x00000200;
        }

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd_owner,
            hInstance: 0,
            lpstrFilter: filter_u16.as_ptr(),
            lpstrCustomFilter: std::ptr::null_mut(),
            nMaxCustFilter: 0,
            nFilterIndex: 1,
            lpstrFile: file_buf.as_mut_ptr(),
            nMaxFile: file_buf.len() as u32,
            lpstrFileTitle: std::ptr::null_mut(),
            nMaxFileTitle: 0,
            lpstrInitialDir: std::ptr::null(),
            lpstrTitle: title_u16.as_ptr(),
            Flags: flags,
            nFileOffset: 0,
            nFileExtension: 0,
            lpstrDefExt: std::ptr::null(),
            lCustData: 0,
            lpfnHook: std::ptr::null(),
            lpTemplateName: std::ptr::null(),
            pvReserved: std::ptr::null_mut(),
            dwReserved: 0,
            FlagsEx: 0,
        };

        let dll_name: Vec<u16> = "comdlg32.dll\0".encode_utf16().collect();
        let success = unsafe {
            let h_module = LoadLibraryW(dll_name.as_ptr());
            if h_module.is_null() {
                return Ok(Vec::new());
            }
            let proc_addr = GetProcAddress(h_module, b"GetOpenFileNameW\0".as_ptr());
            if proc_addr.is_none() {
                return Ok(Vec::new());
            }
            let get_open_file_name: DialogFn = std::mem::transmute(proc_addr.unwrap());
            get_open_file_name(&mut ofn) != 0
        };

        if !success {
            return Ok(Vec::new());
        }

        // Parse null-separated string tokens from buffer
        let mut tokens: Vec<String> = Vec::new();
        let mut start = 0;
        for i in 0..file_buf.len() {
            if file_buf[i] == 0 {
                if i > start {
                    let slice = &file_buf[start..i];
                    tokens.push(String::from_utf16_lossy(slice));
                }
                start = i + 1;
                if i + 1 < file_buf.len() && file_buf[i + 1] == 0 {
                    break;
                }
            }
        }

        if tokens.is_empty() {
            return Ok(Vec::new());
        }

        if tokens.len() == 1 {
            return Ok(tokens);
        }

        let dir = PathBuf::from(&tokens[0]);
        let results: Vec<String> = tokens[1..]
            .iter()
            .map(|fname| dir.join(fname).to_string_lossy().into_owned())
            .collect();
        Ok(results)
    }

    #[cfg(not(windows))]
    {
        let _ = (app, title, filter_name, extensions, allow_multiple);
        Ok(Vec::new())
    }
}

#[tauri::command]
pub fn dialog_save_file(
    app: AppHandle,
    title: Option<String>,
    default_name: Option<String>,
    filter_name: Option<String>,
    extension: Option<String>,
) -> AppResult<Option<String>> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        let hwnd_owner = app
            .get_webview_window("main")
            .and_then(|w| w.hwnd().ok())
            .map(|h| h.0 as isize)
            .unwrap_or(0);

        let filter_label = filter_name.unwrap_or_else(|| "File".to_string());
        let exts = extension.into_iter().collect::<Vec<_>>();
        let filter_u16 = build_filter_buffer(&filter_label, &exts);

        let title_str = title.unwrap_or_else(|| "Save File".to_string());
        let title_u16: Vec<u16> = format!("{title_str}\0").encode_utf16().collect();

        let mut file_buf = vec![0u16; 4096];
        if let Some(def) = default_name {
            let def_u16: Vec<u16> = def.encode_utf16().collect();
            let copy_len = def_u16.len().min(file_buf.len() - 1);
            file_buf[..copy_len].copy_from_slice(&def_u16[..copy_len]);
        }

        let flags = 0x00080000 | 0x00000800 | 0x00000002 | 0x00000008;

        let mut ofn = OPENFILENAMEW {
            lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
            hwndOwner: hwnd_owner,
            hInstance: 0,
            lpstrFilter: filter_u16.as_ptr(),
            lpstrCustomFilter: std::ptr::null_mut(),
            nMaxCustFilter: 0,
            nFilterIndex: 1,
            lpstrFile: file_buf.as_mut_ptr(),
            nMaxFile: file_buf.len() as u32,
            lpstrFileTitle: std::ptr::null_mut(),
            nMaxFileTitle: 0,
            lpstrInitialDir: std::ptr::null(),
            lpstrTitle: title_u16.as_ptr(),
            Flags: flags,
            nFileOffset: 0,
            nFileExtension: 0,
            lpstrDefExt: std::ptr::null(),
            lCustData: 0,
            lpfnHook: std::ptr::null(),
            lpTemplateName: std::ptr::null(),
            pvReserved: std::ptr::null_mut(),
            dwReserved: 0,
            FlagsEx: 0,
        };

        let dll_name: Vec<u16> = "comdlg32.dll\0".encode_utf16().collect();
        let success = unsafe {
            let h_module = LoadLibraryW(dll_name.as_ptr());
            if h_module.is_null() {
                return Ok(None);
            }
            let proc_addr = GetProcAddress(h_module, b"GetSaveFileNameW\0".as_ptr());
            if proc_addr.is_none() {
                return Ok(None);
            }
            let get_save_file_name: DialogFn = std::mem::transmute(proc_addr.unwrap());
            get_save_file_name(&mut ofn) != 0
        };

        if !success {
            return Ok(None);
        }

        let null_pos = file_buf
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(file_buf.len());
        let res = String::from_utf16_lossy(&file_buf[..null_pos]);
        if res.trim().is_empty() {
            Ok(None)
        } else {
            Ok(Some(res))
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (app, title, default_name, filter_name, extension);
        Ok(None)
    }
}

#[tauri::command]
pub fn shell_show_item_in_folder(file_path: String) -> AppResult<bool> {
    let path = std::path::Path::new(&file_path);
    if !path.exists() {
        return Err(AppError::InvalidInput(format!(
            "Target file does not exist: {file_path}"
        )));
    }

    #[cfg(windows)]
    {
        let arg = format!("/select,\"{}\"", path.display());
        std::process::Command::new("explorer.exe")
            .arg(arg)
            .spawn()
            .map_err(|err| AppError::Internal(format!("Failed to open folder: {err}")))?;
    }

    Ok(true)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsFileResult {
    pub canceled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[tauri::command]
pub fn dialog_export_settings_file(
    app: AppHandle,
    settings_json: String,
) -> AppResult<SettingsFileResult> {
    let now_str = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let default_name = format!("nosved_settings_{now_str}.json");
    let chosen = dialog_save_file(
        app,
        Some("Export Nosved Player Settings".to_string()),
        Some(default_name),
        Some("JSON Settings File".to_string()),
        Some("json".to_string()),
    )?;
    let path = match chosen {
        Some(p) => p,
        None => {
            return Ok(SettingsFileResult {
                canceled: true,
                file_path: None,
                data: None,
                error: None,
            })
        }
    };

    match std::fs::write(&path, settings_json) {
        Ok(_) => Ok(SettingsFileResult {
            canceled: false,
            file_path: Some(path),
            data: None,
            error: None,
        }),
        Err(err) => Ok(SettingsFileResult {
            canceled: false,
            file_path: None,
            data: None,
            error: Some(format!("Failed to write file: {err}")),
        }),
    }
}

#[tauri::command]
pub fn dialog_import_settings_file(app: AppHandle) -> AppResult<SettingsFileResult> {
    let chosen = dialog_pick_files(
        app,
        Some("Import Nosved Player Settings".to_string()),
        Some("JSON Settings File".to_string()),
        Some(vec!["json".to_string()]),
        Some(false),
    )?;

    if chosen.is_empty() {
        return Ok(SettingsFileResult {
            canceled: true,
            file_path: None,
            data: None,
            error: None,
        });
    }

    let path = &chosen[0];
    match std::fs::read_to_string(path) {
        Ok(content) => {
            if serde_json::from_str::<serde_json::Value>(&content).is_err() {
                return Ok(SettingsFileResult {
                    canceled: false,
                    file_path: Some(path.clone()),
                    data: None,
                    error: Some("Invalid JSON file".to_string()),
                });
            }
            Ok(SettingsFileResult {
                canceled: false,
                file_path: Some(path.clone()),
                data: Some(content),
                error: None,
            })
        }
        Err(err) => Ok(SettingsFileResult {
            canceled: false,
            file_path: Some(path.clone()),
            data: None,
            error: Some(format!("Failed to read file: {err}")),
        }),
    }
}

#[tauri::command]
pub fn dialog_pick_folder(app: AppHandle, title: Option<String>) -> AppResult<Option<String>> {
    let hwnd_owner = app
        .get_webview_window("main")
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as isize)
        .unwrap_or(0);
    pick_folder_with_hwnd(hwnd_owner, title)
}

pub fn pick_folder_with_hwnd(hwnd_owner: isize, title: Option<String>) -> AppResult<Option<String>> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

        #[repr(C)]
        struct Guid {
            data1: u32,
            data2: u16,
            data3: u16,
            data4: [u8; 8],
        }

        const CLSID_FILE_OPEN_DIALOG: Guid = Guid {
            data1: 0xDC1C5A9C,
            data2: 0xE88A,
            data3: 0x4DDE,
            data4: [0xA5, 0xA1, 0x60, 0xF8, 0x2A, 0x20, 0xAE, 0xF7],
        };
        const IID_IFILE_OPEN_DIALOG: Guid = Guid {
            data1: 0xD57C7288,
            data2: 0xD4AD,
            data3: 0x4768,
            data4: [0xBE, 0x02, 0x9D, 0x96, 0x95, 0x32, 0xD9, 0x60],
        };

        const CLSCTX_INPROC_SERVER: u32 = 0x1;
        const COINIT_APARTMENTTHREADED: u32 = 0x2;
        const FOS_PICKFOLDERS: u32 = 0x0000_0020;
        const FOS_FORCEFILESYSTEM: u32 = 0x0000_0040;
        const FOS_PATHMUSTEXIST: u32 = 0x0000_0800;
        const SIGDN_FILESYSPATH: u32 = 0x8005_8000;

        type CoInitExFn = unsafe extern "system" fn(*mut c_void, u32) -> i32;
        type CoUninitFn = unsafe extern "system" fn();
        type CoCreateInstFn =
            unsafe extern "system" fn(*const Guid, *mut c_void, u32, *const Guid, *mut *mut c_void) -> i32;
        type CoTaskMemFreeFn = unsafe extern "system" fn(*mut c_void);

        let ole32_name: Vec<u16> = "ole32.dll\0".encode_utf16().collect();
        unsafe {
            let h_ole32 = LoadLibraryW(ole32_name.as_ptr());
            if h_ole32.is_null() {
                return Ok(None);
            }
            let co_init: CoInitExFn = match GetProcAddress(h_ole32, b"CoInitializeEx\0".as_ptr()) {
                Some(p) => std::mem::transmute(p),
                None => return Ok(None),
            };
            let co_uninit: CoUninitFn = match GetProcAddress(h_ole32, b"CoUninitialize\0".as_ptr()) {
                Some(p) => std::mem::transmute(p),
                None => return Ok(None),
            };
            let co_create: CoCreateInstFn =
                match GetProcAddress(h_ole32, b"CoCreateInstance\0".as_ptr()) {
                    Some(p) => std::mem::transmute(p),
                    None => return Ok(None),
                };
            let co_free: CoTaskMemFreeFn =
                match GetProcAddress(h_ole32, b"CoTaskMemFree\0".as_ptr()) {
                    Some(p) => std::mem::transmute(p),
                    None => return Ok(None),
                };

            let hr_init = co_init(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
            let should_uninit = hr_init >= 0;

            let mut dialog: *mut c_void = std::ptr::null_mut();
            let hr = co_create(
                &CLSID_FILE_OPEN_DIALOG,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IFILE_OPEN_DIALOG,
                &mut dialog,
            );

            if hr < 0 || dialog.is_null() {
                if should_uninit {
                    co_uninit();
                }
                return Ok(None);
            }

            // COM vtable helpers: IUnknown::Release is index 2;
            // IModalWindow::Show is 3; IFileDialog::SetOptions is 9, GetOptions is 10, SetTitle is 17, GetResult is 20
            let vtbl = *(dialog as *const *const *const c_void);

            let get_options: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
                std::mem::transmute(*vtbl.add(10));
            let set_options: unsafe extern "system" fn(*mut c_void, u32) -> i32 =
                std::mem::transmute(*vtbl.add(9));
            let set_title: unsafe extern "system" fn(*mut c_void, *const u16) -> i32 =
                std::mem::transmute(*vtbl.add(17));
            let show: unsafe extern "system" fn(*mut c_void, isize) -> i32 =
                std::mem::transmute(*vtbl.add(3));
            let get_result: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                std::mem::transmute(*vtbl.add(20));
            let release: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(*vtbl.add(2));

            let mut opts: u32 = 0;
            if get_options(dialog, &mut opts) >= 0 {
                let _ = set_options(dialog, opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST);
            }

            if let Some(ref t) = title {
                let title_w: Vec<u16> = format!("{t}\0").encode_utf16().collect();
                let _ = set_title(dialog, title_w.as_ptr());
            }

            let mut selected_path: Option<String> = None;
            if show(dialog, hwnd_owner) >= 0 {
                let mut item: *mut c_void = std::ptr::null_mut();
                if get_result(dialog, &mut item) >= 0 && !item.is_null() {
                    let item_vtbl = *(item as *const *const *const c_void);
                    // IShellItem::GetDisplayName is index 5, IUnknown::Release is 2
                    let get_display_name: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u16) -> i32 =
                        std::mem::transmute(*item_vtbl.add(5));
                    let item_release: unsafe extern "system" fn(*mut c_void) -> u32 =
                        std::mem::transmute(*item_vtbl.add(2));

                    let mut psz_path: *mut u16 = std::ptr::null_mut();
                    if get_display_name(item, SIGDN_FILESYSPATH, &mut psz_path) >= 0 && !psz_path.is_null() {
                        let mut len = 0usize;
                        while *psz_path.add(len) != 0 {
                            len += 1;
                        }
                        let s = String::from_utf16_lossy(std::slice::from_raw_parts(psz_path, len));
                        if !s.trim().is_empty() {
                            selected_path = Some(s);
                        }
                        co_free(psz_path as *mut c_void);
                    }
                    item_release(item);
                }
            }

            release(dialog);
            if should_uninit {
                co_uninit();
            }
            Ok(selected_path)
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (app, title);
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filter_buffer_builds_correct_double_null_terminated_utf16() {
        let exts = vec!["mp4".to_string(), "mkv".to_string()];
        let buf = build_filter_buffer("Video Files", &exts);
        let s = String::from_utf16_lossy(&buf);
        assert!(s.contains("Video Files"));
        assert!(s.contains("*.mp4;*.mkv"));
        assert!(s.ends_with("\0\0"));
    }
}
