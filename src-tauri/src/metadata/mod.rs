pub mod extractor;
pub mod jpeg;
pub mod service;
#[cfg(test)]
pub mod tests;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

use crate::app::paths::validate_non_empty_arg;
use crate::db::resolve_default_data_dir;
use crate::errors::{AppError, AppResult};

pub const THUMBNAIL_DIR_NAME: &str = "thumbnails";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedMetadata {
    pub duration: Option<f64>,
    pub video_width: Option<u32>,
    pub video_height: Option<u32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub thumbnail_key: Option<String>,
    pub file_size: Option<u64>,
    pub last_modified: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThumbnailMode {
    #[default]
    Smart,
    FramePosition,
    FirstFrame,
    Embedded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailStrategy {
    pub mode: ThumbnailMode,
    pub position: f64,
}

impl Default for ThumbnailStrategy {
    fn default() -> Self {
        Self {
            mode: ThumbnailMode::Smart,
            position: 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub struct ThumbnailGenerationStatus {
    pub is_generating: bool,
    pub pending_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct JpegInspectionResult {
    pub valid: bool,
    pub width: u32,
    pub height: u32,
    pub is_black: bool,
}

/// Normalizes a Windows filesystem path to match Node.js `path.resolve(p).toLowerCase()`
/// used by the Electron application.
pub fn normalize_path_for_key(raw_path: &str) -> String {
    let mut normalized = raw_path.replace('/', "\\");
    while normalized.contains(r"\\") && !normalized.starts_with(r"\\") {
        normalized = normalized.replace(r"\\", r"\");
    }
    // Trim trailing backslash unless it's a root drive like "C:\"
    if normalized.len() > 3 && normalized.ends_with('\\') {
        normalized.pop();
    }
    normalized.to_lowercase()
}

/// Computes the exact SHA-256 thumbnail cache key matching Electron's `computeMediaThumbnailKey`.
/// Formula: sha256(`${norm}:${fileSize ?? 0}:${lastModified ?? 0}:${stratKey}`)
pub fn compute_media_thumbnail_key(
    file_path: &str,
    file_size: Option<u64>,
    last_modified: Option<i64>,
    strategy: &ThumbnailStrategy,
) -> String {
    let norm = normalize_path_for_key(file_path);
    let size = file_size.unwrap_or(0);
    let mtime = last_modified.unwrap_or(0);
    let strat_key = match strategy.mode {
        ThumbnailMode::FramePosition => format!("frame_pos_{}", strategy.position.round() as i64),
        _ => "smart_5".to_string(),
    };

    let mut hasher = Sha256::new();
    let payload = format!("{norm}:{size}:{mtime}:{strat_key}");
    hasher.update(payload.as_bytes());
    let hash = hasher.finalize();
    format!("{hash:x}")
}

/// Validates whether a thumbnail key consists strictly of 64 hexadecimal characters.
pub fn is_valid_thumbnail_key(key: &str) -> bool {
    key.len() == 64 && key.chars().all(|c| c.is_ascii_hexdigit())
}

/// Returns true when a codec string represents a static image / attached cover art stream
/// rather than a real video stream (e.g. "png", "PNG (Portable Network Graphics) image", "mjpeg").
pub fn is_image_codec_name(codec: &str) -> bool {
    let lower = codec.trim().to_ascii_lowercase();
    lower == "png"
        || lower.starts_with("png ")
        || lower == "mjpeg"
        || lower.starts_with("mjpeg ")
        || lower == "jpeg"
        || lower.starts_with("jpeg ")
        || lower == "webp"
        || lower.starts_with("webp ")
        || lower == "bmp"
        || lower.starts_with("bmp ")
        || lower == "gif"
        || lower.starts_with("gif ")
        || lower == "tiff"
        || lower.starts_with("tiff ")
        || lower.contains("portable network graphics")
        || lower.contains("motion jpeg")
}

/// Resolves the `%APPDATA%\nosved-player-desktop\thumbnails` directory.
pub fn resolve_thumbnail_dir() -> AppResult<PathBuf> {
    let base_dir = resolve_default_data_dir()?;
    let thumb_dir = base_dir.join(THUMBNAIL_DIR_NAME);
    if !thumb_dir.exists() {
        std::fs::create_dir_all(&thumb_dir).map_err(|err| {
            AppError::Internal(format!(
                "Failed to create thumbnail directory at {}: {err}",
                thumb_dir.display()
            ))
        })?;
    }
    Ok(thumb_dir)
}

/// Extracts a 64-character lowercase hex thumbnail key from a URI string.
/// Matches Electron's `url.match(/([a-f0-9]{64})/i)`.
pub fn extract_thumbnail_key_from_uri(uri: &str) -> Option<String> {
    let lower = uri.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut run_start = None;
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_hexdigit() {
            if run_start.is_none() {
                run_start = Some(i);
            }
        } else if let Some(start) = run_start {
            if i - start == 64 {
                return Some(lower[start..i].to_string());
            }
            run_start = None;
        }
    }
    if let Some(start) = run_start {
        if bytes.len() - start == 64 {
            return Some(lower[start..].to_string());
        }
    }
    None
}

/// Resolves the absolute path to a cached thumbnail file, validating the key format.
pub fn resolve_thumbnail_path(thumbnail_key: &str) -> AppResult<Option<PathBuf>> {
    let valid_key = validate_non_empty_arg(thumbnail_key, "thumbnailKey")?;
    if !is_valid_thumbnail_key(valid_key) {
        return Err(AppError::ValidationFailed(
            "thumbnailKey must be a 64-character hex string".to_string(),
        ));
    }

    let thumb_dir = resolve_thumbnail_dir()?;
    let file_path = thumb_dir.join(format!("{}.jpg", valid_key.to_ascii_lowercase()));
    if file_path.is_file() {
        Ok(Some(file_path))
    } else {
        Ok(None)
    }
}
