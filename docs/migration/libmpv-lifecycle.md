# `libmpv` Lifecycle & FFI Analysis

## 1. Native Binary & Binding Layer (`electron/native/mpv-bindings.ts`)

- **Native Assets (`windows/x64/`):**
  - `libmpv-2.dll` (runtime C-ABI binary, untracked by Git, packaged into `resources/windows/x64/libmpv-2.dll` via `electron-builder` `extraResources`)
  - `libmpv.dll.a`, `include/mpv/client.h`, `render.h`, `render_gl.h`, `stream_cb.h`
- **Resolution Order (`resolveLibmpvPath`):**
  1. Explicit `appRoot/windows/x64/libmpv-2.dll`
  2. `process.resourcesPath/windows/x64/libmpv-2.dll` (packaged)
  3. `process.cwd()/windows/x64/libmpv-2.dll` (dev)
  4. Relative fallback `../../windows/x64/libmpv-2.dll`
- **Bound C Functions (`getMpvFunctions` via `koffi`):**
  - `mpv_client_api_version`, `mpv_create`, `mpv_initialize`, `mpv_terminate_destroy`, `mpv_error_string`
  - `mpv_command`, `mpv_command_async`
  - `mpv_set_property_string`, `mpv_get_property_string`, `mpv_free`
  - `mpv_wait_event`, `mpv_wakeup`, `mpv_set_wakeup_callback`
  - `mpv_observe_property`, `mpv_unobserve_property`
- **Struct Decoders:** `mpv_event` (`event_id`, `error`, `reply_userdata`, `void *data`) and `mpv_event_end_file` (`reason`, `error`, `playlist_entry_id`, `playlist_insert_id`, `playlist_insert_num_entries`).

## 2. Primary Playback Instance (`NativePlayerService` in `electron/native/player-service.ts`)

### State Machine
`uninitialized` -> `initializing` -> `initialized` (or `failed`) -> `shutting-down` -> `shutdown` (re-initializable).

### Initialization Sequence
1. Serializes concurrent callers on `this.initPromise`; rejects if `state === 'shutting-down'`.
2. Loads `libmpv-2.dll` and checks `mpv_client_api_version() >> 16 === 2`.
3. Calls `mpv_create()` -> `allocatedHandle`. Checks `cancelInitRequested` before proceeding.
4. Pre-initialization properties:
   - If valid `videoWindowHwnd` is set: `wid = String(hwnd)`, `vo = 'gpu'`.
   - Else fallback (used in headless unit/smoke environments): `vo = 'null'`.
   - `idle = 'yes'`, `input-default-bindings = 'no'`, `input-vo-keyboard = 'no'`, `input-cursor = 'yes'`.
5. Calls `mpv_initialize(handle)`. On `< 0`, calls `mpv_terminate_destroy` and transitions to `failed`.
6. Registers property observations (`MPV_FORMAT.NONE = 0`):
   - `1: pause`, `2: time-pos`, `3: duration`, `4: volume`, `5: eof-reached`, `6: dwidth`, `7: dheight`, `8: mute`, `9: fullscreen`.
7. Executes `['keybind', 'MBTN_LEFT_DBL', 'cycle fullscreen', null]` so double-clicking inside the video HWND triggers `fullscreen` property changes (`userdata = 9`), mapped to `window:video-double-clicked`.
8. Starts 100ms event-drain timer (`mpv_wait_event(handle, 0)` loop) + 250ms `time-pos` polling timer while `mediaState === 'playing'`.

### Notable Audit Observations on Settings & Lifecycle
- `AppSettings` exposes `hardwareDecoding`, `videoOutput`, `audioNormalization`, `deinterlace`, `customMpvOptions`, and `preferAudioLanguage` in `src/types/settings.ts`, but `NativePlayerService.initialize()` currently hardcodes `vo = 'gpu'` and does not yet read those settings from `MediaDatabase`.
- `safeGetMpvPropertyString` relies on `koffi`'s automatic string marshaling without calling `mpv_free` directly (note: in Rust FFI, string pointers returned by `mpv_get_property_string` MUST be copied and explicitly freed with `mpv_free`).
- Shutdown (`shutdown()`): sets `isShuttingDown = true`, stops both intervals, awaits any in-flight `initPromise`, drains pending events with timeout `0`, calls `mpv_terminate_destroy`, and emits an `idle` reset snapshot.

### Playback, Track & Capture Commands
- **Load:** validates extension against `SUPPORTED_VIDEO_EXTENSIONS` (`.mp4`, `.mkv`, `.avi`, `.mov`, `.webm`, `.flv`, `.ts`, `.m4v`) and `fs.existsSync`, auto-initializes if needed, executes `['loadfile', path, 'replace', null]`.
- **Transport:** `pause` property (`yes`/`no`), `['seek', pos, 'absolute', null]`, `volume` (`0..100`), `mute` (`yes`/`no`), `speed` (`0.1..10.0`).
- **Frame Stepping & Capture:** `['frame-step', null]`, `['frame-back-step', null]` (preferring `mpv_command_async`), `['screenshot-to-file', outputPath, 'video', null]` writing PNG into `Pictures/Nosved Player`.
- **Tracks & Sync:** reads `track-list/count` and per-index `type`, `id`, `title`, `lang`, `codec`, `selected`, `default`; mutates `aid`, `sid`, `sub-visibility`, `['sub-add', path, 'select', null]`, `sub-delay`, `sub-font-size`, `sub-color`, `audio-delay`.

## 3. Offscreen Metadata & Thumbnail Instance (`MetadataService` in `electron/native/metadata-service.ts`)

- Runs a prioritized (`priority 1` on-demand, `priority 2` bulk), `maxConcurrency = 1` worker queue with in-flight deduplication (`filePath:cacheKey`) and pending job coalescing.
- Spawns a **short-lived, isolated `mpv_create()` context per uncached job**:
  - `vo = 'image'`, `vo-image-outdir = tempDir` (`nv-meta-*`), `vo-image-format = 'jpeg'`, `vo-image-jpeg-quality = '85'`, `ao = 'null'`, `pause = 'yes'`, `audio = 'no'`, `sub = 'no'`, `hwdec = 'no'`, `demuxer-max-bytes = '10485760'`.
  - Waits non-blockingly (polling `mpv_wait_event(ctx, 0)` every 20ms, max 800ms) for `FILE_LOADED` or `duration`.
  - Strategy `smart`: checks for embedded albumart (`albumart=yes` or `image=yes` video track), else seeks to `5%` (`absolute-percent`), runs `frame-step`, validates JPEG via `inspectJpegFile` (SOI/SOF dimensions + brightness check via `nativeImage` or size heuristic), and retries at `10%` / `15%` (or `+10%` for `frame_position`) if black frame detected.
  - Copies validated JPEG to `thumbnails/<sha256>.jpg`, reads `dwidth`/`dheight`/`video-codec`/`audio-codec`/`container-fps`/`duration`, terminates `ctx`, and deletes `tempDir`.

## 4. Target Rust Architecture

- Bind `libmpv-2.dll` dynamically via `libloading` using headers in `windows/x64/include/mpv/` as the ABI truth.
- Wrap `mpv_handle` in a `Send`-guarded owner struct with explicit `Drop` calling `mpv_terminate_destroy`, `CStr` conversion + mandatory `mpv_free` for every `mpv_get_property_string` / `mpv_event` cleanup.
- Replace JS `setInterval(..., 100)` polling with a dedicated Rust worker thread driven by `mpv_set_wakeup_callback` + `mpv_wait_event(ctx, -1)` (or bounded wait) and an explicit shutdown wakeup (`mpv_wakeup`) to prevent teardown deadlocks.
- Move `MetadataService` offscreen extraction onto a dedicated Rust async/blocking thread pool (`tokio::task::spawn_blocking` or single-worker channel) so UI and main IPC remain strictly non-blocking.

