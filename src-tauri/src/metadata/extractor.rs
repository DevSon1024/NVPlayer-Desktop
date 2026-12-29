use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::errors::{AppError, AppResult};
use crate::player::ffi::{DecodedMpvEvent, LibmpvLibrary, MpvHandle};

use super::jpeg::inspect_jpeg_file;
use super::{
    compute_media_thumbnail_key, is_image_codec_name, resolve_thumbnail_dir, ExtractedMetadata,
    ThumbnailMode, ThumbnailStrategy,
};

/// Executes an offscreen libmpv instance in a temporary sandbox directory to extract
/// media properties (duration, codecs, dimensions, fps) and generate a crisp JPEG thumbnail
/// without loading the complete video file into RAM.
pub fn perform_extraction(
    lib: Arc<LibmpvLibrary>,
    file_path: &Path,
    strategy: &ThumbnailStrategy,
    force: bool,
) -> AppResult<ExtractedMetadata> {
    if !file_path.is_file() {
        return Err(AppError::InvalidInput(format!(
            "Media file not found at {}",
            file_path.display()
        )));
    }

    let file_metadata = fs::metadata(file_path)
        .map_err(|err| AppError::Internal(format!("Failed to stat media file: {err}")))?;

    let file_size = Some(file_metadata.len());
    let last_modified = file_metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);

    let path_str = file_path.to_string_lossy();
    let cache_key = compute_media_thumbnail_key(&path_str, file_size, last_modified, strategy);
    let thumb_dir = resolve_thumbnail_dir()?;
    let final_thumb_path = thumb_dir.join(format!("{cache_key}.jpg"));

    let has_valid_cached_thumb = !force
        && final_thumb_path.is_file()
        && {
            let inspect = inspect_jpeg_file(&final_thumb_path);
            inspect.valid && !inspect.is_black
        };

    // Set up unique isolated temporary output directory for offscreen image frames
    let temp_guid = uuid::Uuid::new_v4().to_string();
    let temp_dir = std::env::temp_dir().join(format!("nv-meta-{temp_guid}"));
    fs::create_dir_all(&temp_dir).map_err(|err| {
        AppError::Internal(format!("Failed to create temporary metadata dir: {err}"))
    })?;

    let extraction_result = run_offscreen_mpv_extraction(
        lib,
        file_path,
        &temp_dir,
        &final_thumb_path,
        strategy,
        &cache_key,
        file_size,
        last_modified,
        has_valid_cached_thumb,
    );

    // Guaranteed temp directory cleanup
    let _ = fs::remove_dir_all(&temp_dir);

    extraction_result
}

#[allow(clippy::too_many_arguments)]
fn run_offscreen_mpv_extraction(
    lib: Arc<LibmpvLibrary>,
    file_path: &Path,
    temp_dir: &Path,
    final_thumb_path: &Path,
    strategy: &ThumbnailStrategy,
    cache_key: &str,
    file_size: Option<u64>,
    last_modified: Option<i64>,
    skip_thumbnail_generation: bool,
) -> AppResult<ExtractedMetadata> {
    let handle = MpvHandle::create(lib)?;

    let temp_dir_str = temp_dir.to_string_lossy();
    handle.set_property_string("vo", "image")?;
    handle.set_property_string("vo-image-outdir", &temp_dir_str)?;
    handle.set_property_string("vo-image-format", "jpeg")?;
    handle.set_property_string("vo-image-jpeg-quality", "85")?;
    handle.set_property_string("ao", "null")?;
    handle.set_property_string("pause", "yes")?;
    handle.set_property_string("audio", "no")?;
    handle.set_property_string("sub", "no")?;
    handle.set_property_string("hwdec", "no")?;
    handle.set_property_string("demuxer-max-bytes", "10485760")?;

    handle.initialize()?;

    let file_path_str = file_path.to_string_lossy();
    handle.command(&["loadfile", &file_path_str, "replace"])?;

    // Drain initial events waiting for file to load or duration to become available
    let start_wait = Instant::now();
    let mut file_loaded = false;
    while start_wait.elapsed() < Duration::from_millis(1500) {
        let ev = handle.wait_event_nonblocking();
        if matches!(ev, DecodedMpvEvent::FileLoaded) {
            file_loaded = true;
            break;
        }
        if handle.get_property_f64("duration").is_some() {
            file_loaded = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
    }

    if !file_loaded {
        // Drain any end-file error if load immediately failed
        let ev = handle.wait_event_nonblocking();
        if let DecodedMpvEvent::EndFile { error, .. } = ev {
            if error != 0 {
                return Err(AppError::Internal(format!(
                    "libmpv failed to load file: error code {error}"
                )));
            }
        }
    }

    let duration = handle.get_property_f64("duration");
    let dur_sec = duration.unwrap_or(0.0);

    // Track detection: separate embedded album art / image tracks from the real video track
    let mut album_art_track_id: Option<String> = None;
    let mut main_video_track_id: Option<String> = None;
    let mut main_track_codec: Option<String> = None;
    let mut main_track_w: Option<u32> = None;
    let mut main_track_h: Option<u32> = None;
    let mut main_track_fps: Option<f64> = None;

    if let Some(count_str) = handle.get_property_string("track-list/count") {
        if let Ok(count) = count_str.parse::<usize>() {
            for i in 0..count {
                let track_type = handle.get_property_string(&format!("track-list/{i}/type"));
                let track_id = handle.get_property_string(&format!("track-list/{i}/id"));
                let art = handle.get_property_string(&format!("track-list/{i}/albumart"));
                let img = handle.get_property_string(&format!("track-list/{i}/image"));
                let codec = handle.get_property_string(&format!("track-list/{i}/codec"));

                if track_type.as_deref() == Some("video") {
                    let is_image_codec = codec
                        .as_deref()
                        .map(is_image_codec_name)
                        .unwrap_or(false);
                    let is_art =
                        art.as_deref() == Some("yes") || img.as_deref() == Some("yes") || is_image_codec;

                    if is_art && album_art_track_id.is_none() {
                        album_art_track_id = track_id;
                    } else if !is_art && main_video_track_id.is_none() {
                        main_video_track_id = track_id;
                        main_track_codec = codec;
                        main_track_w = handle
                            .get_property_string(&format!("track-list/{i}/demux-w"))
                            .and_then(|s| s.parse::<u32>().ok())
                            .filter(|&v| v > 0);
                        main_track_h = handle
                            .get_property_string(&format!("track-list/{i}/demux-h"))
                            .and_then(|s| s.parse::<u32>().ok())
                            .filter(|&v| v > 0);
                        main_track_fps = handle
                            .get_property_f64(&format!("track-list/{i}/demux-fps"))
                            .filter(|v| v.is_finite() && *v > 0.0);
                    }
                }
            }
        }
    }

    let mut chosen_candidate: Option<PathBuf> = None;
    let mut switched_to_art = false;

    // 1. Check embedded album artwork if requested / smart
    if !skip_thumbnail_generation
        && matches!(
            strategy.mode,
            ThumbnailMode::Smart | ThumbnailMode::Embedded
        )
    {
        if let Some(ref art_id) = album_art_track_id {
            let _ = handle.set_property_string("vid", art_id);
            switched_to_art = true;
            let art_wait = Instant::now();
            while art_wait.elapsed() < Duration::from_millis(500) {
                let _ = handle.wait_event_nonblocking();
                if let Ok(entries) = fs::read_dir(temp_dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path
                            .extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.eq_ignore_ascii_case("jpg"))
                            .unwrap_or(false)
                        {
                            let inspect = inspect_jpeg_file(&path);
                            if inspect.valid && !inspect.is_black {
                                chosen_candidate = Some(path);
                                break;
                            }
                        }
                    }
                }
                if chosen_candidate.is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    // 2. Extract video frame if no embedded artwork selected
    if !skip_thumbnail_generation && chosen_candidate.is_none() {
        if let Some(ref vid) = main_video_track_id {
            let _ = handle.set_property_string("vid", vid);
            switched_to_art = false;
        }

        let target_pct = match strategy.mode {
            ThumbnailMode::FramePosition => strategy.position.clamp(0.0, 100.0).round() as u32,
            _ => 5,
        };

        let extract_frame_at = |pct: u32| -> Option<PathBuf> {
            let before_files: std::collections::HashSet<PathBuf> = fs::read_dir(temp_dir)
                .ok()
                .into_iter()
                .flat_map(|rd| rd.flatten().map(|e| e.path()))
                .collect();

            if pct > 0 {
                let _ = handle.command(&["seek", &pct.to_string(), "absolute-percent"]);
                let seek_wait = Instant::now();
                while seek_wait.elapsed() < Duration::from_millis(500) {
                    let ev = handle.wait_event_nonblocking();
                    if matches!(ev, DecodedMpvEvent::PlaybackRestart) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                }
            }

            let _ = handle.command(&["frame-step"]);
            let step_wait = Instant::now();
            while step_wait.elapsed() < Duration::from_millis(600) {
                let _ = handle.wait_event_nonblocking();
                if let Ok(entries) = fs::read_dir(temp_dir) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if !before_files.contains(&p)
                            && p.extension()
                                .and_then(|e| e.to_str())
                                .map(|e| e.eq_ignore_ascii_case("jpg"))
                                .unwrap_or(false)
                        {
                            return Some(p);
                        }
                    }
                }
                std::thread::sleep(Duration::from_millis(15));
            }

            // Fallback: newest jpg in temp dir
            let mut all_files: Vec<PathBuf> = fs::read_dir(temp_dir)
                .ok()
                .into_iter()
                .flat_map(|rd| rd.flatten().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("jpg"))
                        .unwrap_or(false)
                })
                .collect();
            all_files.sort();
            all_files.pop()
        };

        let initial_frame = extract_frame_at(target_pct);
        if let Some(first) = initial_frame {
            let insp = inspect_jpeg_file(&first);
            if insp.valid && !insp.is_black {
                chosen_candidate = Some(first);
            } else if insp.valid && insp.is_black {
                // If initial opening frame is blank/black and video is long enough, step forward
                if target_pct <= 5 && dur_sec > 10.0 {
                    if let Some(f2) = extract_frame_at(10) {
                        let insp2 = inspect_jpeg_file(&f2);
                        if insp2.valid && !insp2.is_black {
                            chosen_candidate = Some(f2);
                        } else if dur_sec > 30.0 {
                            if let Some(f3) = extract_frame_at(15) {
                                let insp3 = inspect_jpeg_file(&f3);
                                chosen_candidate = if insp3.valid && !insp3.is_black {
                                    Some(f3)
                                } else {
                                    Some(f2)
                                };
                            } else {
                                chosen_candidate = Some(f2);
                            }
                        } else {
                            chosen_candidate = Some(f2);
                        }
                    } else {
                        chosen_candidate = Some(first);
                    }
                } else if dur_sec > 30.0 {
                    let next_pct = (target_pct + 10).min(95);
                    if let Some(alt) = extract_frame_at(next_pct) {
                        let insp_alt = inspect_jpeg_file(&alt);
                        chosen_candidate = if insp_alt.valid && !insp_alt.is_black {
                            Some(alt)
                        } else {
                            Some(first)
                        };
                    } else {
                        chosen_candidate = Some(first);
                    }
                } else {
                    chosen_candidate = Some(first);
                }
            }
        }
    }

    // Atomically validate and place final thumbnail
    let mut thumbnail_key = if skip_thumbnail_generation {
        Some(cache_key.to_string())
    } else {
        None
    };
    if let Some(ref candidate) = chosen_candidate {
        let final_insp = inspect_jpeg_file(candidate);
        if final_insp.valid
            && fs::copy(candidate, final_thumb_path).is_ok()
            && final_thumb_path.is_file()
        {
            thumbnail_key = Some(cache_key.to_string());
        }
    }

    // Restore main video track before reading video metadata if we switched to embedded art
    if switched_to_art {
        if let Some(ref vid) = main_video_track_id {
            let _ = handle.set_property_string("vid", vid);
            let restore_wait = Instant::now();
            while restore_wait.elapsed() < Duration::from_millis(200) {
                let _ = handle.wait_event_nonblocking();
                if let Some(c) = handle.get_property_string("video-codec") {
                    if !is_image_codec_name(&c) {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(15));
            }
        }
    }

    // Read media properties, preferring real main video track metadata over albumart
    let w_str = handle
        .get_property_string("dwidth")
        .or_else(|| handle.get_property_string("video-params/w"));
    let h_str = handle
        .get_property_string("dheight")
        .or_else(|| handle.get_property_string("video-params/h"));
    let prop_video_codec = handle.get_property_string("video-codec");
    let audio_codec = handle.get_property_string("audio-codec");
    let prop_fps = handle.get_property_f64("container-fps");

    let prop_is_image = prop_video_codec
        .as_deref()
        .map(is_image_codec_name)
        .unwrap_or(false);

    let video_codec = if prop_is_image && main_track_codec.is_some() {
        main_track_codec
    } else if prop_is_image {
        None
    } else {
        prop_video_codec.or(main_track_codec)
    };

    let video_width = if prop_is_image {
        main_track_w
    } else {
        w_str
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&v| v > 0)
            .or(main_track_w)
    };

    let video_height = if prop_is_image {
        main_track_h
    } else {
        h_str
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&v| v > 0)
            .or(main_track_h)
    };

    let fps = prop_fps.filter(|v| v.is_finite() && *v > 0.0).or(main_track_fps);

    if thumbnail_key.is_none()
        && duration.is_none()
        && video_width.is_none()
        && video_codec.is_none()
    {
        return Err(AppError::Internal(
            "Extraction yielded no metadata or thumbnail for media".to_string(),
        ));
    }

    Ok(ExtractedMetadata {
        duration,
        video_width,
        video_height,
        video_codec,
        audio_codec,
        fps,
        thumbnail_key,
        file_size,
        last_modified,
    })
}
