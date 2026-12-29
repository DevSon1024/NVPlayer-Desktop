// Bounded, memory-safe event subscription manager for Nosved Player Desktop
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  PlaybackStatus,
  MediaItem,
  ThumbnailStatus,
  OverlaySyncState,
  LibraryMetadataUpdatedEvent,
  LibraryFsChangedEvent,
} from './desktop-types';

export function isTauriEnvironment(): boolean {
  return (
    typeof window !== 'undefined' &&
    Boolean((window as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__)
  );
}

function subscribeTauriOrFallback<T>(
  tauriEventName: string,
  callback: (payload: T) => void,
  fallbackSub?: (cb: (payload: T) => void) => () => void
): () => void {
  if (isTauriEnvironment()) {
    let unlisten: UnlistenFn | null = null;
    let isCancelled = false;

    listen<T>(tauriEventName, (event) => {
      if (!isCancelled) {
        callback(event.payload);
      }
    })
      .then((fn) => {
        if (isCancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch((err) => {
        console.error(`[DesktopEvents] Failed to subscribe to ${tauriEventName}:`, err);
      });

    return () => {
      isCancelled = true;
      if (unlisten) {
        unlisten();
        unlisten = null;
      }
    };
  }

  if (fallbackSub) {
    return fallbackSub(callback);
  }

  return () => {};
}

export function onPlaybackStatus(callback: (status: PlaybackStatus) => void): () => void {
  return subscribeTauriOrFallback(
    'player:playback-status-update',
    callback,
    window.nosvedAPI?.onPlaybackStatus
  );
}

export function onFullscreenChange(callback: (fullscreen: boolean) => void): () => void {
  return subscribeTauriOrFallback(
    'window:fullscreen-change',
    callback,
    window.nosvedAPI?.onFullscreenChange
  );
}

export function onUserActive(callback: () => void): () => void {
  return subscribeTauriOrFallback<void>(
    'window:user-active',
    callback,
    window.nosvedAPI?.onUserActive ? (cb) => window.nosvedAPI!.onUserActive(() => cb()) : undefined
  );
}

export function onWindowRestored(callback: () => void): () => void {
  return subscribeTauriOrFallback<void>(
    'window:restored',
    callback,
    window.nosvedAPI?.onWindowRestored
      ? (cb) => window.nosvedAPI!.onWindowRestored(() => cb())
      : undefined
  );
}

export function onVideoDoubleClicked(callback: () => void): () => void {
  return subscribeTauriOrFallback<void>(
    'window:video-double-clicked',
    callback,
    window.nosvedAPI?.onVideoDoubleClicked
      ? (cb) => window.nosvedAPI!.onVideoDoubleClicked(() => cb())
      : undefined
  );
}

export function onThumbnailStatus(
  callback: (status: ThumbnailStatus) => void
): () => void {
  return subscribeTauriOrFallback(
    'metadata:status-updated',
    callback,
    window.nosvedAPI?.onThumbnailStatus
  );
}

export function onMediaMetadataUpdated(callback: (media: MediaItem) => void): () => void {
  return subscribeTauriOrFallback(
    'media:metadata-updated',
    callback,
    window.nosvedAPI?.onMediaMetadataUpdated
  );
}

export function onF5Pressed(callback: () => void): () => void {
  if (isTauriEnvironment()) {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'F5') {
        e.preventDefault();
        callback();
      }
    };
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }

  if (window.nosvedAPI?.onF5Pressed) {
    return window.nosvedAPI.onF5Pressed(callback);
  }

  return () => {};
}

export function onOverlayStateUpdate(
  callback: (state: OverlaySyncState) => void
): () => void {
  return subscribeTauriOrFallback(
    'overlay:state-update',
    callback,
    window.nosvedAPI?.onOverlayStateUpdate
  );
}

export function onOverlayAction(
  callback: (action: string, data?: unknown) => void
): () => void {
  return subscribeTauriOrFallback<{ action: string; data?: unknown }>(
    'overlay:action',
    (payload) => callback(payload.action, payload.data),
    window.nosvedAPI?.onOverlayAction
      ? (cb) =>
          window.nosvedAPI!.onOverlayAction((action, data) => cb({ action, data }))
      : undefined
  );
}

export function onLibraryMetadataUpdated(
  callback: (event: LibraryMetadataUpdatedEvent) => void
): () => void {
  return subscribeTauriOrFallback<LibraryMetadataUpdatedEvent>(
    'library:metadata-updated',
    callback,
    window.nosvedAPI?.onLibraryMetadataUpdated
  );
}

export function onLibraryFsChanged(
  callback: (event: LibraryFsChangedEvent) => void
): () => void {
  return subscribeTauriOrFallback<LibraryFsChangedEvent>(
    'library:fs-changed',
    callback,
    window.nosvedAPI?.onLibraryFsChanged
  );
}

export function onOverlayInteractionChanged(
  callback: (isInteracting: boolean) => void
): () => void {
  return subscribeTauriOrFallback(
    'overlay:interaction-changed',
    callback,
    window.nosvedAPI?.onOverlayInteractionChanged
  );
}
