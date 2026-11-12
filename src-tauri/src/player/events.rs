use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::player::bindings::{mpv_end_file_reason, mpv_event_id};
use crate::player::ffi::{DecodedMpvEvent, MpvHandle, WakeupSignal};
use crate::player::state::{MediaPlaybackState, PlaybackStatus};

pub type PlaybackStatusEmitter = Arc<dyn Fn(&PlaybackStatus) + Send + Sync>;
pub type FullscreenToggleEmitter = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub struct NativeSnapshotFields {
    paused: Option<bool>,
    volume: Option<i32>,
    duration: Option<f64>,
    position: Option<f64>,
    video_width: Option<u32>,
    video_height: Option<u32>,
    muted: Option<bool>,
    fps: Option<f64>,
    hwdec: Option<String>,
    speed: Option<f64>,
}

/// Reads current playback properties from `MpvHandle` without touching application status locks.
pub fn read_native_snapshot(handle: &MpvHandle) -> (NativeSnapshotFields, Option<String>) {
    let mut fields = NativeSnapshotFields::default();

    if let Some(p) = handle.get_property_flag("pause") {
        fields.paused = Some(p);
    }
    if let Some(vol) = handle.get_property_f64("volume") {
        fields.volume = Some(vol.round().clamp(0.0, 100.0) as i32);
    }
    fields.duration = handle.get_property_f64("duration");
    fields.position = handle.get_property_f64("time-pos");

    if let Some(w_str) = handle.get_property_string("dwidth") {
        if let Ok(w) = w_str.trim().parse::<u32>() {
            if w > 0 {
                fields.video_width = Some(w);
            }
        }
    }
    if let Some(h_str) = handle.get_property_string("dheight") {
        if let Ok(h) = h_str.trim().parse::<u32>() {
            if h > 0 {
                fields.video_height = Some(h);
            }
        }
    }
    if let Some(m) = handle.get_property_flag("mute") {
        fields.muted = Some(m);
    }

    let mut parsed_fps = handle
        .get_property_f64("container-fps")
        .filter(|v| *v > 0.0)
        .map(|v| (v * 100.0).round() / 100.0);
    if parsed_fps.is_none() {
        parsed_fps = handle
            .get_property_f64("estimated-vf-fps")
            .filter(|v| *v > 0.0)
            .map(|v| (v * 100.0).round() / 100.0);
    }
    fields.fps = parsed_fps;

    let hwdec_current = handle
        .get_property_string("hwdec-current")
        .filter(|s| !s.is_empty() && s != "no");
    let hwdec_cfg = handle
        .get_property_string("hwdec")
        .filter(|s| !s.is_empty() && s != "no");
    fields.hwdec = hwdec_current.or(hwdec_cfg);

    if let Some(spd) = handle.get_property_f64("speed") {
        fields.speed = Some(spd);
    }

    let fullscreen_str = handle.get_property_string("fullscreen");
    (fields, fullscreen_str)
}

pub fn apply_native_fields(status: &mut PlaybackStatus, fields: NativeSnapshotFields) {
    if let Some(paused) = fields.paused {
        status.paused = paused;
        if status.media_state == MediaPlaybackState::Playing && paused {
            status.media_state = MediaPlaybackState::Paused;
        } else if status.media_state == MediaPlaybackState::Paused && !paused {
            status.media_state = MediaPlaybackState::Playing;
        }
    }
    if let Some(vol) = fields.volume {
        status.volume = vol;
    }
    if fields.duration.is_some() {
        status.duration = fields.duration;
    }
    if fields.position.is_some() {
        status.position = fields.position;
    }
    if fields.video_width.is_some() {
        status.video_width = fields.video_width;
    }
    if fields.video_height.is_some() {
        status.video_height = fields.video_height;
    }
    if let Some(muted) = fields.muted {
        status.muted = muted;
    }
    if fields.fps.is_some() {
        status.fps = fields.fps;
    }
    status.hwdec = fields.hwdec;
    if fields.speed.is_some() {
        status.speed = fields.speed;
    }
}

/// Single authoritative event-consumer thread for `MpvHandle`.
/// Driven by `mpv_set_wakeup_callback` + `Condvar` (zero tight polling).
pub struct MpvEventWorker {
    signal: Arc<WakeupSignal>,
    join_handle: Option<JoinHandle<()>>,
}

impl MpvEventWorker {
    pub fn spawn(
        handle_slot: Arc<Mutex<Option<MpvHandle>>>,
        status_lock: Arc<Mutex<PlaybackStatus>>,
        signal: Arc<WakeupSignal>,
        status_emitter: Option<PlaybackStatusEmitter>,
        fullscreen_emitter: Option<FullscreenToggleEmitter>,
    ) -> std::io::Result<Self> {
        let worker_signal = Arc::clone(&signal);
        let join_handle = thread::Builder::new()
            .name("mpv-event-worker".to_string())
            .spawn(move || {
                let mut last_mpv_fullscreen: Option<String> = None;

                loop {
                    if worker_signal.is_closed() {
                        break;
                    }

                    // Only use a bounded 250ms wake interval while actively playing to update
                    // smooth time-pos; otherwise sleep indefinitely until mpv wakeup or shutdown.
                    let is_playing = status_lock
                        .lock()
                        .map(|s| s.media_state == MediaPlaybackState::Playing)
                        .unwrap_or(false);
                    let wait_dur = if is_playing {
                        Duration::from_millis(250)
                    } else {
                        Duration::from_secs(3600)
                    };
                    worker_signal.wait_timeout(wait_dur);

                    if worker_signal.is_closed() {
                        break;
                    }

                    // Drain all queued events under brief lock without blocking `mpv_wait_event`.
                    let mut drained_events: Vec<(DecodedMpvEvent, Option<String>)> = Vec::new();
                    let mut refreshed_fields: Option<NativeSnapshotFields> = None;
                    let mut fullscreen_toggled = false;
                    let mut saw_shutdown = false;

                    {
                        let Ok(handle_guard) = handle_slot.lock() else {
                            break;
                        };
                        let Some(handle) = handle_guard.as_ref() else {
                            break;
                        };

                        let mut needs_refresh = false;
                        loop {
                            let ev = handle.wait_event_nonblocking();
                            match &ev {
                                DecodedMpvEvent::None => break,
                                DecodedMpvEvent::Shutdown => {
                                    saw_shutdown = true;
                                    drained_events.push((ev, None));
                                    break;
                                }
                                DecodedMpvEvent::EndFile { reason: _, error } => {
                                    let err_str = if *error < 0 {
                                        Some(handle.error_string(*error))
                                    } else {
                                        None
                                    };
                                    drained_events.push((ev, err_str));
                                }
                                DecodedMpvEvent::FileLoaded
                                | DecodedMpvEvent::Seek
                                | DecodedMpvEvent::PlaybackRestart => {
                                    needs_refresh = true;
                                    drained_events.push((ev, None));
                                }
                                DecodedMpvEvent::PropertyChange { reply_userdata } => {
                                    if *reply_userdata == 9 {
                                        let current_fs = handle.get_property_string("fullscreen");
                                        if last_mpv_fullscreen.is_some()
                                            && current_fs != last_mpv_fullscreen
                                        {
                                            fullscreen_toggled = true;
                                        }
                                        last_mpv_fullscreen = current_fs;
                                    } else {
                                        needs_refresh = true;
                                        drained_events.push((ev, None));
                                    }
                                }
                                DecodedMpvEvent::StartFile => {
                                    drained_events.push((ev, None));
                                }
                                DecodedMpvEvent::Other(id) => {
                                    if *id == mpv_event_id::MPV_EVENT_VIDEO_RECONFIG {
                                        needs_refresh = true;
                                    }
                                }
                            }
                        }

                        if needs_refresh || is_playing {
                            let (fields, _) = read_native_snapshot(handle);
                            refreshed_fields = Some(fields);
                        }
                    } // `handle_slot` lock dropped before touching `status_lock` or emitting!

                    let mut emit_snapshot: Option<PlaybackStatus> = None;

                    if !drained_events.is_empty() || refreshed_fields.is_some() {
                        if let Ok(mut status) = status_lock.lock() {
                            let prev_snapshot = status.clone();

                            for (ev, err_msg) in drained_events {
                                match ev {
                                    DecodedMpvEvent::StartFile => {
                                        status.media_state = MediaPlaybackState::Loading;
                                        status.error = None;
                                    }
                                    DecodedMpvEvent::FileLoaded => {
                                        if let Some(fields) = refreshed_fields.take() {
                                            apply_native_fields(&mut status, fields);
                                        }
                                        status.media_state = if status.paused {
                                            MediaPlaybackState::Paused
                                        } else {
                                            MediaPlaybackState::Playing
                                        };
                                    }
                                    DecodedMpvEvent::EndFile { reason, error } => {
                                        if reason == mpv_end_file_reason::MPV_END_FILE_REASON_ERROR {
                                            status.media_state = MediaPlaybackState::Error;
                                            let detail = err_msg.unwrap_or_else(|| {
                                                "unsupported or corrupt media file".to_string()
                                            });
                                            status.error = Some(format!(
                                                "Playback error: {detail} (code {error})"
                                            ));
                                        } else if reason == mpv_end_file_reason::MPV_END_FILE_REASON_EOF {
                                            status.media_state = MediaPlaybackState::Ended;
                                            status.position = status.duration;
                                        } else if (reason == mpv_end_file_reason::MPV_END_FILE_REASON_STOP
                                            || reason == mpv_end_file_reason::MPV_END_FILE_REASON_REDIRECT)
                                            && status.media_state != MediaPlaybackState::Loading
                                        {
                                            status.media_state = MediaPlaybackState::Idle;
                                        }
                                    }
                                    DecodedMpvEvent::Shutdown => {
                                        status.media_state = MediaPlaybackState::Idle;
                                    }
                                    _ => {}
                                }
                            }

                            if let Some(fields) = refreshed_fields {
                                apply_native_fields(&mut status, fields);
                            }

                            if *status != prev_snapshot {
                                emit_snapshot = Some(status.clone());
                            }
                        }
                    }

                    // Emit frontend events with ZERO locks held.
                    if fullscreen_toggled {
                        if let Some(cb) = &fullscreen_emitter {
                            cb();
                        }
                    }
                    if let Some(snapshot) = emit_snapshot {
                        if let Some(cb) = &status_emitter {
                            cb(&snapshot);
                        }
                    }

                    if saw_shutdown {
                        break;
                    }
                }
            })?;

        Ok(Self {
            signal,
            join_handle: Some(join_handle),
        })
    }

    pub fn stop_and_join(&mut self) {
        self.signal.mark_closed();
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MpvEventWorker {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

