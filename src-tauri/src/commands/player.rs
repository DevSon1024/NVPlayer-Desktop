use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use crate::app::state::AppState;
use crate::errors::{AppError, AppResult};
use crate::player::state::{
    CaptureFrameResult, MediaInfo, MpvProofOfConceptResult, PlaybackStatus, PlayerServiceStatus,
    PlayerTracksSnapshot,
};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct YtdlpAvailability {
    pub available: bool,
    pub binary: Option<String>,
    pub version: Option<String>,
}

fn parse_track_id_value(track_id: serde_json::Value) -> AppResult<String> {
    match track_id {
        serde_json::Value::String(s) => {
            let trimmed = s.trim().to_string();
            if trimmed.is_empty() {
                return Err(AppError::InvalidInput(
                    "trackId must be a non-empty string or number".to_string(),
                ));
            }
            Ok(trimmed)
        }
        serde_json::Value::Number(n) => Ok(n.to_string()),
        _ => Err(AppError::InvalidInput(
            "trackId must be a string or number".to_string(),
        )),
    }
}

#[tauri::command]
pub fn app_test_native_mpv(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<MpvProofOfConceptResult> {
    state.require_active()?;
    if let Ok(res_dir) = app.path().resource_dir() {
        state.player().set_resource_dir(res_dir);
    }
    Ok(state.player().run_proof_of_concept())
}

#[tauri::command]
pub fn player_initialize(state: State<'_, AppState>) -> AppResult<PlayerServiceStatus> {
    state.require_active()?;
    state.player().initialize()
}

#[tauri::command]
pub fn player_get_status(state: State<'_, AppState>) -> AppResult<PlayerServiceStatus> {
    state.require_active()?;
    Ok(state.player().get_status())
}

#[tauri::command]
pub fn player_shutdown(state: State<'_, AppState>) -> AppResult<PlayerServiceStatus> {
    state.require_active()?;
    state.player().shutdown_engine()
}

#[tauri::command]
pub fn player_load_file(
    state: State<'_, AppState>,
    file_path: String,
) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().load_media(&file_path)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn player_load_network_stream(
    state: State<'_, AppState>,
    url: String,
    title: Option<String>,
    ytdl_format: Option<String>,
    user_agent: Option<String>,
    referrer: Option<String>,
    http_header_fields: Option<Vec<String>>,
) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    let player = Arc::clone(state.player());
    tauri::async_runtime::spawn_blocking(move || {
        player.load_network_stream(
            &url,
            title.as_deref(),
            ytdl_format.as_deref(),
            user_agent.as_deref(),
            referrer.as_deref(),
            http_header_fields.as_deref(),
        )
    })
    .await
    .map_err(|err| AppError::Internal(format!("Stream load task failed: {err}")))?
}

#[tauri::command]
pub async fn player_check_ytdlp_available() -> AppResult<YtdlpAvailability> {
    tauri::async_runtime::spawn_blocking(|| {
        for bin in ["yt-dlp", "youtube-dl"] {
            let mut cmd = std::process::Command::new(bin);
            cmd.arg("--version");
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                cmd.creation_flags(CREATE_NO_WINDOW);
            }
            if let Ok(output) = cmd.output() {
                if output.status.success() {
                    let ver = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    return YtdlpAvailability {
                        available: true,
                        binary: Some(bin.to_string()),
                        version: if ver.is_empty() { None } else { Some(ver) },
                    };
                }
            }
        }
        YtdlpAvailability {
            available: false,
            binary: None,
            version: None,
        }
    })
    .await
    .map_err(|err| AppError::Internal(format!("yt-dlp probe task failed: {err}")))
}

#[tauri::command]
pub fn player_play(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().play()
}

#[tauri::command]
pub fn player_pause(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().pause()
}

#[tauri::command]
pub fn player_toggle_pause(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().toggle_pause()
}

#[tauri::command]
pub fn player_seek(state: State<'_, AppState>, position_seconds: f64) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().seek(position_seconds)
}

#[tauri::command]
pub fn player_set_volume(
    state: State<'_, AppState>,
    volume_percent: f64,
) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().set_volume(volume_percent)
}

#[tauri::command]
pub fn player_set_muted(state: State<'_, AppState>, muted: bool) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().set_muted(muted)
}

#[tauri::command]
pub fn player_toggle_mute(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().toggle_mute()
}

#[tauri::command]
pub fn player_get_playback_status(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().get_playback_status()
}

#[tauri::command]
pub fn player_set_speed(state: State<'_, AppState>, speed: f64) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().set_speed(speed)
}

#[tauri::command]
pub fn player_frame_step(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().frame_step()
}

#[tauri::command]
pub fn player_frame_back_step(state: State<'_, AppState>) -> AppResult<PlaybackStatus> {
    state.require_active()?;
    state.player().frame_back_step()
}

#[tauri::command]
pub fn player_capture_frame(
    state: State<'_, AppState>,
    custom_dir: Option<String>,
) -> AppResult<CaptureFrameResult> {
    state.require_active()?;
    Ok(state.player().capture_frame(custom_dir))
}

#[tauri::command]
pub fn player_get_tracks(state: State<'_, AppState>) -> AppResult<PlayerTracksSnapshot> {
    state.require_active()?;
    state.player().get_tracks()
}

#[tauri::command]
pub fn player_get_media_info(state: State<'_, AppState>) -> AppResult<MediaInfo> {
    state.require_active()?;
    state.player().get_media_info()
}

#[tauri::command]
pub fn player_set_audio_track(
    state: State<'_, AppState>,
    track_id: serde_json::Value,
) -> AppResult<PlayerTracksSnapshot> {
    state.require_active()?;
    let id_str = parse_track_id_value(track_id)?;
    state.player().set_audio_track(&id_str)
}

#[tauri::command]
pub fn player_set_subtitle_track(
    state: State<'_, AppState>,
    track_id: serde_json::Value,
) -> AppResult<PlayerTracksSnapshot> {
    state.require_active()?;
    let id_str = parse_track_id_value(track_id)?;
    state.player().set_subtitle_track(&id_str)
}

#[tauri::command]
pub fn player_set_subtitles_visible(
    state: State<'_, AppState>,
    visible: bool,
) -> AppResult<PlayerTracksSnapshot> {
    state.require_active()?;
    state.player().set_subtitles_visible(visible)
}

#[tauri::command]
pub fn player_add_subtitle_file(
    state: State<'_, AppState>,
    file_path: String,
) -> AppResult<PlayerTracksSnapshot> {
    state.require_active()?;
    state.player().add_subtitle_file(&file_path)
}

#[tauri::command]
pub fn player_set_subtitle_delay(state: State<'_, AppState>, seconds: f64) -> AppResult<f64> {
    state.require_active()?;
    state.player().set_subtitle_delay(seconds)
}

#[tauri::command]
pub fn player_set_subtitle_font_size(state: State<'_, AppState>, size: f64) -> AppResult<f64> {
    state.require_active()?;
    state.player().set_subtitle_font_size(size)
}

#[tauri::command]
pub fn player_set_subtitle_color(state: State<'_, AppState>, color: String) -> AppResult<String> {
    state.require_active()?;
    state.player().set_subtitle_color(&color)
}

#[tauri::command]
pub fn player_set_audio_delay(state: State<'_, AppState>, seconds: f64) -> AppResult<f64> {
    state.require_active()?;
    state.player().set_audio_delay(seconds)
}

#[tauri::command]
pub fn player_get_property(state: State<'_, AppState>, name: String) -> AppResult<Option<String>> {
    state.require_active()?;
    state.player().get_property_string(&name)
}

#[tauri::command]
pub fn player_set_property(
    state: State<'_, AppState>,
    name: String,
    value: String,
) -> AppResult<()> {
    state.require_active()?;
    state.player().set_property_string(&name, &value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_rejects_invalid_track_ids() {
        assert_eq!(parse_track_id_value(serde_json::json!(1)).unwrap(), "1");
        assert_eq!(parse_track_id_value(serde_json::json!("no")).unwrap(), "no");
        assert!(parse_track_id_value(serde_json::json!("")).is_err());
        assert!(parse_track_id_value(serde_json::json!(true)).is_err());
    }
}
