use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::db::{LibraryFolderRecord, PruneReport};
use crate::errors::{AppError, AppResult};
use crate::library::scanner::{list_explorer_directory as scan_explorer_dir, scan_library_roots};
use crate::library::{ExplorerDirectoryListing, LibraryRootFolder, LibrarySnapshot};

#[tauri::command]
pub async fn select_library_folder(
    app: AppHandle,
    state: State<'_, AppState>,
    title: Option<String>,
) -> AppResult<Option<Vec<LibraryRootFolder>>> {
    state.require_active()?;
    let picked = crate::commands::dialogs::dialog_pick_folder(
        app,
        Some(title.unwrap_or_else(|| "Select Video Library Folder".to_string())),
    )?;

    let Some(folder_path) = picked else {
        return Ok(None);
    };

    let db = Arc::clone(state.database());
    let watcher = Arc::clone(state.library_watcher());
    let roots = tauri::async_runtime::spawn_blocking(move || -> AppResult<Vec<LibraryRootFolder>> {
        db.add_library_folder(&folder_path, None)?;
        let db_roots = db.get_library_folders()?;
        let _ = watcher.sync_roots(&db_roots);
        let cache = db.get_video_cache_map()?;
        let watch = db.get_watch_history_map()?;
        let snap = scan_library_roots(&db_roots, &cache, &watch);
        Ok(snap.roots)
    })
    .await
    .map_err(|err| AppError::Internal(format!("select_library_folder task failed: {err}")))??;

    Ok(Some(roots))
}

#[tauri::command]
pub async fn get_library_roots(state: State<'_, AppState>) -> AppResult<Vec<LibraryRootFolder>> {
    state.require_active()?;
    let db = Arc::clone(state.database());
    tauri::async_runtime::spawn_blocking(move || {
        let db_roots = db.get_library_folders()?;
        let cache = db.get_video_cache_map()?;
        let watch = db.get_watch_history_map()?;
        Ok(scan_library_roots(&db_roots, &cache, &watch).roots)
    })
    .await
    .map_err(|err| AppError::Internal(format!("get_library_roots task failed: {err}")))?
}

#[tauri::command]
pub async fn add_library_root(
    state: State<'_, AppState>,
    path: String,
    label: Option<String>,
) -> AppResult<Vec<LibraryRootFolder>> {
    state.require_active()?;
    let db = Arc::clone(state.database());
    let watcher = Arc::clone(state.library_watcher());
    tauri::async_runtime::spawn_blocking(move || {
        if !Path::new(&path).is_dir() {
            return Err(AppError::ValidationFailed(format!(
                "Selected path is not an accessible directory: {path}"
            )));
        }
        db.add_library_folder(&path, label.as_deref())?;
        let db_roots = db.get_library_folders()?;
        let _ = watcher.sync_roots(&db_roots);
        let cache = db.get_video_cache_map()?;
        let watch = db.get_watch_history_map()?;
        Ok(scan_library_roots(&db_roots, &cache, &watch).roots)
    })
    .await
    .map_err(|err| AppError::Internal(format!("add_library_root task failed: {err}")))?
}

#[tauri::command]
pub async fn remove_library_root(
    state: State<'_, AppState>,
    path: String,
) -> AppResult<Vec<LibraryRootFolder>> {
    state.require_active()?;
    let db = Arc::clone(state.database());
    let watcher = Arc::clone(state.library_watcher());
    let thumb_dir = state.metadata().get_thumbnail_dir().to_path_buf();

    tauri::async_runtime::spawn_blocking(move || {
        db.remove_library_folder(&path)?;
        let db_roots = db.get_library_folders()?;
        let _ = watcher.sync_roots(&db_roots);
        let _ = db.prune_missing_files(None, &thumb_dir);
        let cache = db.get_video_cache_map()?;
        let watch = db.get_watch_history_map()?;
        Ok(scan_library_roots(&db_roots, &cache, &watch).roots)
    })
    .await
    .map_err(|err| AppError::Internal(format!("remove_library_root task failed: {err}")))?
}

#[tauri::command]
pub async fn scan_library(state: State<'_, AppState>) -> AppResult<LibrarySnapshot> {
    state.require_active()?;
    let db = Arc::clone(state.database());
    let thumb_dir = state.metadata().get_thumbnail_dir().to_path_buf();

    tauri::async_runtime::spawn_blocking(move || {
        let db_roots: Vec<LibraryFolderRecord> = db.get_library_folders()?;
        let cache = db.get_video_cache_map()?;
        let watch = db.get_watch_history_map()?;
        let snapshot = scan_library_roots(&db_roots, &cache, &watch);

        let existing_set: HashSet<String> = snapshot
            .videos
            .iter()
            .map(|v| v.path.to_lowercase())
            .collect();
        let _ = db.prune_missing_files(Some(&existing_set), &thumb_dir);

        Ok(snapshot)
    })
    .await
    .map_err(|err| AppError::Internal(format!("scan_library task failed: {err}")))?
}

#[tauri::command]
pub async fn list_explorer_directory(
    state: State<'_, AppState>,
    dir_path: Option<String>,
) -> AppResult<ExplorerDirectoryListing> {
    state.require_active()?;
    let db = Arc::clone(state.database());
    tauri::async_runtime::spawn_blocking(move || {
        let db_roots = db.get_library_folders()?;
        let cache = db.get_video_cache_map()?;
        let watch = db.get_watch_history_map()?;
        scan_explorer_dir(dir_path.as_deref(), &db_roots, &cache, &watch)
    })
    .await
    .map_err(|err| AppError::Internal(format!("list_explorer_directory task failed: {err}")))?
}

#[tauri::command]
pub fn hydrate_video_metadata(state: State<'_, AppState>, paths: Vec<String>) -> AppResult<usize> {
    state.require_active()?;
    Ok(state.library_hydrator().enqueue_batch(paths))
}

#[tauri::command]
pub async fn prune_deleted_library_data(state: State<'_, AppState>) -> AppResult<PruneReport> {
    state.require_active()?;
    let db = Arc::clone(state.database());
    let thumb_dir = state.metadata().get_thumbnail_dir().to_path_buf();
    tauri::async_runtime::spawn_blocking(move || db.prune_missing_files(None, &thumb_dir))
        .await
        .map_err(|err| AppError::Internal(format!("prune_deleted_library_data task failed: {err}")))?
}
