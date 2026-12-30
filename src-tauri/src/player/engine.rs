use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::app::paths::{validate_local_path_syntax, validate_non_empty_arg};
use crate::errors::{AppError, AppResult};
use crate::player::bindings::mpv_format;
use crate::player::events::{
    apply_native_fields, read_native_snapshot, FullscreenToggleEmitter, MpvEventWorker,
    PlaybackStatusEmitter,
};
use crate::player::ffi::{resolve_libmpv_path, LibmpvLibrary, MpvHandle, WakeupSignal};
use crate::player::state::{
    CaptureFrameResult, MediaPlaybackState, MediaTrackInfo, MpvApiVersion, MpvProofOfConceptResult,
    PlaybackStatus, PlayerLifecycleState, PlayerServiceStatus, PlayerTracksSnapshot,
    SUPPORTED_VIDEO_EXTENSIONS,
};
use crate::services::ManagedService;

struct EngineControlState {
    lifecycle: PlayerLifecycleState,
    api_version: Option<MpvApiVersion>,
    last_error: Option<String>,
    worker: Option<MpvEventWorker>,
    signal: Option<Arc<WakeupSignal>>,
}

/// Authoritative native libmpv playback engine.
/// Owns at most one `MpvHandle` and one `MpvEventWorker` at a time.
pub struct PlayerEngine {
    dll_override: Option<PathBuf>,
    resource_dir: Mutex<Option<PathBuf>>,
    video_hwnd: Mutex<Option<isize>>,
    control: Mutex<EngineControlState>,
    handle_slot: Arc<Mutex<Option<MpvHandle>>>,
    playback_status: Arc<Mutex<PlaybackStatus>>,
    status_emitter: Mutex<Option<PlaybackStatusEmitter>>,
    fullscreen_emitter: Mutex<Option<FullscreenToggleEmitter>>,
}

impl PlayerEngine {
    pub fn new() -> Self {
        Self::with_options(None, None)
    }

    pub fn with_options(dll_override: Option<PathBuf>, resource_dir: Option<PathBuf>) -> Self {
        Self {
            dll_override,
            resource_dir: Mutex::new(resource_dir),
            video_hwnd: Mutex::new(None),
            control: Mutex::new(EngineControlState {
                lifecycle: PlayerLifecycleState::Uninitialized,
                api_version: None,
                last_error: None,
                worker: None,
                signal: None,
            }),
            handle_slot: Arc::new(Mutex::new(None)),
            playback_status: Arc::new(Mutex::new(PlaybackStatus::default())),
            status_emitter: Mutex::new(None),
            fullscreen_emitter: Mutex::new(None),
        }
    }

    pub fn set_resource_dir(&self, dir: PathBuf) {
        if let Ok(mut guard) = self.resource_dir.lock() {
            *guard = Some(dir);
        }
    }

    pub fn set_video_window_hwnd(&self, hwnd: Option<isize>) {
        if let Ok(mut guard) = self.video_hwnd.lock() {
            *guard = hwnd.filter(|h| *h != 0);
        }
    }

    pub fn video_window_hwnd(&self) -> Option<isize> {
        self.video_hwnd.lock().ok().and_then(|g| *g)
    }

    pub fn set_emitters(
        &self,
        status_emitter: Option<PlaybackStatusEmitter>,
        fullscreen_emitter: Option<FullscreenToggleEmitter>,
    ) {
        if let Ok(mut guard) = self.status_emitter.lock() {
            *guard = status_emitter;
        }
        if let Ok(mut guard) = self.fullscreen_emitter.lock() {
            *guard = fullscreen_emitter;
        }
    }

    pub fn get_status(&self) -> PlayerServiceStatus {
        match self.control.lock() {
            Ok(guard) => PlayerServiceStatus {
                state: guard.lifecycle,
                api_version: guard.api_version.clone(),
                error: guard.last_error.clone(),
            },
            Err(_) => PlayerServiceStatus {
                state: PlayerLifecycleState::Failed,
                api_version: None,
                error: Some("PlayerEngine control mutex poisoned".to_string()),
            },
        }
    }

    pub fn get_playback_status(&self) -> AppResult<PlaybackStatus> {
        let guard = self
            .playback_status
            .lock()
            .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
        Ok(guard.clone())
    }

    /// Executes an isolated create -> init -> destroy proof-of-concept check.
    pub fn run_proof_of_concept(&self) -> MpvProofOfConceptResult {
        let status = self.get_status();
        if status.state == PlayerLifecycleState::Initialized {
            if let Some(ver) = status.api_version {
                return MpvProofOfConceptResult {
                    success: true,
                    stage: "instance_initialized".to_string(),
                    api_version: Some(ver),
                    error: None,
                    error_code: None,
                };
            }
        }

        let res_dir = self.resource_dir.lock().ok().and_then(|g| g.clone());
        let dll_path = match resolve_libmpv_path(self.dll_override.as_deref(), res_dir.as_deref()) {
            Ok(p) => p,
            Err(err) => {
                return MpvProofOfConceptResult {
                    success: false,
                    stage: "uninitialized".to_string(),
                    api_version: None,
                    error: Some(err.to_string()),
                    error_code: None,
                };
            }
        };

        let lib = match LibmpvLibrary::load(&dll_path) {
            Ok(l) => l,
            Err(err) => {
                return MpvProofOfConceptResult {
                    success: false,
                    stage: "uninitialized".to_string(),
                    api_version: None,
                    error: Some(err.to_string()),
                    error_code: None,
                };
            }
        };

        let ver = match lib.client_api_version() {
            Ok(v) => v,
            Err(err) => {
                return MpvProofOfConceptResult {
                    success: false,
                    stage: "dll_loaded".to_string(),
                    api_version: None,
                    error: Some(err.to_string()),
                    error_code: None,
                };
            }
        };

        let handle = match MpvHandle::create(lib) {
            Ok(h) => h,
            Err(err) => {
                return MpvProofOfConceptResult {
                    success: false,
                    stage: "version_checked".to_string(),
                    api_version: Some(ver),
                    error: Some(err.to_string()),
                    error_code: None,
                };
            }
        };

        let _ = handle.set_property_string("vo", "null");
        let _ = handle.set_property_string("ao", "null");
        let _ = handle.set_property_string("idle", "yes");

        if let Err(err) = handle.initialize() {
            return MpvProofOfConceptResult {
                success: false,
                stage: "instance_created".to_string(),
                api_version: Some(ver),
                error: Some(err.to_string()),
                error_code: None,
            };
        }

        drop(handle);

        MpvProofOfConceptResult {
            success: true,
            stage: "instance_destroyed".to_string(),
            api_version: Some(ver),
            error: None,
            error_code: None,
        }
    }

    pub fn initialize_with_headless(&self, headless: bool) -> AppResult<PlayerServiceStatus> {
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| AppError::Internal("PlayerEngine control mutex poisoned".to_string()))?;

        match ctrl.lifecycle {
            PlayerLifecycleState::ShuttingDown => {
                return Err(AppError::ShuttingDown(
                    "Cannot initialize: Native player is currently shutting down".to_string(),
                ));
            }
            PlayerLifecycleState::Initialized => {
                return Ok(PlayerServiceStatus {
                    state: ctrl.lifecycle,
                    api_version: ctrl.api_version.clone(),
                    error: ctrl.last_error.clone(),
                });
            }
            PlayerLifecycleState::Initializing => {
                return Err(AppError::AlreadyInitialized(
                    "Native player initialization already in progress".to_string(),
                ));
            }
            PlayerLifecycleState::Uninitialized
            | PlayerLifecycleState::Failed
            | PlayerLifecycleState::Shutdown => {}
        }

        ctrl.lifecycle = PlayerLifecycleState::Initializing;
        ctrl.last_error = None;

        let res_dir = self.resource_dir.lock().ok().and_then(|g| g.clone());
        let init_result: AppResult<(MpvApiVersion, MpvHandle, MpvEventWorker, Arc<WakeupSignal>)> =
            (|| {
                let dll_path =
                    resolve_libmpv_path(self.dll_override.as_deref(), res_dir.as_deref())?;
                let lib = LibmpvLibrary::load(&dll_path)?;
                let api_ver = lib.client_api_version()?;
                let mut handle = MpvHandle::create(lib)?;

                let hwnd = if headless {
                    None
                } else {
                    self.video_window_hwnd()
                };
                if let Some(wid) = hwnd {
                    handle.set_property_string("wid", &wid.to_string())?;
                    handle.set_property_string("vo", "gpu")?;
                    let _ = handle.set_property_string("gpu-api", "d3d11");
                    // Use d3d11va-copy/auto-copy so non-mod-16 10-bit HEVC (e.g. 1280x536) avoids green bottom strips.
                    // Never enable d3d11-flip=yes on a WS_CHILD HWND (causes black frames).
                    let _ = handle.set_property_string("hwdec", "d3d11va-copy,auto-copy");
                    let _ = handle.set_property_string("scale", "bilinear");
                    let _ = handle.set_property_string("cscale", "bilinear");
                    let _ = handle.set_property_string("dscale", "bilinear");
                    let _ = handle.set_property_string("dither-depth", "no");
                    let _ = handle.set_property_string("deband", "no");
                    let _ = handle.set_property_string("correct-downscaling", "no");
                    let _ = handle.set_property_string("linear-downscaling", "no");
                    let _ = handle.set_property_string("sigmoid-upscaling", "no");
                    let _ = handle.set_property_string("fbo-format", "rgba8");
                    let _ = handle.set_property_string("video-sync", "audio");
                    let _ = handle.set_property_string("hr-seek", "yes");
                } else {
                    handle.set_property_string("vo", "null")?;
                }
                let _ = handle.set_property_string("demuxer-max-bytes", "33554432");
                let _ = handle.set_property_string("demuxer-max-back-bytes", "16777216");
                let _ = handle.set_property_string("cache-secs", "10");
                if headless {
                    let _ = handle.set_property_string("ao", "null");
                }
                handle.set_property_string("idle", "yes")?;
                handle.set_property_string("input-default-bindings", "no")?;
                handle.set_property_string("input-vo-keyboard", "no")?;
                handle.set_property_string("input-cursor", "yes")?;

                handle.initialize()?;

                handle.observe_property(1, "pause", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(2, "time-pos", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(3, "duration", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(4, "volume", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(5, "eof-reached", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(6, "dwidth", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(7, "dheight", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(8, "mute", mpv_format::MPV_FORMAT_NONE)?;
                handle.observe_property(9, "fullscreen", mpv_format::MPV_FORMAT_NONE)?;
                let _ = handle.command(&["keybind", "MBTN_LEFT_DBL", "cycle fullscreen"]);

                let signal = Arc::new(WakeupSignal::new());
                handle.set_wakeup_signal(Arc::clone(&signal));

                // Initial synchronous snapshot read before starting event worker.
                let (fields, _) = read_native_snapshot(&handle);
                if let Ok(mut st) = self.playback_status.lock() {
                    apply_native_fields(&mut st, fields);
                }

                {
                    let mut slot = self.handle_slot.lock().map_err(|_| {
                        AppError::Internal("handle_slot mutex poisoned".to_string())
                    })?;
                    *slot = Some(handle);
                }

                let status_emitter = self.status_emitter.lock().ok().and_then(|g| g.clone());
                let fs_emitter = self.fullscreen_emitter.lock().ok().and_then(|g| g.clone());
                let worker = MpvEventWorker::spawn(
                    Arc::clone(&self.handle_slot),
                    Arc::clone(&self.playback_status),
                    Arc::clone(&signal),
                    status_emitter,
                    fs_emitter,
                )
                .map_err(|err| {
                    AppError::Internal(format!("Failed to spawn mpv event worker: {err}"))
                })?;

                // Re-grab handle ref only for version/state reporting via ctrl below.
                let dummy_handle = {
                    let mut slot = self.handle_slot.lock().map_err(|_| {
                        AppError::Internal("handle_slot mutex poisoned".to_string())
                    })?;
                    slot.take().expect("handle was just placed")
                };

                Ok((api_ver, dummy_handle, worker, signal))
            })();

        match init_result {
            Ok((api_ver, handle, worker, signal)) => {
                if let Ok(mut slot) = self.handle_slot.lock() {
                    *slot = Some(handle);
                }
                ctrl.api_version = Some(api_ver.clone());
                ctrl.worker = Some(worker);
                ctrl.signal = Some(signal);
                ctrl.lifecycle = PlayerLifecycleState::Initialized;
                Ok(PlayerServiceStatus {
                    state: ctrl.lifecycle,
                    api_version: Some(api_ver),
                    error: None,
                })
            }
            Err(err) => {
                // Ensure any partially created handle is destroyed safely.
                if let Ok(mut slot) = self.handle_slot.lock() {
                    drop(slot.take());
                }
                ctrl.lifecycle = PlayerLifecycleState::Failed;
                ctrl.last_error = Some(err.to_string());
                Err(err)
            }
        }
    }

    pub fn initialize(&self) -> AppResult<PlayerServiceStatus> {
        self.initialize_with_headless(false)
    }

    pub fn shutdown_engine(&self) -> AppResult<PlayerServiceStatus> {
        let mut ctrl = self
            .control
            .lock()
            .map_err(|_| AppError::Internal("PlayerEngine control mutex poisoned".to_string()))?;

        if ctrl.lifecycle == PlayerLifecycleState::Shutdown {
            return Ok(PlayerServiceStatus {
                state: ctrl.lifecycle,
                api_version: ctrl.api_version.clone(),
                error: ctrl.last_error.clone(),
            });
        }

        ctrl.lifecycle = PlayerLifecycleState::ShuttingDown;

        // 1. Signal wakeup condvar and join the event worker thread BEFORE destroying `MpvHandle`.
        if let Some(signal) = ctrl.signal.take() {
            signal.mark_closed();
        }
        if let Some(mut worker) = ctrl.worker.take() {
            worker.stop_and_join();
        }

        // 2. Drain any remaining events and drop `MpvHandle` (`mpv_terminate_destroy` + callback reclaim).
        let taken_handle = self
            .handle_slot
            .lock()
            .map_err(|_| AppError::Internal("handle_slot mutex poisoned".to_string()))?
            .take();
        drop(taken_handle);

        ctrl.lifecycle = PlayerLifecycleState::Shutdown;

        let reset_snapshot = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            *st = PlaybackStatus::default();
            st.clone()
        };

        let status_out = PlayerServiceStatus {
            state: ctrl.lifecycle,
            api_version: ctrl.api_version.clone(),
            error: ctrl.last_error.clone(),
        };
        drop(ctrl);

        self.emit_status(&reset_snapshot);
        Ok(status_out)
    }

    pub fn load_media(&self, file_path: &str) -> AppResult<PlaybackStatus> {
        let validated_path = validate_local_path_syntax(file_path, "filePath")?;
        let ext = validated_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_ascii_lowercase()))
            .unwrap_or_default();

        if !SUPPORTED_VIDEO_EXTENSIONS.contains(&ext.as_str()) {
            return Err(AppError::InvalidInput(format!(
                "Unsupported video format \"{ext}\". Supported extensions: {}",
                SUPPORTED_VIDEO_EXTENSIONS.join(", ")
            )));
        }

        if !validated_path.is_file() {
            return Err(AppError::ValidationFailed(format!(
                "File does not exist: {}",
                validated_path.display()
            )));
        }

        self.ensure_initialized()?;

        let path_str = validated_path.to_string_lossy().into_owned();
        {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.current_file = Some(path_str.clone());
            st.media_state = MediaPlaybackState::Loading;
            st.position = None;
            st.duration = None;
            st.error = None;
        }
        if let Ok(snap) = self.get_playback_status() {
            self.emit_status(&snap);
        }

        let cmd_res = self.with_handle(|h| {
            // Reset stream-only properties so custom headers/titles never leak into local playback.
            let _ = h.set_property_string("user-agent", "");
            let _ = h.set_property_string("referrer", "");
            let _ = h.set_property_string("http-header-fields", "");
            let _ = h.set_property_string("force-media-title", "");
            h.command(&["loadfile", &path_str, "replace"])
        });
        if let Err(err) = cmd_res {
            let err_snapshot = {
                let mut st = self
                    .playback_status
                    .lock()
                    .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
                st.media_state = MediaPlaybackState::Error;
                st.error = Some(err.to_string());
                st.clone()
            };
            self.emit_status(&err_snapshot);
            return Err(err);
        }

        self.get_playback_status()
    }

    pub fn load_network_stream(
        &self,
        url: &str,
        title: Option<&str>,
        ytdl_format: Option<&str>,
        user_agent: Option<&str>,
        referrer: Option<&str>,
        http_header_fields: Option<&[String]>,
    ) -> AppResult<PlaybackStatus> {
        let validated_url = crate::app::paths::validate_stream_url(url)?;
        self.ensure_initialized()?;

        {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.current_file = Some(validated_url.clone());
            st.media_state = MediaPlaybackState::Loading;
            st.position = None;
            st.duration = None;
            st.error = None;
        }
        if let Ok(snap) = self.get_playback_status() {
            self.emit_status(&snap);
        }

        let clean_title = title.map(str::trim).filter(|s| !s.is_empty()).unwrap_or("");
        let clean_ytdl_fmt = ytdl_format
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("bestvideo+bestaudio/best");
        let clean_ua = user_agent
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("");
        let clean_ref = referrer
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("");
        let clean_headers = http_header_fields
            .map(|fields| {
                fields
                    .iter()
                    .map(|f| f.trim())
                    .filter(|f| !f.is_empty())
                    .collect::<Vec<_>>()
                    .join(",")
            })
            .unwrap_or_default();

        let cmd_res = self.with_handle(|h| {
            let _ = h.set_property_string("ytdl", "yes");
            let _ = h.set_property_string("ytdl-format", clean_ytdl_fmt);
            let _ = h.set_property_string("force-media-title", clean_title);
            let _ = h.set_property_string("user-agent", clean_ua);
            let _ = h.set_property_string("referrer", clean_ref);
            let _ = h.set_property_string("http-header-fields", &clean_headers);
            h.command(&["loadfile", &validated_url, "replace"])
        });

        if let Err(err) = cmd_res {
            let err_snapshot = {
                let mut st = self
                    .playback_status
                    .lock()
                    .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
                st.media_state = MediaPlaybackState::Error;
                st.error = Some(err.to_string());
                st.clone()
            };
            self.emit_status(&err_snapshot);
            return Err(err);
        }

        self.get_playback_status()
    }

    pub fn play(&self) -> AppResult<PlaybackStatus> {
        let (has_file, state) = {
            let st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            (st.current_file.is_some(), st.media_state)
        };
        if !has_file || state == MediaPlaybackState::Idle {
            return Err(AppError::InvalidInput(
                "Cannot play: No media file loaded".to_string(),
            ));
        }
        if state == MediaPlaybackState::Loading {
            return Err(AppError::InvalidInput(
                "Cannot play: Media is currently loading".to_string(),
            ));
        }

        self.with_handle(|h| {
            if state == MediaPlaybackState::Ended {
                h.command(&["seek", "0", "absolute"])?;
            }
            h.set_property_string("pause", "no")
        })?;

        let snap = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            if state == MediaPlaybackState::Ended {
                st.position = Some(0.0);
            }
            st.paused = false;
            st.media_state = MediaPlaybackState::Playing;
            st.clone()
        };
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn pause(&self) -> AppResult<PlaybackStatus> {
        let (has_file, state) = {
            let st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            (st.current_file.is_some(), st.media_state)
        };
        if !has_file || state == MediaPlaybackState::Idle {
            return Err(AppError::InvalidInput(
                "Cannot pause: No media file loaded".to_string(),
            ));
        }
        if state == MediaPlaybackState::Loading {
            return Err(AppError::InvalidInput(
                "Cannot pause: Media is currently loading".to_string(),
            ));
        }

        self.with_handle(|h| h.set_property_string("pause", "yes"))?;

        let snap = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.paused = true;
            if st.media_state == MediaPlaybackState::Playing {
                st.media_state = MediaPlaybackState::Paused;
            }
            st.clone()
        };
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn toggle_pause(&self) -> AppResult<PlaybackStatus> {
        let should_play = {
            let st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.paused || st.media_state == MediaPlaybackState::Ended
        };
        if should_play {
            self.play()
        } else {
            self.pause()
        }
    }

    pub fn seek(&self, mut position_seconds: f64) -> AppResult<PlaybackStatus> {
        if !position_seconds.is_finite() {
            return Err(AppError::InvalidInput(
                "Invalid seek position: Value must be a finite number".to_string(),
            ));
        }
        if position_seconds < 0.0 {
            return Err(AppError::InvalidInput(
                "Invalid seek position: Cannot seek to a negative timestamp".to_string(),
            ));
        }

        let (has_file, state, duration) = {
            let st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            (st.current_file.is_some(), st.media_state, st.duration)
        };
        if !has_file || state == MediaPlaybackState::Idle {
            return Err(AppError::InvalidInput(
                "Cannot seek: No media file loaded".to_string(),
            ));
        }
        if state == MediaPlaybackState::Loading {
            return Err(AppError::InvalidInput(
                "Cannot seek: Media is currently loading".to_string(),
            ));
        }

        if let Some(dur) = duration {
            if position_seconds > dur {
                position_seconds = dur;
            }
        }

        let pos_arg = position_seconds.to_string();
        self.with_handle(|h| h.command(&["seek", &pos_arg, "absolute"]))?;

        let snap = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.position = Some(position_seconds);
            if st.media_state == MediaPlaybackState::Ended
                && position_seconds < st.duration.unwrap_or(position_seconds)
            {
                st.media_state = if st.paused {
                    MediaPlaybackState::Paused
                } else {
                    MediaPlaybackState::Playing
                };
            }
            st.clone()
        };
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn set_volume(&self, volume_percent: f64) -> AppResult<PlaybackStatus> {
        if !volume_percent.is_finite() {
            return Err(AppError::InvalidInput(
                "Invalid volume: Value must be a finite number".to_string(),
            ));
        }
        if !(0.0..=100.0).contains(&volume_percent) {
            return Err(AppError::InvalidInput(
                "Invalid volume: Value must be between 0 and 100".to_string(),
            ));
        }

        let target = volume_percent.round() as i32;
        let target_str = target.to_string();
        let was_muted = self
            .playback_status
            .lock()
            .map(|s| s.muted)
            .unwrap_or(false);

        self.with_handle(|h| {
            h.set_property_string("volume", &target_str)?;
            if was_muted && target > 0 {
                let _ = h.set_property_string("mute", "no");
            }
            Ok(())
        })?;

        let snap = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.volume = target;
            if st.muted && target > 0 {
                st.muted = false;
            }
            st.clone()
        };
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn set_muted(&self, muted: bool) -> AppResult<PlaybackStatus> {
        self.with_handle(|h| h.set_property_string("mute", if muted { "yes" } else { "no" }))?;
        let snap = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.muted = muted;
            st.clone()
        };
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn toggle_mute(&self) -> AppResult<PlaybackStatus> {
        let current = self
            .playback_status
            .lock()
            .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?
            .muted;
        self.set_muted(!current)
    }

    pub fn set_speed(&self, speed: f64) -> AppResult<PlaybackStatus> {
        if !speed.is_finite() {
            return Err(AppError::InvalidInput(
                "Invalid speed: Value must be a finite number".to_string(),
            ));
        }
        let target = speed.clamp(0.1, 10.0);
        self.with_handle(|h| h.set_property_string("speed", &target.to_string()))?;
        let snap = {
            let mut st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            st.speed = Some(target);
            st.clone()
        };
        self.emit_status(&snap);
        Ok(snap)
    }

    pub fn frame_step(&self) -> AppResult<PlaybackStatus> {
        self.with_handle(|h| {
            h.command_async(0, &["frame-step"])?;
            let (fields, _) = read_native_snapshot(h);
            Ok(fields)
        })
        .and_then(|fields| {
            let snap = {
                let mut st = self
                    .playback_status
                    .lock()
                    .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
                st.paused = true;
                st.media_state = MediaPlaybackState::Paused;
                apply_native_fields(&mut st, fields);
                st.clone()
            };
            self.emit_status(&snap);
            Ok(snap)
        })
    }

    pub fn frame_back_step(&self) -> AppResult<PlaybackStatus> {
        self.with_handle(|h| {
            h.command_async(0, &["frame-back-step"])?;
            let (fields, _) = read_native_snapshot(h);
            Ok(fields)
        })
        .and_then(|fields| {
            let snap = {
                let mut st = self
                    .playback_status
                    .lock()
                    .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
                st.paused = true;
                st.media_state = MediaPlaybackState::Paused;
                apply_native_fields(&mut st, fields);
                st.clone()
            };
            self.emit_status(&snap);
            Ok(snap)
        })
    }

    pub fn capture_frame(&self, custom_dir: Option<String>) -> CaptureFrameResult {
        if self.get_status().state != PlayerLifecycleState::Initialized {
            return CaptureFrameResult {
                success: false,
                file_path: None,
                frame_number: None,
                error: Some("Cannot capture frame: Native player is not initialized".to_string()),
            };
        }

        let (current_file, position, fps) = {
            let st = match self.playback_status.lock() {
                Ok(g) => g,
                Err(_) => {
                    return CaptureFrameResult {
                        success: false,
                        file_path: None,
                        frame_number: None,
                        error: Some(
                            "Cannot capture frame: PlaybackStatus mutex poisoned".to_string(),
                        ),
                    };
                }
            };
            (
                st.current_file.clone(),
                st.position.unwrap_or(0.0),
                st.fps.unwrap_or(24.0),
            )
        };

        let file = match current_file {
            Some(f) => f,
            None => {
                return CaptureFrameResult {
                    success: false,
                    file_path: None,
                    frame_number: None,
                    error: Some("Cannot capture frame: No video file loaded".to_string()),
                };
            }
        };

        let save_dir = match custom_dir {
            Some(d) if !d.trim().is_empty() => PathBuf::from(d),
            _ => {
                let base = std::env::var("USERPROFILE")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("."));
                base.join("Pictures").join("Nosved Player")
            }
        };

        if let Err(e) = std::fs::create_dir_all(&save_dir) {
            return CaptureFrameResult {
                success: false,
                file_path: None,
                frame_number: None,
                error: Some(format!("Failed to create save directory: {}", e)),
            };
        }

        let stem = Path::new(&file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("video");
        let safe_stem: String = stem
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();

        let frame_number = (position.max(0.0) * fps).round() as i64;
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let filename = format!("{}_F{}_{}.png", safe_stem, frame_number, timestamp);
        let output_path = save_dir.join(filename);
        let output_path_str = output_path.to_string_lossy().to_string();

        let cmd_res =
            self.with_handle(|h| h.command(&["screenshot-to-file", &output_path_str, "video"]));

        match cmd_res {
            Ok(_) => CaptureFrameResult {
                success: true,
                file_path: Some(output_path_str),
                frame_number: Some(frame_number),
                error: None,
            },
            Err(e) => CaptureFrameResult {
                success: false,
                file_path: None,
                frame_number: None,
                error: Some(format!("Screenshot failed: {}", e)),
            },
        }
    }

    pub fn get_tracks(&self) -> AppResult<PlayerTracksSnapshot> {
        if self.get_status().state != PlayerLifecycleState::Initialized {
            return Ok(PlayerTracksSnapshot::default());
        }

        self.with_handle(|h| Ok(read_tracks_from_handle(h)))
    }

    pub fn get_media_info(&self) -> AppResult<crate::player::state::MediaInfo> {
        if self.get_status().state != PlayerLifecycleState::Initialized {
            return Ok(crate::player::state::MediaInfo::default());
        }

        let (current_file, media_state) = {
            let st = self
                .playback_status
                .lock()
                .map_err(|_| AppError::Internal("PlaybackStatus mutex poisoned".to_string()))?;
            (st.current_file.clone(), st.media_state)
        };

        if current_file.is_none() || media_state == MediaPlaybackState::Idle {
            return Ok(crate::player::state::MediaInfo::default());
        }

        self.with_handle(|h| Ok(read_media_info_from_handle(h, current_file.as_deref())))
    }

    pub fn set_audio_track(&self, track_id: &str) -> AppResult<PlayerTracksSnapshot> {
        let clean = validate_non_empty_arg(track_id, "trackId")?;
        self.with_handle(|h| {
            h.set_property_string("aid", clean)?;
            Ok(read_tracks_from_handle(h))
        })
    }

    pub fn set_subtitle_track(&self, track_id: &str) -> AppResult<PlayerTracksSnapshot> {
        let clean = validate_non_empty_arg(track_id, "trackId")?;
        self.with_handle(|h| {
            h.set_property_string("sid", clean)?;
            if clean != "no" {
                let _ = h.set_property_string("sub-visibility", "yes");
            }
            Ok(read_tracks_from_handle(h))
        })
    }

    pub fn set_subtitles_visible(&self, visible: bool) -> AppResult<PlayerTracksSnapshot> {
        self.with_handle(|h| {
            h.set_property_string("sub-visibility", if visible { "yes" } else { "no" })?;
            Ok(read_tracks_from_handle(h))
        })
    }

    pub fn add_subtitle_file(&self, file_path: &str) -> AppResult<PlayerTracksSnapshot> {
        let validated = validate_local_path_syntax(file_path, "filePath")?;
        if !validated.is_file() {
            return Err(AppError::ValidationFailed(format!(
                "Subtitle file does not exist: {}",
                validated.display()
            )));
        }
        let path_str = validated.to_string_lossy().into_owned();
        self.with_handle(|h| {
            h.command(&["sub-add", &path_str, "select"])?;
            Ok(read_tracks_from_handle(h))
        })
    }

    pub fn set_subtitle_delay(&self, seconds: f64) -> AppResult<f64> {
        if !seconds.is_finite() {
            return Err(AppError::InvalidInput(
                "Seconds must be a finite number".to_string(),
            ));
        }
        self.with_handle(|h| h.set_property_string("sub-delay", &seconds.to_string()))?;
        Ok(seconds)
    }

    pub fn set_subtitle_font_size(&self, size: f64) -> AppResult<f64> {
        if !size.is_finite() || size <= 0.0 {
            return Err(AppError::InvalidInput(
                "Font size must be a positive finite number".to_string(),
            ));
        }
        self.with_handle(|h| h.set_property_string("sub-font-size", &size.to_string()))?;
        Ok(size)
    }

    pub fn set_subtitle_color(&self, color: &str) -> AppResult<String> {
        let clean = validate_non_empty_arg(color, "color")?.to_string();
        self.with_handle(|h| h.set_property_string("sub-color", &clean))?;
        Ok(clean)
    }

    pub fn set_audio_delay(&self, seconds: f64) -> AppResult<f64> {
        if !seconds.is_finite() {
            return Err(AppError::InvalidInput(
                "Seconds must be a finite number".to_string(),
            ));
        }
        self.with_handle(|h| h.set_property_string("audio-delay", &seconds.to_string()))?;
        Ok(seconds)
    }

    pub fn get_property_string(&self, name: &str) -> AppResult<Option<String>> {
        let clean = validate_non_empty_arg(name, "propertyName")?;
        self.with_handle(|h| Ok(h.get_property_string(clean)))
    }

    pub fn set_property_string(&self, name: &str, value: &str) -> AppResult<()> {
        let clean = validate_non_empty_arg(name, "propertyName")?;
        self.with_handle(|h| h.set_property_string(clean, value))
    }

    fn ensure_initialized(&self) -> AppResult<()> {
        let state = self.get_status().state;
        if state != PlayerLifecycleState::Initialized {
            self.initialize()?;
        }
        Ok(())
    }

    fn with_handle<T>(&self, f: impl FnOnce(&MpvHandle) -> AppResult<T>) -> AppResult<T> {
        let ctrl_state = self.get_status().state;
        match ctrl_state {
            PlayerLifecycleState::Initialized => {}
            PlayerLifecycleState::ShuttingDown => {
                return Err(AppError::ShuttingDown(
                    "Native player is shutting down".to_string(),
                ));
            }
            PlayerLifecycleState::Shutdown => {
                return Err(AppError::AlreadyShutdown(
                    "Native player has been shut down".to_string(),
                ));
            }
            _ => {
                return Err(AppError::NotInitialized(
                    "Native player instance is not initialized".to_string(),
                ));
            }
        }

        let guard = self
            .handle_slot
            .lock()
            .map_err(|_| AppError::Internal("handle_slot mutex poisoned".to_string()))?;
        let handle = guard.as_ref().ok_or_else(|| {
            AppError::NotInitialized("Native player handle is not ready".to_string())
        })?;
        f(handle)
    }

    fn emit_status(&self, snapshot: &PlaybackStatus) {
        let emitter = self.status_emitter.lock().ok().and_then(|g| g.clone());
        if let Some(cb) = emitter {
            cb(snapshot);
        }
    }
}

impl Default for PlayerEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ManagedService for PlayerEngine {
    fn name(&self) -> &'static str {
        "player"
    }

    fn initialize(&self) -> AppResult<()> {
        self.initialize().map(|_| ())
    }

    fn shutdown(&self) -> AppResult<()> {
        self.shutdown_engine().map(|_| ())
    }

    fn is_active(&self) -> bool {
        matches!(
            self.get_status().state,
            PlayerLifecycleState::Initialized | PlayerLifecycleState::Initializing
        )
    }
}

fn read_tracks_from_handle(handle: &MpvHandle) -> PlayerTracksSnapshot {
    let mut audio_tracks = Vec::new();
    let mut subtitle_tracks = Vec::new();

    let count = handle
        .get_property_string("track-list/count")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(0);

    for i in 0..count {
        let track_type = handle.get_property_string(&format!("track-list/{i}/type"));
        let id = handle
            .get_property_string(&format!("track-list/{i}/id"))
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or((i + 1) as i64);
        let title = handle
            .get_property_string(&format!("track-list/{i}/title"))
            .filter(|s| !s.is_empty());
        let lang = handle
            .get_property_string(&format!("track-list/{i}/lang"))
            .filter(|s| !s.is_empty());
        let codec = handle
            .get_property_string(&format!("track-list/{i}/codec"))
            .filter(|s| !s.is_empty());
        let selected = handle
            .get_property_flag(&format!("track-list/{i}/selected"))
            .unwrap_or(false);
        let is_default = handle
            .get_property_flag(&format!("track-list/{i}/default"))
            .unwrap_or(false);

        match track_type.as_deref() {
            Some("audio") => audio_tracks.push(MediaTrackInfo {
                id,
                track_type: "audio".to_string(),
                title,
                lang,
                codec,
                selected,
                is_default,
            }),
            Some("sub") => subtitle_tracks.push(MediaTrackInfo {
                id,
                track_type: "sub".to_string(),
                title,
                lang,
                codec,
                selected,
                is_default,
            }),
            _ => {}
        }
    }

    let parse_selected = |prop: &str| -> Option<serde_json::Value> {
        let val = handle.get_property_string(prop)?;
        if val == "no" {
            Some(serde_json::Value::String("no".to_string()))
        } else if let Ok(n) = val.parse::<i64>() {
            Some(serde_json::Value::Number(n.into()))
        } else {
            None
        }
    };

    PlayerTracksSnapshot {
        audio_tracks,
        subtitle_tracks,
        selected_audio_id: parse_selected("aid"),
        selected_subtitle_id: parse_selected("sid"),
        subtitles_visible: handle.get_property_flag("sub-visibility").unwrap_or(true),
    }
}

fn non_empty_prop(handle: &MpvHandle, name: &str) -> Option<String> {
    handle
        .get_property_string(name)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn finite_f64_prop(handle: &MpvHandle, name: &str) -> Option<f64> {
    handle.get_property_f64(name).filter(|v| v.is_finite())
}

fn derive_hdr_format(
    has_video: bool,
    primaries: Option<&str>,
    gamma: Option<&str>,
    colormatrix: Option<&str>,
    sig_peak: Option<f64>,
    light: Option<&str>,
) -> Option<String> {
    if !has_video {
        return None;
    }
    let cm = colormatrix.unwrap_or("").to_ascii_lowercase();
    let gm = gamma.unwrap_or("").to_ascii_lowercase();
    let pr = primaries.unwrap_or("").to_ascii_lowercase();
    let lt = light.unwrap_or("").to_ascii_lowercase();

    if cm.contains("dolbyvision") || gm.contains("dolby") {
        return Some("Dolby Vision".to_string());
    }
    if gm == "pq" || gm == "smpte2084" || gm.contains("st2084") {
        return Some("HDR10 / PQ".to_string());
    }
    if gm == "hlg" || gm == "arib-std-b67" {
        return Some("HLG".to_string());
    }
    if pr == "bt.2020" && (sig_peak.unwrap_or(0.0) > 1.5 || lt == "hdr") {
        return Some("HDR".to_string());
    }
    Some("SDR".to_string())
}

fn read_media_info_from_handle(
    handle: &MpvHandle,
    current_file: Option<&str>,
) -> crate::player::state::MediaInfo {
    use crate::player::state::{
        MediaInfo, MediaInfoAudio, MediaInfoColor, MediaInfoGeneral, MediaInfoVideo,
        MediaTrackDetail,
    };

    let path = non_empty_prop(handle, "path").or_else(|| current_file.map(str::to_string));
    let is_network_stream = path
        .as_deref()
        .map(crate::app::paths::is_network_url)
        .unwrap_or(false);
    let filename = non_empty_prop(handle, "filename").or_else(|| {
        path.as_deref().and_then(|p| {
            std::path::Path::new(p)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        })
    });

    let general = MediaInfoGeneral {
        filename,
        path,
        file_format: non_empty_prop(handle, "file-format"),
        file_size: handle.get_property_i64("file-size").filter(|&s| s >= 0),
        duration: finite_f64_prop(handle, "duration").filter(|&d| d >= 0.0),
        is_network_stream,
        demuxer_cache_duration: finite_f64_prop(handle, "demuxer-cache-duration")
            .filter(|&d| d >= 0.0),
    };

    let video_codec = non_empty_prop(handle, "video-codec");
    let video_format = non_empty_prop(handle, "video-format");
    let width = handle.get_property_i64("video-params/w").filter(|&v| v > 0);
    let height = handle.get_property_i64("video-params/h").filter(|&v| v > 0);
    let has_video = video_codec.is_some() || width.is_some() || height.is_some();

    let video = MediaInfoVideo {
        codec: video_codec,
        codec_name: video_format,
        width,
        height,
        display_width: handle
            .get_property_i64("video-params/dw")
            .filter(|&v| v > 0),
        display_height: handle
            .get_property_i64("video-params/dh")
            .filter(|&v| v > 0),
        aspect: finite_f64_prop(handle, "video-params/aspect").filter(|&v| v > 0.0),
        container_fps: finite_f64_prop(handle, "container-fps").filter(|&v| v > 0.0),
        estimated_fps: finite_f64_prop(handle, "estimated-vf-fps").filter(|&v| v > 0.0),
        bitrate: finite_f64_prop(handle, "video-bitrate").filter(|&v| v > 0.0),
        hwdec_current: non_empty_prop(handle, "hwdec-current"),
        dropped_frames: handle
            .get_property_i64("frame-drop-count")
            .filter(|&v| v >= 0),
        decoder_dropped_frames: handle
            .get_property_i64("decoder-frame-drop-count")
            .filter(|&v| v >= 0),
    };

    let primaries = non_empty_prop(handle, "video-params/primaries");
    let gamma = non_empty_prop(handle, "video-params/gamma");
    let colormatrix = non_empty_prop(handle, "video-params/colormatrix");
    let sig_peak = finite_f64_prop(handle, "video-params/sig-peak").filter(|&v| v > 0.0);
    let light = non_empty_prop(handle, "video-params/light");
    let hdr_format = derive_hdr_format(
        has_video,
        primaries.as_deref(),
        gamma.as_deref(),
        colormatrix.as_deref(),
        sig_peak,
        light.as_deref(),
    );

    let color = MediaInfoColor {
        pixel_format: non_empty_prop(handle, "video-params/pixelformat"),
        hw_pixel_format: non_empty_prop(handle, "video-params/hw-pixelformat"),
        primaries,
        gamma,
        colormatrix,
        colorlevels: non_empty_prop(handle, "video-params/colorlevels"),
        sig_peak,
        light,
        hdr_format,
    };

    let audio = MediaInfoAudio {
        codec: non_empty_prop(handle, "audio-codec"),
        codec_name: non_empty_prop(handle, "audio-codec-name"),
        bitrate: finite_f64_prop(handle, "audio-bitrate").filter(|&v| v > 0.0),
        sample_rate: handle
            .get_property_i64("audio-params/samplerate")
            .filter(|&v| v > 0),
        channels: non_empty_prop(handle, "audio-params/channels"),
        channel_count: handle
            .get_property_i64("audio-params/channel-count")
            .filter(|&v| v > 0),
        sample_format: non_empty_prop(handle, "audio-params/format"),
    };

    let count = handle
        .get_property_i64("track-list/count")
        .and_then(|c| usize::try_from(c).ok())
        .unwrap_or(0);
    let mut tracks = Vec::with_capacity(count);
    for i in 0..count {
        let track_type = non_empty_prop(handle, &format!("track-list/{i}/type"))
            .unwrap_or_else(|| "unknown".to_string());
        let id = handle
            .get_property_i64(&format!("track-list/{i}/id"))
            .unwrap_or((i + 1) as i64);
        tracks.push(MediaTrackDetail {
            id,
            track_type,
            title: non_empty_prop(handle, &format!("track-list/{i}/title")),
            lang: non_empty_prop(handle, &format!("track-list/{i}/lang")),
            codec: non_empty_prop(handle, &format!("track-list/{i}/codec")),
            selected: handle
                .get_property_flag(&format!("track-list/{i}/selected"))
                .unwrap_or(false),
            is_default: handle
                .get_property_flag(&format!("track-list/{i}/default"))
                .unwrap_or(false),
            forced: handle
                .get_property_flag(&format!("track-list/{i}/forced"))
                .unwrap_or(false),
            external: handle
                .get_property_flag(&format!("track-list/{i}/external"))
                .unwrap_or(false),
            demux_w: handle
                .get_property_i64(&format!("track-list/{i}/demux-w"))
                .filter(|&v| v > 0),
            demux_h: handle
                .get_property_i64(&format!("track-list/{i}/demux-h"))
                .filter(|&v| v > 0),
            demux_fps: finite_f64_prop(handle, &format!("track-list/{i}/demux-fps"))
                .filter(|&v| v > 0.0),
            demux_channels: non_empty_prop(handle, &format!("track-list/{i}/demux-channels")),
            demux_samplerate: handle
                .get_property_i64(&format!("track-list/{i}/demux-samplerate"))
                .filter(|&v| v > 0),
        });
    }

    MediaInfo {
        loaded: true,
        general,
        video,
        color,
        audio,
        tracks,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// Generates a minimal valid RIFF AVI file (16x16 uncompressed RGB24, 24 fps, 48 frames = 2.0s)
    /// so real `libmpv-2.dll` tests run deterministically with zero external `ffmpeg.exe` dependency.
    fn write_synthetic_avi(path: &Path) {
        const WIDTH: u32 = 16;
        const HEIGHT: u32 = 16;
        const FPS: u32 = 24;
        const FRAMES: u32 = 48; // 2.0 seconds
        const FRAME_BYTES: u32 = WIDTH * HEIGHT * 3; // 768 bytes

        let mut chunks = Vec::new();
        let mut idx_entries = Vec::new();
        let mut offset_in_movi: u32 = 4; // starts after "movi" FourCC

        for f in 0..FRAMES {
            chunks.extend_from_slice(b"00db");
            chunks.extend_from_slice(&FRAME_BYTES.to_le_bytes());
            let val = ((f * 5) % 255) as u8;
            chunks.extend(std::iter::repeat(val).take(FRAME_BYTES as usize));

            idx_entries.extend_from_slice(b"00db");
            idx_entries.extend_from_slice(&0x10u32.to_le_bytes()); // AVIIF_KEYFRAME
            idx_entries.extend_from_slice(&offset_in_movi.to_le_bytes());
            idx_entries.extend_from_slice(&FRAME_BYTES.to_le_bytes());
            offset_in_movi += 8 + FRAME_BYTES;
        }

        // avih (56 bytes)
        let mut avih = Vec::new();
        avih.extend_from_slice(&(1_000_000u32 / FPS).to_le_bytes()); // dwMicroSecPerFrame
        avih.extend_from_slice(&(FRAME_BYTES * FPS).to_le_bytes()); // dwMaxBytesPerSec
        avih.extend_from_slice(&0u32.to_le_bytes()); // dwPaddingGranularity
        avih.extend_from_slice(&0x10u32.to_le_bytes()); // AVIF_HASINDEX
        avih.extend_from_slice(&FRAMES.to_le_bytes()); // dwTotalFrames
        avih.extend_from_slice(&0u32.to_le_bytes()); // dwInitialFrames
        avih.extend_from_slice(&1u32.to_le_bytes()); // dwStreams
        avih.extend_from_slice(&FRAME_BYTES.to_le_bytes()); // dwSuggestedBufferSize
        avih.extend_from_slice(&WIDTH.to_le_bytes());
        avih.extend_from_slice(&HEIGHT.to_le_bytes());
        avih.extend_from_slice(&[0u8; 16]); // reserved

        // strh (56 bytes)
        let mut strh = Vec::new();
        strh.extend_from_slice(b"vids");
        strh.extend_from_slice(b"DIB ");
        strh.extend_from_slice(&0u32.to_le_bytes()); // flags
        strh.extend_from_slice(&0u16.to_le_bytes()); // priority
        strh.extend_from_slice(&0u16.to_le_bytes()); // language
        strh.extend_from_slice(&0u32.to_le_bytes()); // initial frames
        strh.extend_from_slice(&1u32.to_le_bytes()); // dwScale
        strh.extend_from_slice(&FPS.to_le_bytes()); // dwRate
        strh.extend_from_slice(&0u32.to_le_bytes()); // dwStart
        strh.extend_from_slice(&FRAMES.to_le_bytes()); // dwLength
        strh.extend_from_slice(&FRAME_BYTES.to_le_bytes());
        strh.extend_from_slice(&0u32.to_le_bytes()); // quality
        strh.extend_from_slice(&0u32.to_le_bytes()); // sample size
        strh.extend_from_slice(&0i16.to_le_bytes());
        strh.extend_from_slice(&0i16.to_le_bytes());
        strh.extend_from_slice(&(WIDTH as i16).to_le_bytes());
        strh.extend_from_slice(&(HEIGHT as i16).to_le_bytes());

        // strf BITMAPINFOHEADER (40 bytes)
        let mut strf = Vec::new();
        strf.extend_from_slice(&40u32.to_le_bytes());
        strf.extend_from_slice(&(WIDTH as i32).to_le_bytes());
        strf.extend_from_slice(&(HEIGHT as i32).to_le_bytes());
        strf.extend_from_slice(&1u16.to_le_bytes()); // planes
        strf.extend_from_slice(&24u16.to_le_bytes()); // bpp
        strf.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
        strf.extend_from_slice(&FRAME_BYTES.to_le_bytes());
        strf.extend_from_slice(&[0u8; 16]);

        let mut strl_body = Vec::new();
        strl_body.extend_from_slice(b"strl");
        strl_body.extend_from_slice(b"strh");
        strl_body.extend_from_slice(&(strh.len() as u32).to_le_bytes());
        strl_body.extend_from_slice(&strh);
        strl_body.extend_from_slice(b"strf");
        strl_body.extend_from_slice(&(strf.len() as u32).to_le_bytes());
        strl_body.extend_from_slice(&strf);

        let mut hdrl_body = Vec::new();
        hdrl_body.extend_from_slice(b"hdrl");
        hdrl_body.extend_from_slice(b"avih");
        hdrl_body.extend_from_slice(&(avih.len() as u32).to_le_bytes());
        hdrl_body.extend_from_slice(&avih);
        hdrl_body.extend_from_slice(b"LIST");
        hdrl_body.extend_from_slice(&(strl_body.len() as u32).to_le_bytes());
        hdrl_body.extend_from_slice(&strl_body);

        let movi_size = 4 + chunks.len() as u32;
        let idx1_size = idx_entries.len() as u32;
        let riff_size = 4 + 8 + hdrl_body.len() as u32 + 8 + movi_size + 8 + idx1_size;

        let mut file_bytes = Vec::with_capacity(8 + riff_size as usize);
        file_bytes.extend_from_slice(b"RIFF");
        file_bytes.extend_from_slice(&riff_size.to_le_bytes());
        file_bytes.extend_from_slice(b"AVI ");
        file_bytes.extend_from_slice(b"LIST");
        file_bytes.extend_from_slice(&(hdrl_body.len() as u32).to_le_bytes());
        file_bytes.extend_from_slice(&hdrl_body);
        file_bytes.extend_from_slice(b"LIST");
        file_bytes.extend_from_slice(&movi_size.to_le_bytes());
        file_bytes.extend_from_slice(b"movi");
        file_bytes.extend_from_slice(&chunks);
        file_bytes.extend_from_slice(b"idx1");
        file_bytes.extend_from_slice(&idx1_size.to_le_bytes());
        file_bytes.extend_from_slice(&idx_entries);

        fs::write(path, file_bytes).expect("synthetic avi write should succeed");
    }

    fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if pred() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn real_libmpv_poc_lifecycle_and_callback_cleanup() {
        let engine = PlayerEngine::new();
        let poc = engine.run_proof_of_concept();
        assert!(poc.success, "PoC failed: {:?}", poc.error);
        assert_eq!(poc.stage, "instance_destroyed");
        assert_eq!(poc.api_version.as_ref().map(|v| v.major), Some(2));
    }

    #[test]
    fn real_libmpv_init_idempotency_property_access_and_repeated_shutdown() {
        let engine = PlayerEngine::new();

        // Commands before init must fail cleanly
        assert!(matches!(engine.play(), Err(AppError::InvalidInput(_))));
        assert!(matches!(
            engine.get_property_string("idle"),
            Err(AppError::NotInitialized(_))
        ));

        let st1 = engine
            .initialize_with_headless(true)
            .expect("init 1 succeeds");
        assert_eq!(st1.state, PlayerLifecycleState::Initialized);

        // Repeated initialization returns Initialized cleanly
        let st2 = engine
            .initialize_with_headless(true)
            .expect("repeated init succeeds");
        assert_eq!(st2.state, PlayerLifecycleState::Initialized);

        // Property retrieval & setting
        assert_eq!(
            engine.get_property_string("idle").unwrap().as_deref(),
            Some("yes")
        );
        engine.set_volume(42.0).expect("set volume succeeds");
        assert_eq!(engine.get_playback_status().unwrap().volume, 42);
        engine.set_muted(true).expect("set mute succeeds");
        assert!(engine.get_playback_status().unwrap().muted);
        engine.toggle_mute().expect("toggle mute succeeds");
        assert!(!engine.get_playback_status().unwrap().muted);

        // Shutdown and repeated shutdown
        let shut1 = engine.shutdown_engine().expect("shutdown 1 succeeds");
        assert_eq!(shut1.state, PlayerLifecycleState::Shutdown);
        let shut2 = engine
            .shutdown_engine()
            .expect("repeated shutdown succeeds");
        assert_eq!(shut2.state, PlayerLifecycleState::Shutdown);

        // Re-initialization after shutdown works cleanly
        let st3 = engine
            .initialize_with_headless(true)
            .expect("reinit after shutdown succeeds");
        assert_eq!(st3.state, PlayerLifecycleState::Initialized);
        engine.shutdown_engine().expect("final shutdown succeeds");
    }

    #[test]
    fn real_libmpv_playback_seek_events_invalid_media_and_shutdown_during_playback() {
        let temp_dir = std::env::temp_dir().join(format!("nv_phase3_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);
        let valid_avi = temp_dir.join("synthetic.avi");
        let corrupt_mp4 = temp_dir.join("corrupt.mp4");
        write_synthetic_avi(&valid_avi);
        fs::write(&corrupt_mp4, b"not a valid mp4 file").expect("corrupt write");

        let engine = PlayerEngine::new();
        let event_count = Arc::new(AtomicUsize::new(0));
        let last_event_state = Arc::new(Mutex::new(MediaPlaybackState::Idle));

        let ec_clone = Arc::clone(&event_count);
        let state_clone = Arc::clone(&last_event_state);
        engine.set_emitters(
            Some(Arc::new(move |status| {
                ec_clone.fetch_add(1, Ordering::SeqCst);
                if let Ok(mut g) = state_clone.lock() {
                    *g = status.media_state;
                }
            })),
            None,
        );

        engine
            .initialize_with_headless(true)
            .expect("headless init");

        // Invalid extension / nonexistent file validation
        assert!(engine.load_media(r"C:\nonexistent\test.mp3").is_err());
        assert!(engine.load_media(r"C:\nonexistent\missing.mp4").is_err());

        // Corrupt media triggers EndFile error event safely without crash
        let _ = engine.load_media(&corrupt_mp4.to_string_lossy());
        let saw_error = wait_until(Duration::from_secs(3), || {
            engine
                .get_playback_status()
                .map(|s| s.media_state == MediaPlaybackState::Error)
                .unwrap_or(false)
        });
        assert!(saw_error, "corrupt file should emit Error state");

        // Valid synthetic video: load -> play -> seek -> pause -> shutdown during playback
        engine
            .load_media(&valid_avi.to_string_lossy())
            .expect("valid synthetic avi load");

        let loaded = wait_until(Duration::from_secs(3), || {
            engine
                .get_playback_status()
                .map(|s| {
                    matches!(
                        s.media_state,
                        MediaPlaybackState::Playing | MediaPlaybackState::Paused
                    ) && s.duration.is_some()
                })
                .unwrap_or(false)
        });
        assert!(
            loaded,
            "synthetic video should reach loaded state with duration"
        );

        let play_st = engine.play().expect("play succeeds");
        assert!(!play_st.paused);
        assert_eq!(play_st.media_state, MediaPlaybackState::Playing);

        let seek_st = engine.seek(0.75).expect("seek succeeds");
        assert!(seek_st.position.unwrap_or(0.0) >= 0.7);
        assert!(engine.seek(-5.0).is_err(), "negative seek rejected");

        let pause_st = engine.pause().expect("pause succeeds");
        assert!(pause_st.paused);

        let tracks = engine.get_tracks().expect("track list query succeeds");
        assert!(tracks.audio_tracks.is_empty());

        // Resume and immediately shut down mid-playback
        engine.play().expect("resume succeeds");
        assert!(event_count.load(Ordering::SeqCst) >= 3);
        let shut = engine
            .shutdown_engine()
            .expect("shutdown during playback succeeds");
        assert_eq!(shut.state, PlayerLifecycleState::Shutdown);

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn verifies_missing_dll_and_invalid_dll_error_handling() {
        let engine = PlayerEngine::with_options(
            Some(PathBuf::from(r"C:\does_not_exist\libmpv-2.dll")),
            None,
        );
        assert!(engine.initialize_with_headless(true).is_err());
        assert_eq!(engine.get_status().state, PlayerLifecycleState::Failed);
    }

    #[cfg(windows)]
    #[test]
    fn attaches_win32_child_hwnd_with_vo_gpu_and_falls_back_to_vo_null() {
        use crate::windows::video_surface::NativeVideoSurface;
        use crate::windows::WindowSurfaceBounds;
        use std::ptr::{null, null_mut};
        use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WNDCLASSW,
            WS_OVERLAPPEDWINDOW,
        };

        unsafe extern "system" fn test_proc(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }

        // 1. Without HWND, initialize(false) falls back safely to vo=null.
        let engine_no_hwnd = PlayerEngine::new();
        engine_no_hwnd
            .initialize_with_headless(false)
            .expect("init without hwnd falls back cleanly");
        assert_eq!(
            engine_no_hwnd.get_property_string("vo").unwrap().as_deref(),
            Some("null")
        );
        engine_no_hwnd.shutdown_engine().unwrap();

        // 2. With live child HWND, initialize(false) configures wid and vo=gpu.
        let parent = unsafe {
            let cls: Vec<u16> = "NosvedEngineTestHost\0".encode_utf16().collect();
            let ttl: Vec<u16> = "NosvedEngineTest\0".encode_utf16().collect();
            let h_inst = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(test_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: h_inst,
                hIcon: null_mut(),
                hCursor: null_mut(),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: cls.as_ptr(),
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                0,
                cls.as_ptr(),
                ttl.as_ptr(),
                WS_OVERLAPPEDWINDOW,
                0,
                0,
                640,
                480,
                null_mut(),
                null_mut(),
                h_inst,
                null(),
            ) as isize
        };
        assert_ne!(parent, 0);

        let mut surface = NativeVideoSurface::new();
        let child_hwnd = surface.create(parent).expect("create child surface");
        surface
            .apply_bounds(WindowSurfaceBounds {
                x: 0,
                y: 0,
                width: 640,
                height: 360,
                visible: true,
            })
            .expect("apply bounds");

        let temp_dir = std::env::temp_dir().join(format!("nv_phase4_test_{}", std::process::id()));
        let _ = fs::create_dir_all(&temp_dir);
        let valid_avi = temp_dir.join("phase4_surface.avi");
        write_synthetic_avi(&valid_avi);

        let engine = PlayerEngine::new();
        engine.set_video_window_hwnd(Some(child_hwnd));
        engine
            .initialize_with_headless(false)
            .expect("init with child HWND succeeds");

        assert_eq!(
            engine.get_property_string("wid").unwrap().as_deref(),
            Some(child_hwnd.to_string().as_str())
        );
        assert_eq!(
            engine.get_property_string("vo").unwrap().as_deref(),
            Some("gpu")
        );

        engine
            .load_media(&valid_avi.to_string_lossy())
            .expect("load synthetic avi into vo=gpu surface");
        let loaded = wait_until(Duration::from_secs(3), || {
            engine
                .get_playback_status()
                .map(|s| {
                    matches!(
                        s.media_state,
                        MediaPlaybackState::Playing | MediaPlaybackState::Paused
                    )
                })
                .unwrap_or(false)
        });
        assert!(loaded, "vo=gpu playback should load cleanly on child HWND");

        // Shutdown player BEFORE destroying child surface & parent HWND.
        engine.shutdown_engine().expect("engine shutdown succeeds");
        engine.set_video_window_hwnd(None);
        surface.destroy();
        unsafe {
            DestroyWindow(parent as HWND);
        }
        let _ = fs::remove_dir_all(&temp_dir);
    }
}
