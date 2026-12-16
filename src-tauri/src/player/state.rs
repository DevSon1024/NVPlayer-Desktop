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

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaTrackDetail {
    pub id: i64,
    #[serde(rename = "type")]
    pub track_type: String,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub codec: Option<String>,
    pub selected: bool,
    pub is_default: bool,
    pub forced: bool,
    pub external: bool,
    pub demux_w: Option<i64>,
    pub demux_h: Option<i64>,
    pub demux_fps: Option<f64>,
    pub demux_channels: Option<String>,
    pub demux_samplerate: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoGeneral {
    pub filename: Option<String>,
    pub path: Option<String>,
    pub file_format: Option<String>,
    pub file_size: Option<i64>,
    pub duration: Option<f64>,
    pub is_network_stream: bool,
    pub demuxer_cache_duration: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoVideo {
    pub codec: Option<String>,
    pub codec_name: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub display_width: Option<i64>,
    pub display_height: Option<i64>,
    pub aspect: Option<f64>,
    pub container_fps: Option<f64>,
    pub estimated_fps: Option<f64>,
    pub bitrate: Option<f64>,
    pub hwdec_current: Option<String>,
    pub dropped_frames: Option<i64>,
    pub decoder_dropped_frames: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoColor {
    pub pixel_format: Option<String>,
    pub hw_pixel_format: Option<String>,
    pub primaries: Option<String>,
    pub gamma: Option<String>,
    pub colormatrix: Option<String>,
    pub colorlevels: Option<String>,
    pub sig_peak: Option<f64>,
    pub light: Option<String>,
    pub hdr_format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfoAudio {
    pub codec: Option<String>,
    pub codec_name: Option<String>,
    pub bitrate: Option<f64>,
    pub sample_rate: Option<i64>,
    pub channels: Option<String>,
    pub channel_count: Option<i64>,
    pub sample_format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    pub loaded: bool,
    pub general: MediaInfoGeneral,
    pub video: MediaInfoVideo,
    pub color: MediaInfoColor,
    pub audio: MediaInfoAudio,
    pub tracks: Vec<MediaTrackDetail>,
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
