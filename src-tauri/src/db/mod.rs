pub mod schema;
pub mod service;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

use crate::app::paths::validate_local_path_syntax;
use crate::errors::{AppError, AppResult};

pub const DB_FILENAME: &str = "nosved_media.db";
pub const ELECTRON_APP_DATA_FOLDER: &str = "nosved-player-desktop";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaRecord {
    pub id: String,
    pub file_path: String,
    pub file_name: String,
    pub duration: Option<f64>,
    pub file_size: Option<i64>,
    pub last_modified: Option<i64>,
    pub first_added: i64,
    pub last_opened: i64,
    pub last_position: Option<f64>,
    pub video_width: Option<i64>,
    pub video_height: Option<i64>,
    pub is_missing: bool,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub thumbnail_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistRecord {
    pub id: String,
    pub name: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub item_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistItemRecord {
    pub id: String,
    pub playlist_id: String,
    pub media_id: String,
    pub sort_order: i64,
    pub added_at: i64,
    pub media: MediaRecord,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistWithItems {
    pub playlist: PlaylistRecord,
    pub items: Vec<PlaylistItemRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AddFilesToPlaylistResult {
    pub added_count: usize,
    pub media_records: Vec<MediaRecord>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddOrUpdateMediaMetadata {
    pub duration: Option<f64>,
    pub video_width: Option<i64>,
    pub video_height: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateMediaMetadataInput {
    pub duration: Option<f64>,
    pub video_width: Option<i64>,
    pub video_height: Option<i64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub thumbnail_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatusSnapshot {
    pub initialized: bool,
    pub db_path: String,
    pub schema_version: i64,
    pub media_count: i64,
    pub playlist_count: i64,
    pub settings_count: i64,
    pub integrity_ok: bool,
    pub foreign_keys_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseBackupInfo {
    pub backup_path: String,
    pub source_path: String,
    pub size_bytes: u64,
    pub schema_version: i64,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFolderRecord {
    pub id: String,
    pub path: String,
    pub label: String,
    pub added_at: i64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct VideoCacheEntry {
    pub path: String,
    pub file_size: i64,
    pub modified_at: i64,
    pub duration: Option<f64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub thumbnail_key: Option<String>,
    pub thumbnail_path: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WatchHistoryEntry {
    pub path: String,
    pub file_name: String,
    pub position: f64,
    pub duration: Option<f64>,
    pub last_played_at: i64,
    pub watch_count: i64,
    pub is_watched: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PruneReport {
    pub pruned_cache: usize,
    pub pruned_thumbnails: usize,
    pub pruned_history: usize,
}

/// Resolves the Electron-compatible user data directory:
/// `%APPDATA%\nosved-player-desktop` on Windows.
pub fn resolve_default_data_dir() -> AppResult<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let p = PathBuf::from(appdata);
        if !p.as_os_str().is_empty() {
            return Ok(p.join(ELECTRON_APP_DATA_FOLDER));
        }
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let p = PathBuf::from(home);
        if !p.as_os_str().is_empty() {
            #[cfg(windows)]
            return Ok(p
                .join("AppData")
                .join("Roaming")
                .join(ELECTRON_APP_DATA_FOLDER));
            #[cfg(not(windows))]
            return Ok(p.join(".config").join(ELECTRON_APP_DATA_FOLDER));
        }
    }
    Err(AppError::Internal(
        "Unable to resolve application data directory for nosved_media.db".to_string(),
    ))
}

/// Resolves `%APPDATA%\nosved-player-desktop\nosved_media.db`.
pub fn resolve_default_db_path() -> AppResult<PathBuf> {
    Ok(resolve_default_data_dir()?.join(DB_FILENAME))
}

/// Normalizes a local media path lexically (matching Node `path.resolve`) without UNC `\\?\` prefixing.
pub fn normalize_media_path(raw_path: &str) -> AppResult<PathBuf> {
    let validated = validate_local_path_syntax(raw_path, "filePath")?;
    Ok(clean_path_lexically(&validated))
}

pub fn clean_path_lexically(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(Component::RootDir.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                let can_pop = matches!(
                    normalized.components().next_back(),
                    Some(Component::Normal(_))
                );
                if can_pop {
                    normalized.pop();
                }
            }
            Component::Normal(part) => normalized.push(part),
        }
    }
    normalized
}

pub fn current_epoch_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
