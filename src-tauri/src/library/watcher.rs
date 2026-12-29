use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::db::service::MediaDatabaseService;
use crate::db::{current_epoch_millis, LibraryFolderRecord};
use crate::errors::{AppError, AppResult};
use crate::library::LibraryFsChangedEvent;
use crate::services::ManagedService;

type FsChangedEmitter = Arc<dyn Fn(LibraryFsChangedEvent) + Send + Sync>;

struct ActiveWatcherHandle {
    stop_flag: Arc<AtomicBool>,
    #[cfg(windows)]
    stop_event_raw: isize,
    thread: Option<JoinHandle<()>>,
}

impl ActiveWatcherHandle {
    fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::Release);
        #[cfg(windows)]
        if self.stop_event_raw != 0 {
            unsafe {
                windows_sys::Win32::System::Threading::SetEvent(self.stop_event_raw as _);
            }
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub struct LibraryWatcherService {
    active: AtomicBool,
    db: Arc<MediaDatabaseService>,
    thumbnail_dir: std::path::PathBuf,
    emitter: Arc<Mutex<Option<FsChangedEmitter>>>,
    watchers: Mutex<Vec<ActiveWatcherHandle>>,
}

impl LibraryWatcherService {
    pub fn new(db: Arc<MediaDatabaseService>, thumbnail_dir: std::path::PathBuf) -> Self {
        Self {
            active: AtomicBool::new(false),
            db,
            thumbnail_dir,
            emitter: Arc::new(Mutex::new(None)),
            watchers: Mutex::new(Vec::new()),
        }
    }

    pub fn set_emitter(&self, emitter: Option<FsChangedEmitter>) {
        if let Ok(mut lock) = self.emitter.lock() {
            *lock = emitter;
        }
    }

    pub fn sync_roots(&self, roots: &[LibraryFolderRecord]) -> AppResult<()> {
        if !self.active.load(Ordering::Acquire) {
            return Ok(());
        }
        self.stop_all_watchers();

        let mut handles = Vec::new();
        for root in roots {
            if !root.enabled || !Path::new(&root.path).is_dir() {
                continue;
            }
            if let Ok(handle) = self.spawn_root_watcher(&root.path) {
                handles.push(handle);
            }
        }

        if let Ok(mut lock) = self.watchers.lock() {
            *lock = handles;
        }
        Ok(())
    }

    fn stop_all_watchers(&self) {
        if let Ok(mut lock) = self.watchers.lock() {
            for mut w in lock.drain(..) {
                w.stop();
            }
        }
    }

    #[cfg(windows)]
    fn spawn_root_watcher(&self, root_path: &str) -> AppResult<ActiveWatcherHandle> {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
        use windows_sys::Win32::Storage::FileSystem::{
            CreateFileW, ReadDirectoryChangesW, FILE_ACTION_ADDED, FILE_ACTION_MODIFIED,
            FILE_ACTION_REMOVED, FILE_ACTION_RENAMED_NEW_NAME, FILE_ACTION_RENAMED_OLD_NAME,
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
            FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_SIZE,
            FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
            OPEN_EXISTING,
        };
        use windows_sys::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects, INFINITE};
        use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
        if stop_event.is_null() {
            return Err(AppError::Internal(
                "Failed to create watcher stop event".to_string(),
            ));
        }

        let stop_event_raw = stop_event as isize;
        let stop_flag_clone = Arc::clone(&stop_flag);
        let root_owned = root_path.to_string();
        let db_clone = Arc::clone(&self.db);
        let thumb_dir = self.thumbnail_dir.clone();
        let emitter_clone = Arc::clone(&self.emitter);

        let thread = thread::Builder::new()
            .name("nv-lib-watcher".to_string())
            .spawn(move || {
                let wide_path: Vec<u16> = OsStr::new(&root_owned)
                    .encode_wide()
                    .chain(Some(0))
                    .collect();

                let dir_handle = unsafe {
                    CreateFileW(
                        wide_path.as_ptr(),
                        FILE_LIST_DIRECTORY,
                        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                        std::ptr::null_mut(),
                    )
                };

                if dir_handle == INVALID_HANDLE_VALUE || dir_handle.is_null() {
                    unsafe { CloseHandle(stop_event_raw as _) };
                    return;
                }

                let io_event = unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) };
                if io_event.is_null() {
                    unsafe {
                        CloseHandle(dir_handle);
                        CloseHandle(stop_event_raw as _);
                    }
                    return;
                }

                let mut buffer = vec![0u8; 32 * 1024];
                let notify_filter = FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_SIZE;

                let mut pending_emit_since: Option<Instant> = None;

                while !stop_flag_clone.load(Ordering::Acquire) {
                    let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
                    overlapped.hEvent = io_event;

                    let ok = unsafe {
                        ReadDirectoryChangesW(
                            dir_handle,
                            buffer.as_mut_ptr() as *mut _,
                            buffer.len() as u32,
                            1,
                            notify_filter,
                            std::ptr::null_mut(),
                            &mut overlapped,
                            None,
                        )
                    };

                    if ok == 0 {
                        break;
                    }

                    let wait_ms = if pending_emit_since.is_some() { 150 } else { INFINITE };
                    let handles = [stop_event_raw as _, io_event];
                    let wait_res = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, wait_ms) };

                    if wait_res == WAIT_OBJECT_0 || stop_flag_clone.load(Ordering::Acquire) {
                        unsafe { CancelIoEx(dir_handle, &overlapped) };
                        break;
                    }

                    if wait_res == WAIT_OBJECT_0 + 1 {
                        let mut bytes_transferred: u32 = 0;
                        let got = unsafe {
                            GetOverlappedResult(dir_handle, &overlapped, &mut bytes_transferred, 0)
                        };
                        if got != 0 && bytes_transferred > 0 {
                            let mut has_relevant_change = false;
                            let mut offset = 0usize;
                            while offset + std::mem::size_of::<FILE_NOTIFY_INFORMATION>()
                                <= bytes_transferred as usize
                            {
                                let info = unsafe {
                                    &*(buffer.as_ptr().add(offset) as *const FILE_NOTIFY_INFORMATION)
                                };
                                if matches!(
                                    info.Action,
                                    FILE_ACTION_ADDED
                                        | FILE_ACTION_REMOVED
                                        | FILE_ACTION_RENAMED_OLD_NAME
                                        | FILE_ACTION_RENAMED_NEW_NAME
                                        | FILE_ACTION_MODIFIED
                                ) {
                                    has_relevant_change = true;
                                }
                                if info.NextEntryOffset == 0 {
                                    break;
                                }
                                offset += info.NextEntryOffset as usize;
                            }
                            if has_relevant_change {
                                pending_emit_since = Some(Instant::now());
                            }
                        }
                    } else {
                        // Timeout while debouncing: cancel pending overlapped read cleanly and emit
                        unsafe { CancelIoEx(dir_handle, &overlapped) };
                    }

                    if let Some(since) = pending_emit_since {
                        if since.elapsed() >= Duration::from_millis(400) {
                            pending_emit_since = None;
                            let report = db_clone
                                .prune_missing_files(None, &thumb_dir)
                                .unwrap_or_default();
                            if let Ok(lock) = emitter_clone.lock() {
                                if let Some(ref cb) = *lock {
                                    cb(LibraryFsChangedEvent {
                                        root_path: root_owned.clone(),
                                        pruned_cache: report.pruned_cache,
                                        pruned_thumbnails: report.pruned_thumbnails,
                                        timestamp: current_epoch_millis(),
                                    });
                                }
                            }
                        }
                    }
                }

                unsafe {
                    CloseHandle(io_event);
                    CloseHandle(dir_handle);
                    CloseHandle(stop_event_raw as _);
                }
            })
            .map_err(|err| AppError::Internal(format!("Failed to spawn library watcher: {err}")))?;

        Ok(ActiveWatcherHandle {
            stop_flag,
            stop_event_raw,
            thread: Some(thread),
        })
    }

    #[cfg(not(windows))]
    fn spawn_root_watcher(&self, _root_path: &str) -> AppResult<ActiveWatcherHandle> {
        Ok(ActiveWatcherHandle {
            stop_flag: Arc::new(AtomicBool::new(false)),
            thread: None,
        })
    }
}

impl ManagedService for LibraryWatcherService {
    fn name(&self) -> &'static str {
        "library_watcher"
    }

    fn initialize(&self) -> AppResult<()> {
        self.active.store(true, Ordering::Release);
        if let Ok(roots) = self.db.get_library_folders() {
            let _ = self.sync_roots(&roots);
        }
        Ok(())
    }

    fn shutdown(&self) -> AppResult<()> {
        self.active.store(false, Ordering::Release);
        self.stop_all_watchers();
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.active.load(Ordering::Acquire)
    }
}
