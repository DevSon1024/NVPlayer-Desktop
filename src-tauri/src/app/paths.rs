use std::path::{Component, Path, PathBuf};

use crate::errors::{AppError, AppResult};

const MAX_PATH_CHARS: usize = 32767;
const MAX_TEXT_ARG_CHARS: usize = 1024;

/// Validates a non-empty string argument without control characters or NUL bytes.
pub fn validate_non_empty_arg<'a>(raw: &'a str, field: &str) -> AppResult<&'a str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "{field} must be a non-empty string"
        )));
    }
    if trimmed.len() > MAX_TEXT_ARG_CHARS {
        return Err(AppError::ValidationFailed(format!(
            "{field} exceeds maximum allowed length"
        )));
    }
    if trimmed.contains('\0') {
        return Err(AppError::ValidationFailed(format!(
            "{field} contains forbidden NUL byte"
        )));
    }
    Ok(trimmed)
}

/// Validates a frontend-supplied filesystem path without performing blocking disk I/O.
/// Rejects empty strings, NUL bytes, URI schemes, and parent-directory traversal (`..`).
pub fn validate_local_path_syntax(raw: &str, field: &str) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::InvalidInput(format!(
            "{field} must be a non-empty file path"
        )));
    }
    if trimmed.len() > MAX_PATH_CHARS {
        return Err(AppError::ValidationFailed(format!(
            "{field} exceeds maximum path length"
        )));
    }
    if trimmed.contains('\0') {
        return Err(AppError::ValidationFailed(format!(
            "{field} contains forbidden NUL byte"
        )));
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("file://")
        || lower.starts_with("javascript:")
        || lower.starts_with("data:")
    {
        return Err(AppError::ValidationFailed(format!(
            "{field} must be a local filesystem path, not a URI"
        )));
    }

    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(AppError::ValidationFailed(format!(
            "{field} must be an absolute path"
        )));
    }

    for component in path.components() {
        if matches!(component, Component::ParentDir) {
            return Err(AppError::ValidationFailed(format!(
                "{field} must not contain parent traversal segments"
            )));
        }
    }

    Ok(path.to_path_buf())
}

pub const SUPPORTED_STREAM_SCHEMES: &[&str] = &[
    "http://", "https://", "rtsp://", "rtsps://", "rtmp://", "rtmps://", "mms://", "udp://",
];

/// Returns true when the string uses a supported network stream protocol.
pub fn is_network_url(raw: &str) -> bool {
    let lower = raw.trim().to_ascii_lowercase();
    SUPPORTED_STREAM_SCHEMES
        .iter()
        .any(|scheme| lower.starts_with(scheme))
}

/// Validates a network stream URL against supported protocols and structural rules.
pub fn validate_stream_url(raw: &str) -> AppResult<String> {
    let trimmed = validate_non_empty_arg(raw, "url")?;
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(AppError::InvalidInput(
            "Stream URL must not contain whitespace or control characters".to_string(),
        ));
    }

    let lower = trimmed.to_ascii_lowercase();
    let matched_scheme = SUPPORTED_STREAM_SCHEMES
        .iter()
        .find(|scheme| lower.starts_with(*scheme))
        .copied();

    let Some(scheme) = matched_scheme else {
        return Err(AppError::InvalidInput(
            "Unsupported stream protocol. Use http://, https://, rtsp://, rtsps://, rtmp://, rtmps://, mms://, or udp://"
                .to_string(),
        ));
    };

    let remainder = &trimmed[scheme.len()..];
    let authority = remainder.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() {
        return Err(AppError::InvalidInput(
            "Stream URL must include a valid host or address".to_string(),
        ));
    }

    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_and_nul_args() {
        assert!(matches!(
            validate_non_empty_arg("   ", "name"),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            validate_non_empty_arg("abc\0def", "name"),
            Err(AppError::ValidationFailed(_))
        ));
    }

    #[test]
    fn rejects_relative_uri_and_traversal_paths() {
        assert!(validate_local_path_syntax("relative/video.mp4", "filePath").is_err());
        assert!(validate_local_path_syntax("file:///C:/video.mp4", "filePath").is_err());
        assert!(validate_local_path_syntax(r"C:\Videos\..\secret.mp4", "filePath").is_err());
        assert!(validate_local_path_syntax("C:\\Videos\\demo.mp4\0", "filePath").is_err());
    }

    #[test]
    fn accepts_clean_windows_absolute_path() {
        let parsed = validate_local_path_syntax(r"C:\Videos\demo.mp4", "filePath")
            .expect("valid absolute path should pass");
        assert_eq!(parsed, PathBuf::from(r"C:\Videos\demo.mp4"));
    }

    #[test]
    fn validates_supported_network_stream_urls() {
        assert!(is_network_url("https://example.com/live/stream.m3u8"));
        assert!(is_network_url("RTSP://192.168.1.10:554/stream1"));
        assert!(!is_network_url(r"C:\Videos\demo.mp4"));

        assert_eq!(
            validate_stream_url("https://example.com/video.mp4").unwrap(),
            "https://example.com/video.mp4"
        );
        assert!(validate_stream_url("file:///C:/video.mp4").is_err());
        assert!(validate_stream_url("javascript:alert(1)").is_err());
        assert!(validate_stream_url("https://").is_err());
        assert!(validate_stream_url("https://example.com/bad url").is_err());
    }
}
