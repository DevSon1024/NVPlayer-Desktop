pub mod scanner;
pub mod watcher;

use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::db::service::MediaDatabaseService;
use crate::db::{current_epoch_millis, normalize_media_path, VideoCacheEntry};
use crate::errors::{AppError, AppResult};
use crate::metadata::extractor::perform_extraction;
use crate::metadata::{compute_media_thumbnail_key, ThumbnailMode, ThumbnailStrategy};
use crate::player::ffi::LibmpvLibrary;

pub const SUPPORTED_VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "webm", "avi", "mov", "flv", "ts", "m2ts", "m4v", "wmv", "mpg", "mpeg", "3gp",
    "ogv",
];

pub fn is_supported_video_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            let lower = ext.to_ascii_lowercase();
            SUPPORTED_VIDEO_EXTENSIONS.iter().any(|&e| e == lower)
        })
        .unwrap_or(false)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveVideoEntry {
    pub path: String,
    pub name: String,
    pub extension: String,
    pub parent_dir: String,
    pub root_dir: String,
    pub relative_dir: String,
    pub file_size: u64,
    pub modified_at: i64,
    pub metadata_ready: bool,
    pub duration: Option<f64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub thumbnail_key: Option<String>,
    pub thumbnail_path: Option<String>,
    pub position: Option<f64>,
    pub last_played_at: Option<i64>,
    pub is_watched: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryRootFolder {
    pub id: String,
    pub path: String,
    pub label: String,
    pub added_at: i64,
    pub enabled: bool,
    pub exists_on_disk: bool,
    pub video_count: usize,
    pub total_size: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderPreviewVideo {
    pub path: String,
    pub thumbnail_key: Option<String>,
    pub thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AllFolderEntry {
    pub path: String,
    pub name: String,
    pub parent_path: String,
    pub root_path: String,
    pub relative_path: String,
    pub video_count: usize,
    pub total_size: u64,
    pub total_duration: f64,
    pub latest_modified_at: i64,
    pub preview_videos: Vec<FolderPreviewVideo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerSubfolderEntry {
    pub path: String,
    pub name: String,
    pub root_path: String,
    pub video_count: usize,
    pub subfolder_count: usize,
    pub total_size: u64,
    pub latest_modified_at: i64,
    pub preview_thumbnail_key: Option<String>,
    pub preview_thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerBreadcrumb {
    pub label: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerDirectoryListing {
    pub current_path: Option<String>,
    pub breadcrumbs: Vec<ExplorerBreadcrumb>,
    pub subfolders: Vec<ExplorerSubfolderEntry>,
    pub direct_videos: Vec<LiveVideoEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    pub roots: Vec<LibraryRootFolder>,
    pub videos: Vec<LiveVideoEntry>,
    pub all_folders: Vec<AllFolderEntry>,
    pub scanned_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryMetadataUpdatedEvent {
    pub path: String,
    pub duration: Option<f64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub thumbnail_key: Option<String>,
    pub thumbnail_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFsChangedEvent {
    pub root_path: String,
    pub pruned_cache: usize,
    pub pruned_thumbnails: usize,
    pub timestamp: i64,
}

type LibraryMetaEmitter = Arc<dyn Fn(LibraryMetadataUpdatedEvent) + Send + Sync>;

struct HydrateQueueState {
    queue: VecDeque<String>,
    pending: HashSet<String>,
    shutdown: bool,
}

/// Bounded background worker for lazy on-demand metadata + thumbnail hydration of live library videos.
pub struct LibraryHydrationWorker {
    state: Arc<Mutex<HydrateQueueState>>,
    cv: Arc<Condvar>,
    shutdown_flag: Arc<AtomicBool>,
    emitter: Arc<Mutex<Option<LibraryMetaEmitter>>>,
    handle: Mutex<Option<JoinHandle<()>>>,
}

impl LibraryHydrationWorker {
    pub fn new(
        lib: Option<Arc<LibmpvLibrary>>,
        db: Arc<MediaDatabaseService>,
        thumbnail_dir: PathBuf,
    ) -> AppResult<Self> {
        let state = Arc::new(Mutex::new(HydrateQueueState {
            queue: VecDeque::new(),
            pending: HashSet::new(),
            shutdown: false,
        }));
        let cv = Arc::new(Condvar::new());
        let shutdown_flag = Arc::new(AtomicBool::new(false));
        let emitter: Arc<Mutex<Option<LibraryMetaEmitter>>> = Arc::new(Mutex::new(None));

        let s_clone = Arc::clone(&state);
        let cv_clone = Arc::clone(&cv);
        let lib_clone = lib.clone();
        let db_clone = Arc::clone(&db);
        let thumb_dir_clone = thumbnail_dir.clone();
        let flag_clone = Arc::clone(&shutdown_flag);
        let emit_clone = Arc::clone(&emitter);

        let handle = thread::Builder::new()
            .name("nv-lib-hydrate".to_string())
            .spawn(move || {
                Self::worker_loop(
                    s_clone,
                    cv_clone,
                    lib_clone,
                    db_clone,
                    thumb_dir_clone,
                    flag_clone,
                    emit_clone,
                );
            })
            .map_err(|err| AppError::Internal(format!("Failed to spawn library hydrator: {err}")))?;

        Ok(Self {
            state,
            cv,
            shutdown_flag,
            emitter,
            handle: Mutex::new(Some(handle)),
        })
    }

    pub fn set_emitter(&self, emitter: Option<LibraryMetaEmitter>) {
        if let Ok(mut lock) = self.emitter.lock() {
            *lock = emitter;
        }
    }

    pub fn enqueue_batch(&self, paths: Vec<String>) -> usize {
        if self.shutdown_flag.load(Ordering::Acquire) {
            return 0;
        }
        let mut added = 0usize;
        if let Ok(mut lock) = self.state.lock() {
            for raw in paths.into_iter().take(24) {
                if let Ok(norm) = normalize_media_path(&raw) {
                    let norm_str = norm.to_string_lossy().to_string();
                    let key = norm_str.to_lowercase();
                    if lock.pending.insert(key) {
                        lock.queue.push_back(norm_str);
                        added += 1;
                    }
                }
            }
            if added > 0 {
                self.cv.notify_one();
            }
        }
        added
    }

    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::Release);
        if let Ok(mut lock) = self.state.lock() {
            lock.shutdown = true;
            lock.queue.clear();
            lock.pending.clear();
            self.cv.notify_all();
        }
        if let Ok(mut h_lock) = self.handle.lock() {
            if let Some(handle) = h_lock.take() {
                let _ = handle.join();
            }
        }
    }

    fn worker_loop(
        state: Arc<Mutex<HydrateQueueState>>,
        cv: Arc<Condvar>,
        lib: Option<Arc<LibmpvLibrary>>,
        db: Arc<MediaDatabaseService>,
        thumbnail_dir: PathBuf,
        shutdown_flag: Arc<AtomicBool>,
        emitter: Arc<Mutex<Option<LibraryMetaEmitter>>>,
    ) {
        loop {
            let next_path = {
                let mut lock = match state.lock() {
                    Ok(g) => g,
                    Err(_) => return,
                };
                while lock.queue.is_empty() && !lock.shutdown {
                    lock = match cv.wait(lock) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
                if lock.shutdown || shutdown_flag.load(Ordering::Acquire) {
                    return;
                }
                lock.queue.pop_front()
            };

            let Some(path_str) = next_path else {
                continue;
            };
            let key = path_str.to_lowercase();

            if Path::new(&path_str).is_file() {
                let (file_size, modified_at) = match std::fs::metadata(&path_str) {
                    Ok(m) => {
                        let mtime = m
                            .modified()
                            .ok()
                            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                            .map(|d| d.as_millis() as i64)
                            .unwrap_or(0);
                        (m.len() as i64, mtime)
                    }
                    Err(_) => (0, 0),
                };

                let mode_str = db
                    .get_setting("thumbnailMode")
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "smart".to_string());
                let pos_str = db
                    .get_setting("thumbnailFramePosition")
                    .ok()
                    .flatten()
                    .unwrap_or_else(|| "5".to_string());
                let strategy = ThumbnailStrategy {
                    mode: if mode_str == "frame_position" {
                        ThumbnailMode::FramePosition
                    } else {
                        ThumbnailMode::Smart
                    },
                    position: pos_str.parse::<f64>().unwrap_or(5.0).clamp(0.0, 100.0),
                };

                let cache_key = compute_media_thumbnail_key(
                    &path_str,
                    Some(file_size.max(0) as u64),
                    Some(modified_at),
                    &strategy,
                );
                let expected_thumb = thumbnail_dir.join(format!("{cache_key}.jpg"));

                if let Some(ref lib_arc) = lib {
                    if let Ok(extracted) = perform_extraction(
                        Arc::clone(lib_arc),
                        Path::new(&path_str),
                        &strategy,
                        false,
                    ) {
                        let final_thumb_key = extracted.thumbnail_key.clone().or_else(|| {
                            if expected_thumb.is_file() {
                                Some(cache_key.clone())
                            } else {
                                None
                            }
                        });
                        let final_thumb_path = final_thumb_key.as_ref().and_then(|k| {
                            let p = thumbnail_dir.join(format!("{k}.jpg"));
                            if p.is_file() {
                                Some(p.to_string_lossy().to_string())
                            } else {
                                None
                            }
                        });

                        let cache_entry = VideoCacheEntry {
                            path: path_str.clone(),
                            file_size,
                            modified_at,
                            duration: extracted.duration,
                            width: extracted.video_width.map(|v| v as i64),
                            height: extracted.video_height.map(|v| v as i64),
                            video_codec: extracted.video_codec.clone(),
                            audio_codec: extracted.audio_codec.clone(),
                            fps: extracted.fps,
                            thumbnail_key: final_thumb_key.clone(),
                            thumbnail_path: final_thumb_path.clone(),
                            updated_at: current_epoch_millis(),
                        };

                        let _ = db.upsert_video_cache(&cache_entry);

                        if let Ok(emit_lock) = emitter.lock() {
                            if let Some(ref cb) = *emit_lock {
                                cb(LibraryMetadataUpdatedEvent {
                                    path: path_str.clone(),
                                    duration: cache_entry.duration,
                                    width: cache_entry.width,
                                    height: cache_entry.height,
                                    video_codec: cache_entry.video_codec,
                                    audio_codec: cache_entry.audio_codec,
                                    fps: cache_entry.fps,
                                    thumbnail_key: cache_entry.thumbnail_key,
                                    thumbnail_path: cache_entry.thumbnail_path,
                                });
                            }
                        }
                    }
                }
            }

            if let Ok(mut lock) = state.lock() {
                lock.pending.remove(&key);
            }
        }
    }
}
