use std::sync::{Arc, Mutex};

use crate::app::lifecycle::{AppLifecycle, LifecycleSnapshot};
use crate::db::service::MediaDatabaseService;
use crate::errors::AppResult;
use crate::library::watcher::LibraryWatcherService;
use crate::library::LibraryHydrationWorker;
use crate::metadata::service::MetadataService;
use crate::player::engine::PlayerEngine;
use crate::player::ffi::{resolve_libmpv_path, LibmpvLibrary};
use crate::services::diagnostics::DiagnosticsService;
use crate::services::ManagedService;
use crate::windows::WindowService;

/// Central managed Tauri state owning core services and lifecycle coordination.
pub struct AppState {
    diagnostics: Arc<DiagnosticsService>,
    database: Arc<MediaDatabaseService>,
    metadata: Arc<MetadataService>,
    library_watcher: Arc<LibraryWatcherService>,
    library_hydrator: Arc<LibraryHydrationWorker>,
    windows: Arc<WindowService>,
    player: Arc<PlayerEngine>,
    lifecycle: AppLifecycle,
    pending_open_file: Mutex<Option<String>>,
}

impl AppState {
    pub fn new() -> Self {
        Self::new_with_database(Arc::new(MediaDatabaseService::new()))
    }

    pub fn new_in_memory() -> Self {
        Self::new_with_database(Arc::new(MediaDatabaseService::new_in_memory()))
    }

    pub fn new_with_database(database: Arc<MediaDatabaseService>) -> Self {
        let diagnostics = Arc::new(DiagnosticsService::new());
        let windows = Arc::new(WindowService::new());
        let player = Arc::new(PlayerEngine::new());

        let libmpv = resolve_libmpv_path(None, None)
            .ok()
            .and_then(|p| LibmpvLibrary::load(&p).ok());

        let metadata = Arc::new(
            MetadataService::new(libmpv.clone(), Arc::clone(&database), None, 1)
                .expect("MetadataService must initialize with default data directory"),
        );

        let thumb_dir = metadata.get_thumbnail_dir().to_path_buf();
        let library_watcher = Arc::new(LibraryWatcherService::new(
            Arc::clone(&database),
            thumb_dir.clone(),
        ));
        let library_hydrator = Arc::new(
            LibraryHydrationWorker::new(libmpv, Arc::clone(&database), thumb_dir)
                .expect("LibraryHydrationWorker must initialize"),
        );

        let services: Vec<Arc<dyn ManagedService>> = vec![
            Arc::clone(&diagnostics) as Arc<dyn ManagedService>,
            Arc::clone(&database) as Arc<dyn ManagedService>,
            Arc::clone(&metadata) as Arc<dyn ManagedService>,
            Arc::clone(&library_watcher) as Arc<dyn ManagedService>,
            Arc::clone(&windows) as Arc<dyn ManagedService>,
        ];

        let lifecycle = AppLifecycle::new(services, Some(Arc::clone(&diagnostics)));

        Self {
            diagnostics,
            database,
            metadata,
            library_watcher,
            library_hydrator,
            windows,
            player,
            lifecycle,
            pending_open_file: Mutex::new(None),
        }
    }

    pub fn initialize(&self) -> AppResult<LifecycleSnapshot> {
        self.lifecycle.initialize()
    }

    pub fn shutdown(&self) -> AppResult<LifecycleSnapshot> {
        // Tear down native libmpv player BEFORE window and diagnostics services so libmpv
        // releases the Win32 video child HWND prior to DestroyWindow.
        let player_res = self.player.shutdown_engine();
        self.player.set_video_window_hwnd(None);
        self.library_hydrator.shutdown();
        let lifecycle_res = self.lifecycle.shutdown();
        player_res?;
        lifecycle_res
    }

    pub fn lifecycle_snapshot(&self) -> AppResult<LifecycleSnapshot> {
        self.lifecycle.snapshot()
    }

    pub fn require_active(&self) -> AppResult<()> {
        self.lifecycle.require_active()
    }

    pub fn has_active_resources(&self) -> bool {
        self.player.is_active() || self.lifecycle.has_active_resources()
    }

    pub fn diagnostics(&self) -> &Arc<DiagnosticsService> {
        &self.diagnostics
    }

    pub fn database(&self) -> &Arc<MediaDatabaseService> {
        &self.database
    }

    pub fn metadata(&self) -> &Arc<MetadataService> {
        &self.metadata
    }

    pub fn library_watcher(&self) -> &Arc<LibraryWatcherService> {
        &self.library_watcher
    }

    pub fn library_hydrator(&self) -> &Arc<LibraryHydrationWorker> {
        &self.library_hydrator
    }

    pub fn windows(&self) -> &Arc<WindowService> {
        &self.windows
    }

    pub fn player(&self) -> &Arc<PlayerEngine> {
        &self.player
    }

    pub fn set_pending_open_file(&self, file_path: Option<String>) {
        if let Ok(mut guard) = self.pending_open_file.lock() {
            *guard = file_path;
        }
    }

    pub fn take_pending_open_file(&self) -> Option<String> {
        self.pending_open_file
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
    }
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::lifecycle::LifecyclePhase;
    use crate::errors::AppError;
    use crate::windows::TitleBarThemeMode;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct MockService {
        name: &'static str,
        fail_init: bool,
        active: AtomicBool,
    }

    impl MockService {
        fn new(name: &'static str, fail_init: bool) -> Self {
            Self {
                name,
                fail_init,
                active: AtomicBool::new(false),
            }
        }
    }

    impl ManagedService for MockService {
        fn name(&self) -> &'static str {
            self.name
        }

        fn initialize(&self) -> AppResult<()> {
            if self.fail_init {
                return Err(AppError::Internal("simulated init failure".to_string()));
            }
            self.active.store(true, Ordering::SeqCst);
            Ok(())
        }

        fn shutdown(&self) -> AppResult<()> {
            self.active.store(false, Ordering::SeqCst);
            Ok(())
        }

        fn is_active(&self) -> bool {
            self.active.load(Ordering::SeqCst)
        }
    }

    #[test]
    fn initializes_and_shuts_down_in_reverse_order() {
        let state = AppState::new_with_database(Arc::new(MediaDatabaseService::new_in_memory()));
        let init_snap = state.initialize().expect("initial startup should succeed");
        assert_eq!(init_snap.phase, LifecyclePhase::Initialized);
        assert_eq!(
            init_snap.initialized_services,
            vec!["diagnostics", "database", "metadata", "library_watcher", "window"]
        );
        assert_eq!(init_snap.active_service_count, 5);
        assert!(state.has_active_resources());

        let shut_snap = state.shutdown().expect("shutdown should succeed");
        assert_eq!(shut_snap.phase, LifecyclePhase::Shutdown);
        assert_eq!(
            shut_snap.shutdown_order,
            vec!["window", "library_watcher", "metadata", "database", "diagnostics"]
        );
        assert_eq!(shut_snap.active_service_count, 0);
        assert!(!state.has_active_resources());
    }

    #[test]
    fn duplicate_initialization_is_rejected() {
        let state = AppState::new_with_database(Arc::new(MediaDatabaseService::new_in_memory()));
        state.initialize().expect("first init succeeds");
        let err = state.initialize().expect_err("duplicate init must fail");
        assert!(matches!(err, AppError::AlreadyInitialized(_)));
        state.shutdown().expect("cleanup succeeds");
    }

    #[test]
    fn partial_initialization_failure_rolls_back_started_services() {
        let first = Arc::new(MockService::new("first", false));
        let second = Arc::new(MockService::new("second", true));
        let lifecycle = AppLifecycle::new(
            vec![
                Arc::clone(&first) as Arc<dyn ManagedService>,
                Arc::clone(&second) as Arc<dyn ManagedService>,
            ],
            None,
        );

        let err = lifecycle
            .initialize()
            .expect_err("second service failure must fail initialization");
        assert!(matches!(err, AppError::InitializationFailed { .. }));
        assert!(!first.is_active(), "first service must be rolled back");
        assert!(!second.is_active());
        assert_eq!(lifecycle.phase().unwrap(), LifecyclePhase::Failed);
        assert_eq!(lifecycle.snapshot().unwrap().shutdown_order, vec!["first"]);
    }

    #[test]
    fn shutdown_before_initialization_and_repeated_shutdown_are_safe() {
        let state = AppState::new_with_database(Arc::new(MediaDatabaseService::new_in_memory()));
        let snap1 = state
            .shutdown()
            .expect("shutdown before init should be safe");
        assert_eq!(snap1.phase, LifecyclePhase::Shutdown);
        assert!(!state.has_active_resources());

        let snap2 = state.shutdown().expect("repeated shutdown should be safe");
        assert_eq!(snap2.phase, LifecyclePhase::Shutdown);
        assert_eq!(snap2.active_service_count, 0);
    }

    #[test]
    fn blocks_state_and_service_access_after_shutdown() {
        let state = AppState::new_with_database(Arc::new(MediaDatabaseService::new_in_memory()));
        state.initialize().expect("init succeeds");
        assert!(state.require_active().is_ok());

        state
            .windows()
            .set_title_bar_theme(TitleBarThemeMode::Dark, true)
            .expect("active window service works");

        state.shutdown().expect("shutdown succeeds");

        assert!(matches!(
            state.require_active(),
            Err(AppError::AlreadyShutdown(_))
        ));
        assert!(matches!(
            state.windows().is_fullscreen(),
            Err(AppError::NotInitialized(_))
        ));
    }
}
