use serde::{Deserialize, Serialize};

pub const SUPPORTED_VIDEO_EXTENSIONS: &[&str] = &[
    ".mp4", ".mkv", ".avi", ".mov", ".webm", ".flv", ".ts", ".m4v",
];

pub const SUPPORTED_SUBTITLE_EXTENSIONS: &[&str] =
    &[".srt", ".vtt", ".ass", ".ssa", ".sub", ".idx"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlayerLifecycleState {
    Uninitialized,
    Initializing,
    Initialized,
    Failed,
    ShuttingDown,
    Shutdown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaPlaybackState {
    Idle,
    Loading,
    Playing,
    Paused,
    Ended,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureFrameResult {
    pub success: bool,
    pub file_path: Option<String>,
    pub frame_number: Option<i64>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvApiVersion {
    pub raw: u32,
    pub major: u32,
    pub minor: u32,
    pub formatted: String,
}

impl MpvApiVersion {
    pub fn from_raw(raw: u32) -> Self {
        let major = raw >> 16;
        let minor = raw & 0xffff;
        Self {
            raw,
            major,
            minor,
            formatted: format!("{major}.{minor}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerServiceStatus {
    pub state: PlayerLifecycleState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_version: Option<MpvApiVersion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MpvProofOfConceptResult {
    pub success: bool,
    pub stage: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_version: Option<MpvApiVersion>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackStatus {
    pub media_state: MediaPlaybackState,
    pub current_file: Option<String>,
    pub position: Option<f64>,
    pub duration: Option<f64>,
    pub paused: bool,
    pub volume: i32,
    pub muted: bool,
    pub video_width: Option<u32>,
    pub video_height: Option<u32>,
    pub fps: Option<f64>,
    pub hwdec: Option<String>,
    pub speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Default for PlaybackStatus {
    fn default() -> Self {
        Self {
            media_state: MediaPlaybackState::Idle,
            current_file: None,
            position: None,
            duration: None,
            paused: true,
            volume: 100,
            muted: false,
            video_width: None,
            video_height: None,
            fps: None,
            hwdec: None,
            speed: Some(1.0),
            error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaTrackInfo {
    pub id: i64,
    #[serde(rename = "type")]
    pub track_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codec: Option<String>,
    pub selected: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerTracksSnapshot {
    pub audio_tracks: Vec<MediaTrackInfo>,
    pub subtitle_tracks: Vec<MediaTrackInfo>,
    pub selected_audio_id: Option<serde_json::Value>,
    pub selected_subtitle_id: Option<serde_json::Value>,
    pub subtitles_visible: bool,
}

impl Default for PlayerTracksSnapshot {
    fn default() -> Self {
        Self {
            audio_tracks: Vec::new(),
            subtitle_tracks: Vec::new(),
            selected_audio_id: None,
            selected_subtitle_id: None,
            subtitles_visible: true,
        }
    }
}



