# Frontend API Consumers & Input Mapping

## 1. IPC Handler to Frontend Consumer Mapping

| IPC Channel / Event | `window.nosvedAPI` Member | Frontend Consumer(s) | Purpose |
| :--- | :--- | :--- | :--- |
| `app:get-info` | `getAppInfo` | `src/hooks/useAppSettings.ts` | Populates version for settings export (`App.tsx` -> `SettingsView` uses `nativePoc`/`playerStatus`) |
| `app:get-security-state` | `getSecurityState` | `src/hooks/useAppSettings.ts` | Drives `isIsolated` badge in `Navbar.tsx` |
| `app:ping` | `ping` | *(None in `src/`)* | Diagnostic health check |
| `app:test-native-mpv` | `testNativeMpv` | *(Only `NOSVED_TEST_MODE` in `electron/main.ts`)* | Native mpv PoC check |
| `player:initialize` | `initializePlayer` | `src/hooks/usePlayerState.ts` | Initializes single libmpv instance on mount |
| `player:get-status` | `getPlayerStatus` | *(Only `NOSVED_TEST_MODE` in `electron/main.ts`)* | Lifecycle state inspection |
| `player:shutdown` | `shutdownPlayer` | *(None in `src/`; main `before-quit` calls `playerService.shutdown()`)* | Explicit shutdown API |
| `player:open-file-dialog` | `openFileDialog` | `src/hooks/usePlayerState.ts` | Opens file picker and passes path to resume check |
| `player:load-file` | `loadFile` | `src/hooks/usePlayerState.ts`, `src/hooks/usePlaylists.ts` | Loads media on play or playlist EOF auto-advance |
| `player:play` | `play` | `src/hooks/usePlayerState.ts`, `src/hooks/usePlaylists.ts` | Starts/resumes playback after load or resume prompt |
| `player:pause` | `pause` | *(None directly in `src/`; `togglePause` used instead)* | Explicit pause |
| `player:toggle-pause` | `togglePause` | `src/hooks/usePlayerState.ts`, `src/components/FullscreenIslandOverlay.tsx` | Play/pause toggle in main UI, shortcuts, and overlay |
| `player:seek` | `seek` | `src/App.tsx`, `src/hooks/usePlayerState.ts`, `src/components/FullscreenIslandOverlay.tsx` | Keyboard seek (`J`/`L`/Arrows), scrubber commit, resume seek, overlay seek |
| `player:set-volume` | `setVolume` | `src/App.tsx`, `src/hooks/usePlayerState.ts`, `src/components/PlayerView.tsx`, `src/components/FullscreenIslandOverlay.tsx` | Slider, wheel/drag gestures, keyboard Up/Down, overlay volume |
| `player:set-muted` | `setMuted` | *(None directly in `src/`)* | Explicit mute setter |
| `player:toggle-mute` | `toggleMute` | `src/hooks/usePlayerState.ts`, `src/components/FullscreenIslandOverlay.tsx` | Mute toggle button and `M` shortcut |
| `player:set-video-bounds` | `setVideoBounds` | `src/hooks/useFullscreen.ts`, `src/components/PlayerView.tsx` | Syncs `#nosved-video-viewport` rect (`rect * devicePixelRatio`) to child HWND |
| `player:get-playback-status` | `getPlaybackStatus` | `src/hooks/usePlayerState.ts`, `src/components/FullscreenIslandOverlay.tsx` | Initial playback snapshot on mount |
| `player:playback-status-update` *(event)* | `onPlaybackStatus` | `src/hooks/usePlayerState.ts`, `src/components/FullscreenIslandOverlay.tsx` | Real-time position, duration, paused, dims, FPS, hwdec, speed, errors |
| `player:frame-step` | `frameStep` | `src/hooks/usePlayerState.ts`, `src/components/FrameCaptureModal.tsx` | Advance 1 frame |
| `player:frame-back-step` | `frameBackStep` | `src/hooks/usePlayerState.ts`, `src/components/FrameCaptureModal.tsx` | Step back 1 frame |
| `player:capture-frame` | `captureFrame` | `src/hooks/usePlayerState.ts`, `src/components/FrameCaptureModal.tsx`, `src/components/FullscreenIslandOverlay.tsx` | Captures PNG screenshot via mpv |
| `player:set-speed` | `setSpeed` | `src/hooks/usePlayerState.ts`, `src/components/PlayerView.tsx`, `src/components/FullscreenIslandOverlay.tsx` | Playback speed adjustment (`0.25x`-`2.0x`) |
| `shell:show-item-in-folder` | `showItemInFolder` | `src/components/FrameCaptureModal.tsx` | Opens Explorer on captured frame PNG |
| `player:get-tracks` | `getTracks` | `src/components/PlayerView.tsx` | Fetches audio & subtitle tracks when modal opens or media loads |
| `player:set-audio-track` | `setAudioTrack` | `src/components/PlayerView.tsx` | Switches `aid` |
| `player:set-subtitle-track` | `setSubtitleTrack` | `src/components/PlayerView.tsx` | Switches `sid` |
| `player:set-subtitles-visible` | `setSubtitlesVisible` | `src/components/PlayerView.tsx` | Toggles `sub-visibility` |
| `player:select-subtitle-file` | `selectSubtitleFile` | `src/components/PlayerView.tsx` | Loads external `.srt/.vtt/.ass/.ssa/.sub/.idx` |
| `player:set-subtitle-delay` | `setSubtitleDelay` | `src/components/PlayerView.tsx` | Adjusts/resets `sub-delay` |
| `player:set-subtitle-font-size` | `setSubtitleFontSize` | `src/components/PlayerView.tsx`, `src/components/modals/AudioSubtitleModal.tsx` | Applies `sub-font-size` |
| `player:set-subtitle-color` | `setSubtitleColor` | `src/components/PlayerView.tsx`, `src/components/modals/AudioSubtitleModal.tsx` | Applies `sub-color` |
| `player:set-audio-delay` | `setAudioDelay` | `src/components/PlayerView.tsx` | Adjusts/resets `audio-delay` |
| `window:toggle-fullscreen` | `toggleFullscreen` | `src/hooks/useFullscreen.ts` | `F11` app-wide fullscreen toggle |
| `window:set-fullscreen` | `setFullscreen` | `src/App.tsx`, `src/hooks/useFullscreen.ts`, `src/components/FullscreenIslandOverlay.tsx` | Enters/exits fullscreen on `Esc`, cinema toggle, or overlay button |
| `window:is-fullscreen` | `isFullscreen` | *(Only `NOSVED_TEST_MODE` in `electron/main.ts`)* | Query fullscreen boolean |
| `window:set-title-bar-theme` | `setTitleBarTheme` | `src/hooks/useAppSettings.ts` | Updates Win32 DWM title bar colors on load/change/OS theme switch |
| `window:fullscreen-change` *(event)* | `onFullscreenChange` | `src/hooks/useFullscreen.ts` | Syncs native fullscreen transitions back to React state |
| `window:user-active` *(event)* | `onUserActive` | `src/hooks/useFullscreen.ts` | Wakes fullscreen overlay on OS cursor movement |
| `window:restored` *(event)* | `onWindowRestored` | `src/hooks/useFullscreen.ts` | Re-syncs native video child bounds after restore from minimize |
| `window:video-double-clicked` *(event)* | `onVideoDoubleClicked` | `src/hooks/useFullscreen.ts` | Toggles fullscreen when libmpv fires `MBTN_LEFT_DBL` |
| `window:set-overlay-ignore-mouse` | `setOverlayIgnoreMouse` | `src/components/FullscreenIslandOverlay.tsx` | Toggles click-through vs interactive hover/focus on overlay window |
| `overlay:notify-interaction` | `notifyOverlayInteraction` | `src/components/FullscreenIslandOverlay.tsx` | Pauses main-window inactivity auto-hide while hovering/focusing overlay |
| `overlay:sync-state` | `syncOverlayState` | `src/App.tsx`, `src/hooks/useFullscreen.ts` | Sends `showOverlay` and `activePlaylist` metadata to overlay window |
| `overlay:action` | `sendOverlayAction` | `src/components/FullscreenIslandOverlay.tsx` | Dispatches `next-playlist-item`, `prev-playlist-item`, `open-tracks-modal`, `toggle-loop`, `open-file` |
| `overlay:user-activity` | `sendOverlayActivity` | `src/components/FullscreenIslandOverlay.tsx` | Reports overlay mousemove (`>150ms` throttled) as `window:user-active` |
| `overlay:state-update` *(event)* | `onOverlayStateUpdate` | `src/components/FullscreenIslandOverlay.tsx` | Receives `OverlaySyncState` in overlay window |
| `overlay:action` *(event)* | `onOverlayAction` | `src/App.tsx` | Executes playlist next/prev, open file, open tracks modal *(Note: `toggle-loop` and `tab` arg are currently not wired in `App.tsx:305`)* |
| `overlay:interaction-changed` *(event)* | `onOverlayInteractionChanged` | `src/hooks/useFullscreen.ts` | Updates `isInteractingWithControlsRef` and resets timer |
| `library:get-all` | `getLibrary` | `src/hooks/useMediaLibrary.ts` | Populates Home/Library media items and queues missing metadata |
| `library:get-recent` | `getRecent` | `src/hooks/useMediaLibrary.ts`, `src/hooks/usePlayerState.ts` | Populates Recent/Home views and checks `lastPosition` for resume prompt |
| `library:import-files` | `importMediaFiles` | `src/hooks/useMediaLibrary.ts` | Multi-file import dialog to SQLite + background metadata extraction |
| `library:remove` | `removeMedia` | `src/hooks/useMediaLibrary.ts` | Removes media row from library |
| `library:update-position` | `updatePlaybackPosition` | *(Called directly in `electron/main.ts` playback listener; unused in `src/`)* | Persists playback position |
| `playlist:create` | `createPlaylist` | `src/hooks/usePlaylists.ts` | Creates playlist |
| `playlist:rename` | `renamePlaylist` | `src/hooks/usePlaylists.ts` | Renames playlist |
| `playlist:delete` | `deletePlaylist` | `src/hooks/usePlaylists.ts` | Deletes playlist |
| `playlist:get-all` | `getPlaylists` | `src/hooks/usePlaylists.ts` | Lists playlists |
| `playlist:get-details` | `getPlaylistDetails` | `src/hooks/usePlaylists.ts` | Fetches playlist + ordered `PlaylistItem[]` |
| `playlist:add-items` | `addItemsToPlaylist` | `src/hooks/usePlaylists.ts` | Links existing library `mediaIds` to playlist |
| `playlist:remove-item` | `removeItemFromPlaylist` | `src/hooks/usePlaylists.ts` | Removes item from playlist |
| `playlist:reorder-items` | `reorderPlaylistItems` | `src/hooks/usePlaylists.ts` | Persists drag/button reorder sequence |
| `playlist:pick-files` | `pickFilesForPlaylist` | `src/hooks/usePlaylists.ts` | Native multi-file picker adding files directly to playlist |
| `playlist:add-files` | `addFilesToPlaylist` | `src/hooks/usePlaylists.ts` | Adds dropped local file paths to playlist |
| *(Preload `webUtils`)* | `getPathForFile` | `src/components/PlaylistsView.tsx` | Resolves dropped `File` to OS file path during drag-and-drop |
| `metadata:extract-media` | `extractMetadata` | `src/hooks/useMediaLibrary.ts`, `src/components/VideoThumbnail.tsx` | Queues metadata/thumbnail extraction (`priority=2` bulk, `priority=1` on `<img>` error) |
| `metadata:refresh-all` | `refreshAllThumbnails` | `src/hooks/useAppSettings.ts`, `src/hooks/useMediaLibrary.ts`, `src/components/SettingsView.tsx` | Regenerates thumbnails for all non-missing items |
| `metadata:cleanup-cache` | `cleanupThumbnails` | *(None in `src/`)* | Removes orphaned `.jpg` thumbnails |
| `metadata:clear-cache` | `clearThumbnailCache` | `src/hooks/useAppSettings.ts` | Wipes thumbnail files & clears DB `thumbnail_key` |
| `metadata:get-status` | `getThumbnailStatus` | `src/components/SettingsView.tsx` | Fetches `{ isGenerating, pendingCount }` |
| `metadata:status-updated` *(event)* | `onThumbnailStatus` | `src/components/SettingsView.tsx` | Live thumbnail queue progress indicator |
| `media:metadata-updated` *(event)* | `onMediaMetadataUpdated` | `src/hooks/useMediaLibrary.ts` | Updates `libraryItems` and `recentItems` in-place when extraction finishes |
| *(Stub)* | `onF5Pressed` | *(None in `src/`)* | Unused no-op stub |
| `settings:get-all` | `getSettings` | `src/hooks/useAppSettings.ts` | Loads persisted `app_settings` map on startup |
| `settings:get-system-accent-color` | `getSystemAccentColor` | `src/hooks/useAppSettings.ts` | Reads Windows accent hex for Dynamic Color mode |
| `settings:set` | `setSetting` | `src/hooks/useAppSettings.ts` | Persists individual setting key/value |
| `settings:set-all` | `setAllSettings` | `src/hooks/useAppSettings.ts` | Persists imported settings batch |
| `settings:reset` | `resetSettings` | `src/hooks/useAppSettings.ts` | Clears `app_settings` table |
| `settings:export-file` | `exportSettingsFile` | `src/hooks/useAppSettings.ts` | Saves JSON backup via dialog |
| `settings:import-file` | `importSettingsFile` | `src/hooks/useAppSettings.ts` | Loads JSON backup via dialog |
| `nosved-thumb://` *(protocol)* | `<img src="nosved-thumb://...">` | `src/components/VideoThumbnail.tsx`, `src/components/FloatingIsland.tsx` | Displays cached JPEG thumbnails |

## 2. Frontend Local Storage & Keyboard Shortcut Map

- **`localStorage` keys (Renderer-only):**
  - `nosved_library_view_mode` (`src/components/LibraryView.tsx`)
  - `nosved_recent_view_mode` (`src/components/RecentView.tsx`)
- **Keyboard Shortcut Layers:**
  - `src/components/FrameCaptureModal.tsx` (capture phase `window.addEventListener('keydown', ..., { capture: true })` when open): `Escape` (close), `Ctrl/Cmd+F` / `Enter` / `KeyS` (capture frame), `ArrowLeft` / `ArrowRight` (frame step/back-step, `Shift` = 10-frame seek), `Space` (swallowed).
  - `src/components/PlayerView.tsx` (active when in player view): `Escape` / `Backspace` (dismiss error/resume/modal, exit fullscreen, navigate back), `Space`/`KeyK` (play/pause), `KeyJ`/`KeyL` (-/+10s), `ArrowLeft`/`ArrowRight` (-/+5s), `ArrowUp`/`ArrowDown` (+/-5% volume), `KeyM` (mute), `KeyA` (audio tracks modal), `KeyS` (subtitles modal), `KeyO` (open file), `KeyN`/`KeyP` (next/prev playlist item).
  - `src/App.tsx` (global): `F5` (prevent default), `F11` (player or app fullscreen), `KeyF` (player fullscreen toggle when on player or media active), `Backspace`/`Escape`, plus fallback `Space`/`KeyK`/`KeyJ`/`KeyL`/Arrows/`KeyM` when NOT on player tab.

