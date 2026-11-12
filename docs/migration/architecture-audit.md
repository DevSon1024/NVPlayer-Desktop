# Architecture Audit (Electron Baseline)

## 1. Repository & Build Topology

- **Application:** `nosved-player-desktop` (`0.1.0`)
- **Frontend Stack:** React `19.0.0`, TypeScript `5.7.3` (strict mode), Vite `6.2.0`, `@tailwindcss/vite` `4.3.3` + Material 3 Expressive CSS tokens (`src/index.css`), `lucide-react` `1.55.0`.
- **Desktop Host:** Electron `44.7.0`, `vite-plugin-electron` `0.29.0`, `electron-builder` `26.15.3`.
- **Native FFI Bridge:** `koffi` `3.3.3` loading:
  - `windows/x64/libmpv-2.dll` (playback and offscreen metadata/thumbnail extraction)
  - `user32.dll` (child video HWND creation, bounds, visibility, overlay window styles)
  - `dwmapi.dll` (native title bar dark mode, caption color, caption text color)
  - `winsqlite3.dll` (embedded SQLite persistence in `%APPDATA%\nosved-player-desktop\nosved_media.db`)
- **Build & Packaging (`package.json`, `vite.config.ts`):**
  - `npm run typecheck`: `tsc --noEmit` (`tsconfig.json` covers `src/`, `tsconfig.node.json` covers `vite.config.ts` and `electron/`).
  - `npm run build`: builds Vite renderer into `dist/` and Electron main/preload into `dist-electron/`.
  - `electron-builder` packages Windows x64 `nsis` and `portable` targets into `out/`, copying `windows/x64/libmpv-2.dll` via `extraResources` and unpacking `koffi` from ASAR (`asarUnpack`).

## 2. Process & Security Architecture

### Main Process (`electron/main.ts`)
- Registers privileged custom scheme `nosved-thumb` before `app.whenReady()` (`electron/protocol/thumbnail-protocol.ts`).
- Sets Windows AppUserModelId `com.nosved.player`.
- Initializes `MediaDatabase` (`%APPDATA%\nosved-player-desktop\nosved_media.db`) and `MetadataService` (`%APPDATA%\nosved-player-desktop\thumbnails\`).
- Configures `session.defaultSession.webRequest.onHeadersReceived` with strict CSP allowing `'self'`, `'unsafe-inline'` styles, `data:`, and `nosved-thumb:` images/connect.
- Instantiates:
  - `NativePlayerService` (`electron/native/player-service.ts`)
  - `NativeVideoWindow` (`electron/native/video-window.ts`)
  - `NativeOverlayWindow` (`electron/services/overlay-window.ts`)
- Creates primary `BrowserWindow` (`1200x800`, min `800x560`) with `contextIsolation: true`, `nodeIntegration: false`, `sandbox: true`, `webSecurity: true`, `allowRunningInsecureContent: false`, and `preload.js`.
- Enforces `will-navigate`, `setWindowOpenHandler` (`deny`), and `will-attach-webview` (`preventDefault`) locks.
- Suppresses `F5` reload in `before-input-event`.
- Registers 7 IPC handler modules under `electron/ipc/`:
  - `app-handlers.ts`, `player-handlers.ts`, `window-handlers.ts`, `library-handlers.ts`, `playlist-handlers.ts`, `metadata-handlers.ts`, `settings-handlers.ts`.
  - Every `ipcMain.handle` validates `event.sender.id` (main or overlay window) and `event.senderFrame.url` via `validateIpcSender` (`electron/ipc/ipc-validator.ts`).

### Preload & Renderer (`electron/preload.ts`, `src/`)
- Exposes typed `window.nosvedAPI` via `contextBridge.exposeInMainWorld('nosvedAPI', api)`.
- `src/main.tsx` routes to `<FullscreenIslandOverlay />` when `?window=overlay` or `#overlay` is present, or `<App />` otherwise.
- Frontend hooks (`src/hooks/`) encapsulate state and all `window.nosvedAPI` calls:
  - `useAppSettings.ts`: app info, security state, system accent, settings CRUD, theme DOM application, import/export.
  - `usePlayerState.ts`: player init, playback status subscription, resume check, play/pause/seek/volume/mute/frame-step/capture/speed.
  - `useFullscreen.ts`: app/player fullscreen state, `ResizeObserver` + DPR-scaled `setVideoBounds`, 3s/5s inactivity auto-hide, overlay activity/interaction listeners.
  - `useMediaLibrary.ts`: library/recent fetching, file import, removal, metadata/thumbnail updates.
  - `usePlaylists.ts`: playlist CRUD, reordering, file picking/dropping, EOF auto-advancement.

## 3. All Filesystem Operations Inventory

| Module | Operation | Target Path / Scope | Sync vs Async |
| :--- | :--- | :--- | :--- |
| `electron/main.ts` | Read/write SQLite DB & thumbnail dir | `%APPDATA%\nosved-player-desktop\nosved_media.db`, `thumbnails\` | Sync via `MediaDatabase` / `MetadataService` |
| `electron/native/mpv-bindings.ts` | Probe `libmpv-2.dll` (`fs.existsSync`) | `process.resourcesPath/windows/x64/libmpv-2.dll` or `cwd/windows/x64/libmpv-2.dll` | Sync |
| `electron/native/player-service.ts` | Validate media/subtitle existence (`fs.existsSync`) | User-selected video/subtitle paths | Sync |
| `electron/native/player-service.ts` | Create screenshot dir & write PNG via mpv | `app.getPath('pictures')/Nosved Player/*.png` (or `customDir`) | Sync `mkdirSync` + mpv `screenshot-to-file` |
| `electron/database/media-db.ts` | Create DB dir, open SQLite, `statSync`/`existsSync` on media | DB path + every `rowToMediaRecord` (`isMissing` check) | Sync |
| `electron/native/metadata-service.ts` | Create cache dir, `mkdtempSync`, `readdirSync`, `readFileSync`, `copyFileSync`, `unlinkSync`, `rmSync` | `thumbnails/<sha256>.jpg`, `os.tmpdir()/nv-meta-*` | Sync fs inside async worker queue |
| `electron/protocol/thumbnail-protocol.ts` | Check & read cached JPEG (`fs.existsSync`, `fs.readFileSync`) | `thumbnails/<64-hex-key>.jpg` | Sync inside protocol handler |
| `electron/ipc/settings-handlers.ts` | Save/open JSON settings (`writeFileSync`, `readFileSync`) | User-chosen `.json` path via native dialog | Sync fs after async dialog |
| `electron/ipc/player-handlers.ts` | Reveal frame capture in Explorer (`shell.showItemInFolder`) | Captured image path | OS shell |

## 4. Native Windows Integrations

- **Win32 Child Video Window (`electron/native/video-window.ts`):** `user32.dll` (`CreateWindowExW` `STATIC` class with `WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | WS_DISABLED` and `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`, `SetWindowPos`, `ShowWindow`, `DestroyWindow`, `IsWindow`).
- **Win32 Fullscreen Overlay (`electron/services/overlay-window.ts`):** `user32.dll` (`GetWindowLongW`, `SetWindowLongW`, `SetWindowPos`) forcing `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` on a `580x310` transparent frameless `BrowserWindow`.
- **Win32 DWM Title Bar (`electron/native/title-bar.ts`):** `dwmapi.dll` `DwmSetWindowAttribute` (`20`/`19` immersive dark mode, `35` caption color, `36` text color) plus `nativeTheme` OS change tracking.
- **System Accent Color (`electron/ipc/settings-handlers.ts`):** `systemPreferences.getAccentColor()`.
- **AppUserModelId & Explorer Integration:** `app.setAppUserModelId('com.nosved.player')`, `shell.showItemInFolder`.
- **Cursor Polling (`electron/services/fullscreen-tracker.ts`):** `screen.getCursorScreenPoint()` polled every 100ms in fullscreen.

## 5. Current Automated Tests & Coverage

Located in `scripts/`:
- `test-shell.mjs` (`npm test` entry): runs 9 suites + launches Electron with `NOSVED_TEST_MODE=1`:
  1. `test-native-unit.mjs` (12 tests): mocked `NativePlayerService` lifecycle, concurrency, failure cleanup, shutdown races, IPC sender validation, payload safety.
  2. `test-playback-unit.mjs` (15 tests): mocked load, error handling, play/pause/seek/volume validation, EOF, event loop shutdown, sender validation.
  3. `test-rendering-unit.mjs` (5 tests): `NativeVideoWindow` mocked `user32`, `wid`/`vo=gpu` vs `vo=null`, video bounds IPC validation.
  4. `test-database-unit.mjs` (8 tests): real `winsqlite3.dll` schema V1/V2/V3, media CRUD, position persistence, recent ordering, disk persistence.
  5. `test-fullscreen-unit.mjs` (10 tests): `KeyF` shortcut, 5s timeout, child HWND styles, tab visibility, clearance geometry, scrubbing/interaction locks.
  6. `test-phase9-unit.mjs` (5 suites): V2 playlist CRUD/constraints, thumbnail key determinism, cache cleanup, real `libmpv` offscreen extraction on synthetic video, playlist EOF logic.
  7. `test-phase3-pipeline.ts` (24 checks via `tsx`): `MetadataService` priority queue, in-flight dedup, coalescing, black-frame fallback, shutdown, cache wipe.
  8. `test-theme-unit.mjs` (5 checks): theme defaults, DOM attributes, `winsqlite3` settings round-trip, Tailwind CSS build output check, DWM color conversions/FFI.
  9. `smoke-test-playback.mjs` & `smoke-test-rendering.mjs`: real Win64 `libmpv-2.dll` playback and Win32 parent/child HWND rendering with synthetic MP4s.
  10. `NOSVED_TEST_MODE=1` Electron launch: verifies `window.nosvedAPI`, sandbox isolation, React mount, `testNativeMpv`, `getPlayerStatus`, `getPlaybackStatus`, `setVideoBounds`, `isFullscreen`, `getLibrary`, `setTitleBarTheme`, and `nosved-thumb://` (note: in `test-shell.mjs` lines 150-385, `thumbnailProtocolTestResult` is collected in `main.ts` but not asserted in `test-shell.mjs`, and launching Electron GUI fails inside restricted sandboxes or when `ELECTRON_RUN_AS_NODE=1` is set).
- `test-packaged-app.mjs` (`npm run test:packaged`): verifies `out/win-unpacked/` layout, `resources/windows/x64/libmpv-2.dll`, `app.asar`, and `NOSVED_TEST_MODE=1` on the packaged binary.
- Standalone scripts: `smoke-test-mpv.mjs`, `test-phase2-thumbnails.mjs`, `test-player-reliability.mjs`, `test-thumb-pipeline.mjs`, `check-user-db.mjs`.

## 6. Target Tauri 2 + Rust Architecture Mapping

- **Tauri 2 Host (`src-tauri/`):** Replaces `electron/` with Rust `AppHandle`, `WebviewWindow` (main + `overlay`), Tauri `commands` + `events` (`emit` / `emit_to`), `tauri-plugin-dialog` (or `rfd`/Win32 dialogs), and custom URI protocol (`nosved-thumb`) or asset bridge.
- **Rust Backend Modules (proposed):**
  - `mpv` FFI module (`libloading` against `windows/x64/libmpv-2.dll`, safe wrapper around `mpv_handle`, dedicated event thread with `mpv_set_wakeup_callback` / non-blocking drain).
  - `win32` module (`windows-sys` or `windows` crate for child `STATIC` HWND, `WS_EX_NOACTIVATE` overlay window, DWM title bar attributes, cursor tracking, system accent color).
  - `db` module (`rusqlite` with bundled or `winsqlite3`-compatible SQLite opening existing `%APPDATA%\nosved-player-desktop\nosved_media.db` without schema breakage).
  - `metadata` module (async/background worker pool using dedicated offscreen `mpv` instance, replacing sync FS loops on main thread).
- **Frontend Compatibility Layer:** Preserve React 19 UI and hooks by providing a Tauri adapter implementing `window.nosvedAPI` (`src/types/electron.d.ts`) or incremental command shim during dual-target coexistence.

