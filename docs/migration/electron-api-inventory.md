# Electron API & `window.nosvedAPI` Inventory

## 1. Electron & Node Native Dependencies (`package.json`)

| Dependency | Version | Purpose in Electron App |
| :--- | :--- | :--- |
| `electron` | `^44.7.0` | Desktop windowing, IPC, dialogs, `nativeTheme`, `protocol`, `session`, `screen`, `shell`, `systemPreferences`, `nativeImage` |
| `electron-builder` | `^26.15.3` | Windows x64 `nsis` and `portable` packaging, `extraResources` for `libmpv-2.dll`, `asarUnpack` |
| `vite-plugin-electron` | `^0.29.0` | Bundles `electron/main.ts` and `electron/preload.ts` into `dist-electron/` during Vite dev/build |
| `koffi` | `^3.3.3` | Dynamic C-ABI FFI loading `libmpv-2.dll`, `user32.dll`, `dwmapi.dll`, `winsqlite3.dll` |
| `@types/node` | `^22.13.0` | Node.js types for Electron main/preload (`fs`, `path`, `os`, `crypto`) |

## 2. Electron APIs Used (`electron/`)

| Electron API | File(s) | Behavior |
| :--- | :--- | :--- |
| `app.whenReady`, `app.quit`, `app.exit` | `electron/main.ts` | Lifecycle startup, quit on `window-all-closed` (non-macOS), test exit |
| `app.on('activate' / 'window-all-closed' / 'before-quit')` | `electron/main.ts` | Recreate window, trigger `metadataService.shutdown()`, tracker stop, window destroy, `mediaDb.close()`, `playerService.shutdown()` |
| `app.setAppUserModelId('com.nosved.player')` | `electron/main.ts` | Windows taskbar grouping/identity |
| `app.getPath('userData' / 'pictures')` | `electron/main.ts`, `electron/native/player-service.ts` | DB/thumbnail storage (`%APPDATA%\nosved-player-desktop`) and frame capture directory (`Pictures\Nosved Player`) |
| `app.getName`, `app.getVersion`, `app.isPackaged` | `electron/ipc/app-handlers.ts` | App metadata for diagnostics and settings export |
| `BrowserWindow` | `electron/main.ts`, `electron/services/overlay-window.ts`, `electron/ipc/*` | Main window (`1200x800`) and transparent non-focusable `580x310` overlay window |
| `win.getNativeWindowHandle().readBigInt64LE()` | `electron/main.ts`, `electron/native/title-bar.ts`, `electron/services/overlay-window.ts` | Extracts 64-bit Win32 `HWND` for video child parenting, DWM styling, and `WS_EX_NOACTIVATE` |
| `win.setFullScreen`, `win.isFullScreen` | `electron/ipc/window-handlers.ts`, `electron/main.ts` | Window fullscreen toggle and state query |
| `win.setBackgroundColor`, `win.setTitleBarOverlay` | `electron/native/title-bar.ts` | Prevents resize flash and styles caption overlay |
| `win.setAlwaysOnTop(true, 'pop-up-menu')`, `setVisibleOnAllWorkspaces`, `setIgnoreMouseEvents`, `showInactive`, `setBounds`, `hide` | `electron/services/overlay-window.ts` | Floating fullscreen overlay click-through and positioning above native child HWND |
| `win.webContents.send`, `executeJavaScript`, `before-input-event`, `will-navigate`, `setWindowOpenHandler`, `will-attach-webview`, `did-finish-load`, `did-fail-load`, `console-message` | `electron/main.ts`, `electron/services/overlay-window.ts`, `electron/ipc/window-handlers.ts` | Event push to renderer, F5 suppression, navigation lock, `NOSVED_TEST_MODE=1` harness |
| `contextBridge.exposeInMainWorld`, `ipcRenderer`, `webUtils.getPathForFile` | `electron/preload.ts` | Exposes `window.nosvedAPI` and extracts OS file path from dropped `File` objects |
| `ipcMain.handle`, `IpcMainInvokeEvent` | `electron/ipc/*.ts` | Request/response RPC handlers with `validateIpcSender` |
| `dialog.showOpenDialog`, `dialog.showSaveDialog` | `player-handlers.ts`, `library-handlers.ts`, `playlist-handlers.ts`, `settings-handlers.ts` | Native Windows file open/multi-select and JSON save dialogs |
| `nativeTheme.themeSource`, `shouldUseDarkColors`, `on('updated')` | `electron/main.ts`, `electron/native/title-bar.ts` | System light/dark tracking for window background and DWM title bar |
| `systemPreferences.getAccentColor` | `electron/ipc/settings-handlers.ts` | Reads Windows DWM accent hex color |
| `screen.getCursorScreenPoint`, `getDisplayMatching`, `on('display-metrics-changed')` | `electron/services/fullscreen-tracker.ts`, `electron/services/overlay-window.ts`, `electron/main.ts` | Cursor activity polling in fullscreen, multi-monitor overlay placement, DPI/monitor change sync |
| `session.defaultSession.webRequest.onHeadersReceived` | `electron/main.ts` | Injects `Content-Security-Policy` response header |
| `protocol.registerSchemesAsPrivileged`, `protocol.handle` | `electron/protocol/thumbnail-protocol.ts` | Registers and serves `nosved-thumb://<sha256>` JPEG bytes |
| `shell.showItemInFolder` | `electron/ipc/player-handlers.ts` | Opens Windows Explorer highlighting captured frame |
| `nativeImage.createFromBuffer` | `electron/native/metadata-service.ts` | Decodes JPEG candidate bitmap to detect black frames |

## 3. Complete `window.nosvedAPI` Method Inventory

Exposes 62 members in `electron/preload.ts` (matching `src/types/electron.d.ts`, noting minor discrepancies documented below):

### App & Diagnostics (4)
1. `getAppInfo()` -> `app:get-info`
2. `getSecurityState()` -> `app:get-security-state`
3. `ping()` -> `app:ping`
4. `testNativeMpv()` -> `app:test-native-mpv`

### Player Lifecycle & Playback (17)
5. `initializePlayer()` -> `player:initialize`
6. `getPlayerStatus()` -> `player:get-status`
7. `shutdownPlayer()` -> `player:shutdown`
8. `openFileDialog()` -> `player:open-file-dialog`
9. `loadFile(filePath)` -> `player:load-file`
10. `play()` -> `player:play`
11. `pause()` -> `player:pause`
12. `togglePause()` -> `player:toggle-pause`
13. `seek(positionSeconds)` -> `player:seek`
14. `setVolume(volumePercent)` -> `player:set-volume`
15. `setMuted(muted)` -> `player:set-muted`
16. `toggleMute()` -> `player:toggle-mute`
17. `setVideoBounds(bounds)` -> `player:set-video-bounds`
18. `getPlaybackStatus()` -> `player:get-playback-status`
19. `onPlaybackStatus(cb)` <- `player:playback-status-update` (event)
20. `frameStep()` -> `player:frame-step`
21. `frameBackStep()` -> `player:frame-back-step`
22. `captureFrame(customDir?)` -> `player:capture-frame`
23. `setSpeed(speed)` -> `player:set-speed`
24. `showItemInFolder(filePath)` -> `shell:show-item-in-folder` *(Note: `preload.ts` returns `Promise<boolean>`, `src/types/electron.d.ts` declares `Promise<void>`)*

### Audio & Subtitle Tracks (9)
25. `getTracks()` -> `player:get-tracks`
26. `setAudioTrack(trackId)` -> `player:set-audio-track`
27. `setSubtitleTrack(trackId)` -> `player:set-subtitle-track`
28. `setSubtitlesVisible(visible)` -> `player:set-subtitles-visible`
29. `selectSubtitleFile()` -> `player:select-subtitle-file`
30. `setSubtitleDelay(seconds)` -> `player:set-subtitle-delay`
31. `setSubtitleFontSize(size)` -> `player:set-subtitle-font-size`
32. `setSubtitleColor(color)` -> `player:set-subtitle-color`
33. `setAudioDelay(seconds)` -> `player:set-audio-delay`

### Window & Fullscreen (8)
34. `toggleFullscreen()` -> `window:toggle-fullscreen`
35. `setFullscreen(fullscreen)` -> `window:set-fullscreen`
36. `isFullscreen()` -> `window:is-fullscreen`
37. `setTitleBarTheme(themeMode, isAmoled?)` -> `window:set-title-bar-theme`
38. `onFullscreenChange(cb)` <- `window:fullscreen-change` (event)
39. `onUserActive(cb)` <- `window:user-active` (event)
40. `onWindowRestored(cb)` <- `window:restored` (event)
41. `onVideoDoubleClicked(cb)` <- `window:video-double-clicked` (event)

### Fullscreen Overlay Window (8)
42. `setOverlayIgnoreMouse(ignore, forward?)` -> `window:set-overlay-ignore-mouse`
43. `notifyOverlayInteraction(isInteracting)` -> `overlay:notify-interaction`
44. `syncOverlayState(state)` -> `overlay:sync-state`
45. `sendOverlayAction(action, data?)` -> `overlay:action`
46. `sendOverlayActivity()` -> `overlay:user-activity`
47. `onOverlayStateUpdate(cb)` <- `overlay:state-update` (event)
48. `onOverlayAction(cb)` <- `overlay:action` (event)
49. `onOverlayInteractionChanged(cb)` <- `overlay:interaction-changed` (event)

### Media Library & History (5)
50. `getLibrary()` -> `library:get-all`
51. `getRecent(limit?)` -> `library:get-recent`
52. `importMediaFiles()` -> `library:import-files`
53. `removeMedia(id)` -> `library:remove`
54. `updatePlaybackPosition(filePath, position, duration?)` -> `library:update-position`

### Playlists, Drag-Drop & Metadata/Thumbnails (18)
55. `createPlaylist(name)` -> `playlist:create`
56. `renamePlaylist(id, name)` -> `playlist:rename`
57. `deletePlaylist(id)` -> `playlist:delete`
58. `getPlaylists()` -> `playlist:get-all`
59. `getPlaylistDetails(id)` -> `playlist:get-details`
60. `addItemsToPlaylist(playlistId, mediaIds)` -> `playlist:add-items`
61. `removeItemFromPlaylist(playlistId, mediaId)` -> `playlist:remove-item`
62. `reorderPlaylistItems(playlistId, mediaIds)` -> `playlist:reorder-items`
63. `pickFilesForPlaylist(playlistId)` -> `playlist:pick-files`
64. `addFilesToPlaylist(playlistId, filePaths)` -> `playlist:add-files`
65. `getPathForFile(file)` -> synchronous `webUtils.getPathForFile(file)` (fallback `(file as any).path`)
66. `extractMetadata(mediaId, force?, priority?)` -> `metadata:extract-media`
67. `refreshAllThumbnails(force?)` -> `metadata:refresh-all`
68. `cleanupThumbnails()` -> `metadata:cleanup-cache`
69. `clearThumbnailCache()` -> `metadata:clear-cache`
70. `getThumbnailStatus()` -> `metadata:get-status`
71. `onThumbnailStatus(cb)` <- `metadata:status-updated` (event)
72. `onMediaMetadataUpdated(cb)` <- `media:metadata-updated` (event)
73. `onF5Pressed(cb)` -> stub returning `() => {}` in `preload.ts` (unused)

### Settings & Themes (7)
74. `getSettings()` -> `settings:get-all`
75. `getSystemAccentColor()` -> `settings:get-system-accent-color`
76. `setSetting(key, value)` -> `settings:set`
77. `setAllSettings(settings)` -> `settings:set-all`
78. `resetSettings()` -> `settings:reset`
79. `exportSettingsFile(settingsJson)` -> `settings:export-file`
80. `importSettingsFile()` -> `settings:import-file`

*(Total: 80 properties on `NosvedAPI`: 68 `ipcRenderer.invoke` calls, 10 `ipcRenderer.on` event subscriptions, 1 synchronous `webUtils.getPathForFile`, and 1 no-op stub `onF5Pressed`.)*

