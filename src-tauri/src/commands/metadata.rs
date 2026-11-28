use tauri::State;

use crate::app::paths::validate_non_empty_arg;
use crate::app::state::AppState;
use crate::db::MediaRecord;
use crate::metadata::{is_valid_thumbnail_key, ThumbnailGenerationStatus};

#[tauri::command]
pub async fn metadata_extract_media(
    state: State<'_, AppState>,
    media_id: String,
    force: Option<bool>,
    priority: Option<u32>,
) -> Result<Option<MediaRecord>, String> {
    state.require_active().map_err(|e| e.to_string())?;
    let valid_id = validate_non_empty_arg(&media_id, "mediaId").map_err(|e| e.to_string())?;
    let meta_service = state.metadata().clone();
    let id_owned = valid_id.to_string();
    let force_val = force.unwrap_or(false);
    let prio_val = priority.unwrap_or(1); // Default to interactive priority 1

    tauri::async_runtime::spawn_blocking(move || {
        meta_service
            .extract_for_media(&id_owned, force_val, prio_val)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Join error: {e}"))?
}

#[tauri::command]
pub async fn metadata_refresh_all(
    state: State<'_, AppState>,
    force: Option<bool>,
) -> Result<usize, String> {
    state.require_active().map_err(|e| e.to_string())?;
    let meta_service = state.metadata().clone();
    let force_val = force.unwrap_or(false);

    tauri::async_runtime::spawn_blocking(move || {
        meta_service
            .refresh_all(force_val)
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Join error: {e}"))?
}

#[tauri::command]
pub async fn metadata_cleanup_cache(state: State<'_, AppState>) -> Result<usize, String> {
    state.require_active().map_err(|e| e.to_string())?;
    let meta_service = state.metadata().clone();

    tauri::async_runtime::spawn_blocking(move || {
        meta_service
            .cleanup_orphaned_thumbnails()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Join error: {e}"))?
}

#[tauri::command]
pub async fn metadata_clear_cache(state: State<'_, AppState>) -> Result<usize, String> {
    state.require_active().map_err(|e| e.to_string())?;
    let meta_service = state.metadata().clone();

    tauri::async_runtime::spawn_blocking(move || {
        meta_service
            .clear_all_thumbnails()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Join error: {e}"))?
}

#[tauri::command]
pub fn metadata_get_status(
    state: State<'_, AppState>,
) -> Result<ThumbnailGenerationStatus, String> {
    state.require_active().map_err(|e| e.to_string())?;
    Ok(state.metadata().get_status())
}

#[tauri::command]
pub fn metadata_get_thumbnail_path(
    state: State<'_, AppState>,
    thumbnail_key: String,
) -> Result<Option<String>, String> {
    state.require_active().map_err(|e| e.to_string())?;
    let valid_key =
        validate_non_empty_arg(&thumbnail_key, "thumbnailKey").map_err(|e| e.to_string())?;
    if !is_valid_thumbnail_key(valid_key) {
        return Err("Invalid thumbnail key format".to_string());
    }
    let path = state.metadata().get_thumbnail_path(valid_key);
    Ok(path.map(|p| p.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::AppError;

    #[test]
    fn validates_thumbnail_key_syntax() {
        let state = AppState::new_in_memory();
        state.initialize().expect("init succeeds");

        assert!(validate_non_empty_arg("   ", "thumbnailKey").is_err());
        assert!(!is_valid_thumbnail_key("not_a_hex_key"));
        assert!(!is_valid_thumbnail_key("1234")); // too short
        assert!(is_valid_thumbnail_key(
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        ));

        state.shutdown().expect("shutdown succeeds");
        assert!(matches!(
            state.require_active(),
            Err(AppError::AlreadyShutdown(_))
        ));
    }
}
