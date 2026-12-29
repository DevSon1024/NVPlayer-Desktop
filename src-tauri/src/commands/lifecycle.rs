use tauri::State;

use crate::app::lifecycle::LifecycleSnapshot;
use crate::app::paths::validate_local_path_syntax;
use crate::app::state::AppState;
use crate::errors::AppResult;

#[tauri::command]
pub fn app_initialize(state: State<'_, AppState>) -> AppResult<LifecycleSnapshot> {
    state.initialize()
}

#[tauri::command]
pub fn app_shutdown(state: State<'_, AppState>) -> AppResult<LifecycleSnapshot> {
    state.shutdown()
}

#[tauri::command]
pub fn app_get_lifecycle_status(state: State<'_, AppState>) -> AppResult<LifecycleSnapshot> {
    state.lifecycle_snapshot()
}

#[tauri::command]
pub fn app_validate_path(state: State<'_, AppState>, file_path: String) -> AppResult<String> {
    state.require_active()?;
    let validated = validate_local_path_syntax(&file_path, "filePath")?;
    Ok(validated.to_string_lossy().into_owned())
}

#[tauri::command]
pub fn app_take_pending_open_file(state: State<'_, AppState>) -> AppResult<Option<String>> {
    state.require_active()?;
    Ok(state.take_pending_open_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::errors::AppError;

    #[test]
    fn path_validation_blocks_after_shutdown_and_rejects_bad_paths() {
        let state = AppState::new_in_memory();
        state.initialize().expect("init succeeds");
        assert!(validate_local_path_syntax("   ", "filePath").is_err());
        assert!(validate_local_path_syntax("relative/movie.mp4", "filePath").is_err());

        state.shutdown().expect("shutdown succeeds");
        assert!(matches!(
            state.require_active(),
            Err(AppError::AlreadyShutdown(_))
        ));
    }
}
