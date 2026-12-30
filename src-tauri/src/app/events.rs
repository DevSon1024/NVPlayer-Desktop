use std::sync::Arc;

use crate::db::MediaRecord;
use crate::library::{LibraryFsChangedEvent, LibraryMetadataUpdatedEvent};
use crate::metadata::ThumbnailGenerationStatus;
use crate::player::state::PlaybackStatus;

/// Runtime-agnostic application events emitted by core services.
/// Forwarded to Tauri IPC in legacy mode or `slint::invoke_from_event_loop` in native UI mode.
#[derive(Debug, Clone)]
pub enum AppEvent {
    PlaybackStatus(PlaybackStatus),
    VideoDoubleClicked,
    UserActive,
    FullscreenChanged(bool),
    HardwareMediaKey(String),
    LibraryMetadataUpdated(LibraryMetadataUpdatedEvent),
    LibraryFsChanged(LibraryFsChangedEvent),
    MetadataStatusUpdated(ThumbnailGenerationStatus),
    MediaMetadataUpdated(MediaRecord),
    OpenFile(String),
}

pub type AppEventEmitter = Arc<dyn Fn(AppEvent) + Send + Sync + 'static>;
