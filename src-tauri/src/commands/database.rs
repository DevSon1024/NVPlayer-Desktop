use std::collections::BTreeMap;
use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::app::paths::validate_non_empty_arg;
use crate::app::state::AppState;
use crate::db::{
    AddFilesToPlaylistResult, AddOrUpdateMediaMetadata, DatabaseBackupInfo, DatabaseStatusSnapshot,
    MediaRecord, PlaylistRecord, PlaylistWithItems, UpdateMediaMetadataInput,
};
use crate::errors::{AppError, AppResult};

async fn run_db_blocking<T, F>(state: &State<'_, AppState>, op: F) -> AppResult<T>
where
    T: Send + 'static,
    F: FnOnce(&crate::db::service::MediaDatabaseService) -> AppResult<T> + Send + 'static,
{
    state.require_active()?;
    let db = Arc::clone(state.database());
    tauri::async_runtime::spawn_blocking(move || op(&db))
        .await
        .map_err(|err| AppError::Internal(format!("Database worker task join error: {err}")))?
}

#[tauri::command]
pub async fn db_get_status(state: State<'_, AppState>) -> AppResult<DatabaseStatusSnapshot> {
    run_db_blocking(&state, |db| db.get_status()).await
}

// --- Media & Library Commands ---

#[tauri::command]
pub async fn db_library_get_all(state: State<'_, AppState>) -> AppResult<Vec<MediaRecord>> {
    run_db_blocking(&state, |db| db.get_all_media()).await
}

#[tauri::command]
pub async fn db_library_get_recent(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<MediaRecord>> {
    let max = limit.unwrap_or(20);
    run_db_blocking(&state, move |db| db.get_recent_media(max)).await
}

#[tauri::command]
pub async fn db_library_search(
    state: State<'_, AppState>,
    query: String,
) -> AppResult<Vec<MediaRecord>> {
    run_db_blocking(&state, move |db| db.search_media(&query)).await
}

#[tauri::command]
pub async fn db_library_add_or_update(
    state: State<'_, AppState>,
    file_path: String,
    metadata: Option<AddOrUpdateMediaMetadata>,
) -> AppResult<MediaRecord> {
    run_db_blocking(&state, move |db| {
        db.add_or_update_media(&file_path, metadata)
    })
    .await
}

#[tauri::command]
pub async fn db_library_remove(state: State<'_, AppState>, id: String) -> AppResult<bool> {
    let clean_id = validate_non_empty_arg(&id, "id")?.to_string();
    run_db_blocking(&state, move |db| db.remove_media(&clean_id)).await
}

#[tauri::command]
pub async fn db_library_update_position(
    state: State<'_, AppState>,
    file_path: String,
    position: f64,
    duration: Option<f64>,
) -> AppResult<bool> {
    run_db_blocking(&state, move |db| {
        db.update_playback_position(&file_path, position, duration)
    })
    .await
}

#[tauri::command]
pub async fn db_library_update_metadata(
    state: State<'_, AppState>,
    id: String,
    metadata: UpdateMediaMetadataInput,
) -> AppResult<bool> {
    let clean_id = validate_non_empty_arg(&id, "id")?.to_string();
    run_db_blocking(&state, move |db| {
        db.update_media_metadata(&clean_id, metadata)
    })
    .await
}

#[tauri::command]
pub async fn db_library_update_thumbnail_key(
    state: State<'_, AppState>,
    file_path: String,
    thumbnail_key: String,
) -> AppResult<bool> {
    run_db_blocking(&state, move |db| {
        db.update_thumbnail_key(&file_path, &thumbnail_key)
    })
    .await
}

#[tauri::command]
pub async fn db_library_clear_thumbnail_keys(state: State<'_, AppState>) -> AppResult<usize> {
    run_db_blocking(&state, |db| db.clear_all_thumbnail_keys()).await
}

// --- Playlist Commands ---

#[tauri::command]
pub async fn db_playlist_create(
    state: State<'_, AppState>,
    name: String,
) -> AppResult<PlaylistRecord> {
    run_db_blocking(&state, move |db| db.create_playlist(&name)).await
}

#[tauri::command]
pub async fn db_playlist_rename(
    state: State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<Option<PlaylistRecord>> {
    run_db_blocking(&state, move |db| db.rename_playlist(&id, &name)).await
}

#[tauri::command]
pub async fn db_playlist_delete(state: State<'_, AppState>, id: String) -> AppResult<bool> {
    run_db_blocking(&state, move |db| db.delete_playlist(&id)).await
}

#[tauri::command]
pub async fn db_playlist_get_all(state: State<'_, AppState>) -> AppResult<Vec<PlaylistRecord>> {
    run_db_blocking(&state, |db| db.get_playlists()).await
}

#[tauri::command]
pub async fn db_playlist_get_details(
    state: State<'_, AppState>,
    id: String,
) -> AppResult<Option<PlaylistWithItems>> {
    run_db_blocking(&state, move |db| db.get_playlist_with_items(&id)).await
}

#[tauri::command]
pub async fn db_playlist_add_items(
    state: State<'_, AppState>,
    playlist_id: String,
    media_ids: Vec<String>,
) -> AppResult<usize> {
    run_db_blocking(&state, move |db| {
        db.add_items_to_playlist(&playlist_id, &media_ids)
    })
    .await
}

#[tauri::command]
pub async fn db_playlist_add_files(
    state: State<'_, AppState>,
    playlist_id: String,
    file_paths: Vec<String>,
) -> AppResult<AddFilesToPlaylistResult> {
    run_db_blocking(&state, move |db| {
        db.add_files_to_playlist(&playlist_id, &file_paths)
    })
    .await
}

#[tauri::command]
pub async fn db_playlist_remove_item(
    state: State<'_, AppState>,
    playlist_id: String,
    media_id: String,
) -> AppResult<bool> {
    run_db_blocking(&state, move |db| {
        db.remove_item_from_playlist(&playlist_id, &media_id)
    })
    .await
}

#[tauri::command]
pub async fn db_playlist_reorder_items(
    state: State<'_, AppState>,
    playlist_id: String,
    media_ids: Vec<String>,
) -> AppResult<bool> {
    run_db_blocking(&state, move |db| {
        db.reorder_playlist_items(&playlist_id, &media_ids)
    })
    .await
}

// --- Settings & Backup Commands ---

#[tauri::command]
pub async fn db_settings_get_all(
    state: State<'_, AppState>,
) -> AppResult<BTreeMap<String, String>> {
    run_db_blocking(&state, |db| db.get_all_settings()).await
}

#[tauri::command]
pub async fn db_settings_set(
    state: State<'_, AppState>,
    key: String,
    value: String,
) -> AppResult<bool> {
    run_db_blocking(&state, move |db| db.set_setting(&key, &value)).await
}

#[tauri::command]
pub async fn db_settings_set_all(
    state: State<'_, AppState>,
    settings: BTreeMap<String, String>,
) -> AppResult<usize> {
    run_db_blocking(&state, move |db| db.set_all_settings(&settings)).await
}

#[tauri::command]
pub async fn db_settings_reset(state: State<'_, AppState>) -> AppResult<usize> {
    run_db_blocking(&state, |db| db.reset_settings()).await
}

#[tauri::command]
pub async fn db_settings_export_json(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<String> {
    let version = app.package_info().version.to_string();
    run_db_blocking(&state, move |db| db.export_settings_json(&version)).await
}

#[tauri::command]
pub async fn db_settings_import_json(
    state: State<'_, AppState>,
    raw_json: String,
) -> AppResult<BTreeMap<String, String>> {
    run_db_blocking(&state, move |db| db.import_settings_json(&raw_json)).await
}

#[tauri::command]
pub async fn db_backup_create(
    state: State<'_, AppState>,
    dest_path: Option<String>,
) -> AppResult<DatabaseBackupInfo> {
    let dest = dest_path
        .map(|raw| crate::app::paths::validate_local_path_syntax(&raw, "destPath"))
        .transpose()?;
    run_db_blocking(&state, move |db| db.create_backup(dest.as_deref())).await
}

#[tauri::command]
pub async fn db_backup_restore(
    state: State<'_, AppState>,
    backup_path: String,
) -> AppResult<DatabaseStatusSnapshot> {
    let path = crate::app::paths::validate_local_path_syntax(&backup_path, "backupPath")?;
    run_db_blocking(&state, move |db| db.restore_from_backup(&path)).await
}
