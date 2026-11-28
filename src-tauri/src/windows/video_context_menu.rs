use serde::Deserialize;
use tauri::AppHandle;

use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeMenuItem {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub separator: bool,
    #[serde(default)]
    pub disabled: bool,
    #[serde(default)]
    pub checked: bool,
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use std::ptr::null_mut;
    use tauri::Manager;
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow,
        TrackPopupMenuEx, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING, TPM_NONOTIFY,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_NULL,
    };

    fn to_wide_null(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn show_popup_menu_on_hwnd(hwnd: isize, items: &[NativeMenuItem]) -> Option<String> {
        if hwnd == 0 || items.is_empty() {
            return None;
        }
        let target = hwnd as HWND;
        // SAFETY: Win32 popup menu is created, shown modally on the owning UI thread, and destroyed before returning.
        unsafe {
            let hmenu = CreatePopupMenu();
            if hmenu.is_null() {
                return None;
            }

            let mut id_map: Vec<(usize, String)> = Vec::new();
            for (idx, item) in items.iter().enumerate() {
                if item.separator {
                    let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, null_mut());
                    continue;
                }
                let cmd_id = idx + 1;
                let mut flags = MF_STRING;
                if item.disabled {
                    flags |= MF_GRAYED;
                }
                if item.checked {
                    flags |= MF_CHECKED;
                }
                let wide_label = to_wide_null(&item.label);
                let _ = AppendMenuW(hmenu, flags, cmd_id, wide_label.as_ptr());
                id_map.push((cmd_id, item.id.clone()));
            }

            let mut pt = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(target);

            let selected = TrackPopupMenuEx(
                hmenu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                pt.x,
                pt.y,
                target,
                null_mut(),
            );

            let _ = PostMessageW(target, WM_NULL, 0, 0);
            let _ = DestroyMenu(hmenu);

            if selected <= 0 {
                return None;
            }
            let selected_usize = selected as usize;
            id_map
                .into_iter()
                .find(|(cid, _)| *cid == selected_usize)
                .map(|(_, id)| id)
        }
    }

    pub async fn show_video_context_menu(
        app: AppHandle,
        items: Vec<NativeMenuItem>,
    ) -> AppResult<Option<String>> {
        let win = app
            .get_webview_window("main")
            .ok_or_else(|| AppError::WindowUnavailable("Main window not found".to_string()))?;
        let hwnd = win
            .hwnd()
            .map_err(|err| AppError::WindowUnavailable(format!("Failed to get HWND: {err}")))?
            .0 as isize;

        let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
        app.run_on_main_thread(move || {
            let res = show_popup_menu_on_hwnd(hwnd, &items);
            let _ = tx.send(res);
        })
        .map_err(|err| {
            AppError::Internal(format!("Failed to dispatch menu to main thread: {err}"))
        })?;

        let selected = tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten())
            .await
            .map_err(|err| AppError::Internal(format!("Menu task failed: {err}")))?;

        Ok(selected)
    }
}

#[cfg(windows)]
pub async fn show_video_context_menu(
    app: AppHandle,
    items: Vec<NativeMenuItem>,
) -> AppResult<Option<String>> {
    win32::show_video_context_menu(app, items).await
}

#[cfg(not(windows))]
pub async fn show_video_context_menu(
    _app: AppHandle,
    _items: Vec<NativeMenuItem>,
) -> AppResult<Option<String>> {
    Ok(None)
}
