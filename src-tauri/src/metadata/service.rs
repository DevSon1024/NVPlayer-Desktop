use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::db::service::MediaDatabaseService;
use crate::db::{MediaRecord, UpdateMediaMetadataInput};
use crate::errors::{AppError, AppResult};
use crate::player::ffi::LibmpvLibrary;
use crate::services::ManagedService;

use super::extractor::perform_extraction;
use super::jpeg::inspect_jpeg_file;
use super::{
    compute_media_thumbnail_key, resolve_thumbnail_dir, ExtractedMetadata,
    ThumbnailGenerationStatus, ThumbnailMode, ThumbnailStrategy,
};

type StatusEmitter = Arc<dyn Fn(ThumbnailGenerationStatus) + Send + Sync>;
type MetadataUpdateEmitter = Arc<dyn Fn(MediaRecord) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct QueuedJob {
    pub file_path: PathBuf,
    pub media_id: Option<String>,
    pub force: bool,
    pub priority: u32,
    pub strategy: ThumbnailStrategy,
    pub cache_key: String,
    pub job_id: u64,
}

struct WaiterInner {
    done: bool,
    result: Option<ExtractedMetadata>,
}

type Waiter = (Mutex<WaiterInner>, Condvar);

struct SharedQueueState {
    queue: Vec<QueuedJob>,
    waiters: HashMap<String, Vec<Arc<Waiter>>>,
    active_jobs: HashSet<String>,
    next_job_id: u64,
    shutdown: bool,
}

pub struct MetadataService {
    lib: Option<Arc<LibmpvLibrary>>,
    db: Arc<MediaDatabaseService>,
    thumbnail_dir: PathBuf,
    shared_state: Arc<Mutex<SharedQueueState>>,
    condvar: Arc<Condvar>,
    worker_handles: Mutex<Vec<JoinHandle<()>>>,
    shutdown_flag: Arc<AtomicBool>,
    status_emitter: Arc<Mutex<Option<StatusEmitter>>>,
    update_emitter: Arc<Mutex<Option<MetadataUpdateEmitter>>>,
}

impl MetadataService {
    pub fn new(
        lib: Option<Arc<LibmpvLibrary>>,
        db: Arc<MediaDatabaseService>,
        thumbnail_dir_override: Option<PathBuf>,
        concurrency: usize,
    ) -> AppResult<Self> {
        let thumbnail_dir = match thumbnail_dir_override {
            Some(dir) => {
                if !dir.exists() {
                    fs::create_dir_all(&dir).map_err(|e| {
                        AppError::Internal(format!("Failed to create thumbnail dir: {e}"))
                    })?;
                }
                dir
            }
            None => resolve_thumbnail_dir()?,
        };

        let shared_state = Arc::new(Mutex::new(SharedQueueState {
            queue: Vec::new(),
            waiters: HashMap::new(),
            active_jobs: HashSet::new(),
            next_job_id: 1,
            shutdown: false,
        }));
        let condvar = Arc::new(Condvar::new());
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        let bounded_concurrency = concurrency.clamp(1, 4);
        let mut worker_handles = Vec::with_capacity(bounded_concurrency);

        for _ in 0..bounded_concurrency {
            let shared_clone = Arc::clone(&shared_state);
            let cv_clone = Arc::clone(&condvar);
            let lib_clone = lib.clone();
            let db_clone = Arc::clone(&db);
            let shutdown_clone = Arc::clone(&shutdown_flag);

            let handle = thread::Builder::new()
                .name("nv-meta-worker".to_string())
                .spawn(move || {
                    Self::worker_loop(shared_clone, cv_clone, lib_clone, db_clone, shutdown_clone);
                })
                .map_err(|err| {
                    AppError::Internal(format!("Failed to spawn metadata worker thread: {err}"))
                })?;

            worker_handles.push(handle);
        }

        Ok(Self {
            lib,
            db,
            thumbnail_dir,
            shared_state,
            condvar,
            worker_handles: Mutex::new(worker_handles),
            shutdown_flag,
            status_emitter: Arc::new(Mutex::new(None)),
            update_emitter: Arc::new(Mutex::new(None)),
        })
    }

    pub fn set_emitters(
        &self,
        status_emitter: Option<StatusEmitter>,
        update_emitter: Option<MetadataUpdateEmitter>,
    ) {
        if let Ok(mut lock) = self.status_emitter.lock() {
            *lock = status_emitter;
        }
        if let Ok(mut lock) = self.update_emitter.lock() {
            *lock = update_emitter;
        }
    }

    pub fn lib(&self) -> Option<&Arc<LibmpvLibrary>> {
        self.lib.as_ref()
    }

    pub fn get_thumbnail_dir(&self) -> &Path {
        &self.thumbnail_dir
    }

    pub fn get_thumbnail_path(&self, thumbnail_key: &str) -> Option<PathBuf> {
        if !crate::metadata::is_valid_thumbnail_key(thumbnail_key) {
            return None;
        }
        let candidate = self
            .thumbnail_dir
            .join(format!("{}.jpg", thumbnail_key.to_ascii_lowercase()));
        if candidate.is_file() {
            Some(candidate)
        } else {
            None
        }
    }

    pub fn get_status(&self) -> ThumbnailGenerationStatus {
        if let Ok(state) = self.shared_state.lock() {
            let pending_count = state.queue.len() + state.active_jobs.len();
            ThumbnailGenerationStatus {
                is_generating: pending_count > 0,
                pending_count,
            }
        } else {
            ThumbnailGenerationStatus::default()
        }
    }

    fn notify_status_change(&self) {
        let status = self.get_status();
        if let Ok(lock) = self.status_emitter.lock() {
            if let Some(ref emitter) = *lock {
                emitter(status);
            }
        }
    }

    pub fn get_thumbnail_strategy(&self) -> ThumbnailStrategy {
        let mode_str = self
            .db
            .get_setting("thumbnailMode")
            .ok()
            .flatten()
            .unwrap_or_else(|| "smart".to_string());
        let mode = if mode_str == "frame_position" {
            ThumbnailMode::FramePosition
        } else {
            ThumbnailMode::Smart
        };

        let pos_str = self
            .db
            .get_setting("thumbnailFramePosition")
            .ok()
            .flatten()
            .unwrap_or_else(|| "5".to_string());
        let position = pos_str.parse::<f64>().unwrap_or(5.0).clamp(0.0, 100.0);

        ThumbnailStrategy { mode, position }
    }

    pub fn extract_for_media(
        &self,
        media_id: &str,
        force: bool,
        priority: u32,
    ) -> AppResult<Option<MediaRecord>> {
        if self.shutdown_flag.load(Ordering::Acquire) {
            return Err(AppError::ShuttingDown(
                "MetadataService is shutting down".to_string(),
            ));
        }

        let media = self
            .db
            .get_media_by_id(media_id)?
            .ok_or_else(|| AppError::InvalidInput(format!("Media ID {media_id} not found")))?;

        if crate::app::paths::is_network_url(&media.file_path) {
            return Ok(Some(media));
        }

        let file_path = PathBuf::from(&media.file_path);
        if !file_path.is_file() {
            return Ok(Some(media));
        }

        let strategy = self.get_thumbnail_strategy();
        let file_meta = fs::metadata(&file_path).ok();
        let file_size = file_meta.as_ref().map(|m| m.len());
        let last_modified = file_meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64);

        let cache_key =
            compute_media_thumbnail_key(&media.file_path, file_size, last_modified, &strategy);

        let has_complete_metadata =
            media.duration.is_some() && media.video_width.is_some() && media.video_codec.is_some();

        let thumb_path = self.thumbnail_dir.join(format!("{cache_key}.jpg"));

        // Fast-path cache hit: metadata is populated and valid thumbnail already on disk
        if !force && has_complete_metadata && media.thumbnail_key.as_deref() == Some(&cache_key) {
            let insp = inspect_jpeg_file(&thumb_path);
            if insp.valid && (!insp.is_black || media.duration.unwrap_or(0.0) <= 10.0) {
                return Ok(Some(media));
            }
        }

        let waiter = self.enqueue_job(
            file_path,
            Some(media_id.to_string()),
            force,
            priority,
            strategy,
            cache_key,
        )?;

        // Synchronously wait on this specific job's outcome without busy polling
        let (lock, cvar) = &*waiter;
        let mut waiter_guard = lock.lock().unwrap();
        while !waiter_guard.done {
            waiter_guard = cvar.wait(waiter_guard).unwrap();
        }

        let result = waiter_guard.result.clone();
        drop(waiter_guard);

        if let Some(extracted) = result {
            self.db.update_media_metadata(
                media_id,
                UpdateMediaMetadataInput {
                    duration: extracted.duration,
                    video_width: extracted.video_width.map(|w| w as i64),
                    video_height: extracted.video_height.map(|h| h as i64),
                    video_codec: extracted.video_codec,
                    audio_codec: extracted.audio_codec,
                    fps: extracted.fps,
                    thumbnail_key: extracted.thumbnail_key,
                },
            )?;

            if let Some(updated) = self.db.get_media_by_id(media_id)? {
                if let Ok(lock) = self.update_emitter.lock() {
                    if let Some(ref emitter) = *lock {
                        emitter(updated.clone());
                    }
                }
                return Ok(Some(updated));
            }
        }

        self.db.get_media_by_id(media_id)
    }

    pub fn refresh_all(&self, force: bool) -> AppResult<usize> {
        if self.shutdown_flag.load(Ordering::Acquire) {
            return Err(AppError::ShuttingDown(
                "MetadataService is shutting down".to_string(),
            ));
        }

        let library = self.db.get_all_media()?;
        let strategy = self.get_thumbnail_strategy();
        let mut enqueued = 0;

        for item in library {
            if item.is_missing {
                continue;
            }
            if crate::app::paths::is_network_url(&item.file_path) {
                continue;
            }
            let path = PathBuf::from(&item.file_path);
            if !path.is_file() {
                continue;
            }

            let file_meta = fs::metadata(&path).ok();
            let file_size = file_meta.as_ref().map(|m| m.len());
            let last_modified = file_meta
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_millis() as i64);

            let cache_key =
                compute_media_thumbnail_key(&item.file_path, file_size, last_modified, &strategy);

            let thumb_path = self.thumbnail_dir.join(format!("{cache_key}.jpg"));
            if !force && item.thumbnail_key.as_deref() == Some(&cache_key) && thumb_path.is_file() {
                let insp = inspect_jpeg_file(&thumb_path);
                if insp.valid && !insp.is_black {
                    continue;
                }
            }

            let _ = self.enqueue_job(
                path,
                Some(item.id),
                force,
                2, // Priority 2 for background batch scanning
                strategy.clone(),
                cache_key,
            );
            enqueued += 1;
        }

        Ok(enqueued)
    }

    fn enqueue_job(
        &self,
        file_path: PathBuf,
        media_id: Option<String>,
        force: bool,
        priority: u32,
        strategy: ThumbnailStrategy,
        cache_key: String,
    ) -> AppResult<Arc<Waiter>> {
        let waiter = Arc::new((
            Mutex::new(WaiterInner {
                done: false,
                result: None,
            }),
            Condvar::new(),
        ));

        let dedup_key = format!("{}:{}", file_path.to_string_lossy(), cache_key);

        let mut state = self.shared_state.lock().unwrap();
        if state.shutdown {
            return Err(AppError::AlreadyShutdown(
                "Service is shut down".to_string(),
            ));
        }

        // Attach waiter to existing or new dedup key
        state
            .waiters
            .entry(dedup_key.clone())
            .or_default()
            .push(Arc::clone(&waiter));

        // 1. In-flight deduplication: already running on worker
        if state.active_jobs.contains(&dedup_key) && !force {
            drop(state);
            self.notify_status_change();
            return Ok(waiter);
        }

        // 2. Pending queue coalescing & prioritization
        if let Some(pos) = state
            .queue
            .iter()
            .position(|j| j.file_path == file_path && j.cache_key == cache_key)
        {
            if priority < state.queue[pos].priority {
                state.queue[pos].priority = priority;
                state.queue.sort_by_key(|j| j.priority);
            }
            drop(state);
            self.notify_status_change();
            return Ok(waiter);
        }

        // 3. Insert new job ordered by priority (1 = high, 2 = batch)
        let job = QueuedJob {
            file_path,
            media_id,
            force,
            priority,
            strategy,
            cache_key,
            job_id: state.next_job_id,
        };
        state.next_job_id += 1;
        state.queue.push(job);
        state.queue.sort_by_key(|j| j.priority);

        drop(state);
        self.condvar.notify_one();
        self.notify_status_change();

        Ok(waiter)
    }

    fn worker_loop(
        shared_state: Arc<Mutex<SharedQueueState>>,
        condvar: Arc<Condvar>,
        lib: Option<Arc<LibmpvLibrary>>,
        db: Arc<MediaDatabaseService>,
        shutdown: Arc<AtomicBool>,
    ) {
        while !shutdown.load(Ordering::Acquire) {
            let job = {
                let mut state = shared_state.lock().unwrap();
                while state.queue.is_empty() && !state.shutdown {
                    state = condvar.wait(state).unwrap();
                }

                if state.shutdown {
                    break;
                }

                if let Some(job) = state.queue.pop() {
                    let dedup_key =
                        format!("{}:{}", job.file_path.to_string_lossy(), job.cache_key);
                    state.active_jobs.insert(dedup_key);
                    Some(job)
                } else {
                    None
                }
            };

            let Some(job) = job else { continue };

            let dedup_key = format!("{}:{}", job.file_path.to_string_lossy(), job.cache_key);

            let extracted = if let Some(ref mpv_lib) = lib {
                perform_extraction(
                    Arc::clone(mpv_lib),
                    &job.file_path,
                    &job.strategy,
                    job.force,
                )
                .ok()
            } else {
                // In headless/mock environments without libmpv-2.dll
                None
            };

            if let Some(ref ext) = extracted {
                if let Some(ref id) = job.media_id {
                    let _ = db.update_media_metadata(
                        id,
                        UpdateMediaMetadataInput {
                            duration: ext.duration,
                            video_width: ext.video_width.map(|w| w as i64),
                            video_height: ext.video_height.map(|h| h as i64),
                            video_codec: ext.video_codec.clone(),
                            audio_codec: ext.audio_codec.clone(),
                            fps: ext.fps,
                            thumbnail_key: ext.thumbnail_key.clone(),
                        },
                    );
                }
            }

            // Notify all waiters attached to this dedup key
            {
                let mut state = shared_state.lock().unwrap();
                state.active_jobs.remove(&dedup_key);
                if let Some(waiters) = state.waiters.remove(&dedup_key) {
                    for w in waiters {
                        let (lock, cvar) = &*w;
                        if let Ok(mut guard) = lock.lock() {
                            guard.done = true;
                            guard.result = extracted.clone();
                            cvar.notify_all();
                        }
                    }
                }
            }
        }
    }

    pub fn cleanup_orphaned_thumbnails(&self) -> AppResult<usize> {
        let active_keys: HashSet<String> = self
            .db
            .get_all_media()?
            .into_iter()
            .filter_map(|m| m.thumbnail_key)
            .collect();

        if !self.thumbnail_dir.is_dir() {
            return Ok(0);
        }

        let mut removed_count = 0;
        let entries = fs::read_dir(&self.thumbnail_dir)
            .map_err(|err| AppError::Internal(format!("Failed to read thumbnail dir: {err}")))?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("jpg"))
                .unwrap_or(false)
            {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    if !active_keys.contains(stem) && fs::remove_file(&path).is_ok() {
                        removed_count += 1;
                    }
                }
            }
        }

        Ok(removed_count)
    }

    pub fn clear_all_thumbnails(&self) -> AppResult<usize> {
        let mut cleared_count = 0;
        if self.thumbnail_dir.is_dir() {
            if let Ok(entries) = fs::read_dir(&self.thumbnail_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    if path
                        .extension()
                        .and_then(|e| e.to_str())
                        .map(|e| e.eq_ignore_ascii_case("jpg"))
                        .unwrap_or(false)
                        && fs::remove_file(&path).is_ok()
                    {
                        cleared_count += 1;
                    }
                }
            }
        }

        self.db.clear_all_thumbnail_keys()?;
        Ok(cleared_count)
    }

    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::Release);
        {
            let mut state = self.shared_state.lock().unwrap();
            state.shutdown = true;
            state.queue.clear();
            // Wake and release all pending waiters with None
            for (_, waiters) in state.waiters.drain() {
                for w in waiters {
                    let (lock, cvar) = &*w;
                    if let Ok(mut guard) = lock.lock() {
                        guard.done = true;
                        guard.result = None;
                        cvar.notify_all();
                    }
                }
            }
        }
        self.condvar.notify_all();

        // Join workers
        if let Ok(mut handles) = self.worker_handles.lock() {
            for h in handles.drain(..) {
                let _ = h.join();
            }
        }
        self.notify_status_change();
    }
}

impl ManagedService for MetadataService {
    fn name(&self) -> &'static str {
        "metadata"
    }

    fn initialize(&self) -> AppResult<()> {
        if !self.thumbnail_dir.exists() {
            fs::create_dir_all(&self.thumbnail_dir)
                .map_err(|e| AppError::Internal(format!("Failed to create thumbnail dir: {e}")))?;
        }
        self.shutdown_flag.store(false, Ordering::Release);
        Ok(())
    }

    fn shutdown(&self) -> AppResult<()> {
        self.shutdown();
        Ok(())
    }

    fn is_active(&self) -> bool {
        !self.shutdown_flag.load(Ordering::Acquire)
    }
}

impl Drop for MetadataService {
    fn drop(&mut self) {
        self.shutdown();
    }
}
