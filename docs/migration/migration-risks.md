# Migration Risks & Mitigation Plan

## 1. Critical Rendering & Win32 HWND Risks

1. **WebView2 vs Native Child HWND Composition (`HIGH`)**
   - *Risk:* In Electron, `BrowserWindow` directly owns the client area and hosts `WS_CHILD` `STATIC` HWND cleanly in front of Chromium. In Tauri 2 on Windows, WebView2 creates its own child controller window (`Chrome_WidgetWin_0`) filling the client rect. Depending on z-order (`HWND_TOP` vs `HWND_BOTTOM`), WebView2 can occlude the `libmpv` child HWND or the `libmpv` child HWND can suffer resize flicker/black trails during window resize (`SetWindowPos` vs WebView2 resize).
   - *Mitigation:* Prototype and verify exact HWND hierarchy (`GetWindow` / `EnumChildWindows`) and `SWP_NOZORDER` / sibling z-order (`HWND_TOP`) in an isolated rendering spike before wiring full playback UI. Keep `WS_CLIPSIBLINGS | WS_CLIPCHILDREN` and test high-DPI (`125%`, `150%`, `200%`) bounds math (`rect * devicePixelRatio`).

2. **Secondary Fullscreen Overlay Click-Through & Focus Stealing (`HIGH`)**
   - *Risk:* Electron's `overlayWindow.setIgnoreMouseEvents(true, { forward: true })` forwards `mousemove` events even while ignoring clicks, allowing `FullscreenIslandOverlay` to wake/hover reliably. Tauri's `set_ignore_cursor_events(true)` uses Win32 `WS_EX_TRANSPARENT`, which on WebView2 does **not** forward `mousemove` events to the overlay DOM while click-through is active, meaning mouse-enter on the island pill would never fire!
   - *Mitigation:* Either (a) keep `fullscreen-tracker` cursor polling in Rust hit-testing the compact `580x310` overlay rect (or specifically the pill/popover bounds) and toggling `set_ignore_cursor_events(false/true)` from Rust, OR (b) use Win32 `WM_NCHITTEST` subclassing / `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` on the overlay HWND. Must be verified explicitly on Windows 10 and 11.

3. **Fullscreen + Minimize/Restore Races (`MEDIUM`)**
   - *Risk:* Minimizing or restoring while fullscreen, or display DPI/monitor hot-plug changes, can detach or mis-position `NativeVideoWindow` or `NativeOverlayWindow`.
   - *Mitigation:* Mirror Electron's `minimize`/`restore`/`resize`/`move`/`ScaleFactorChanged` hooks in Rust `on_window_event` and verify `IsWindow(child_hwnd)` before every `SetWindowPos` / `ShowWindow`.

## 2. Native `libmpv` FFI & Concurrency Risks

4. **`mpv_get_property_string` Memory Leaks & Pointer Lifetime (`HIGH`)**
   - *Risk:* In Rust, `mpv_get_property_string` returns a heap-allocated `*mut c_char` that MUST be copied to `String` and freed via `mpv_free`. Also, `mpv_event` pointers returned by `mpv_wait_event` are only valid until the next `mpv_wait_event` call on the same handle.
   - *Mitigation:* Encapsulate all `mpv_*` calls inside a single audited `mpv_ffi` module with RAII wrappers (`MpvString` calling `mpv_free` on `Drop`), zero raw pointer leakage across Tauri IPC, and a single owner thread per `mpv_handle`.

5. **Shutdown Deadlocks & Init Cancellation Races (`MEDIUM`)**
   - *Risk:* Calling `mpv_terminate_destroy` while another thread is blocked in `mpv_wait_event(ctx, -1)` or concurrently calling `mpv_initialize` can deadlock or crash.
   - *Mitigation:* Use an atomic shutdown flag + `mpv_wakeup(ctx)` to unblock the event thread, join the event thread cleanly before calling `mpv_terminate_destroy`, and guard lifecycle state transitions with a mutex/state machine matching `NativePlayerService`.

6. **Settings Divergence in `libmpv` Options (`LOW-MEDIUM`)**
   - *Risk:* `AppSettings` defines `hardwareDecoding`, `videoOutput`, `audioNormalization`, `deinterlace`, `customMpvOptions`, `preferAudioLanguage`, `autoPlayNext`, `rememberVolume`, `defaultVolume`, while Electron `NativePlayerService` hardcodes `vo='gpu'` and doesn't apply several of them.
   - *Mitigation:* Preserve exact current behavior first during migration parity, then wire unimplemented settings intentionally without silently changing defaults.

## 3. Protocol, Drag-Drop & Data Migration Risks

7. **`nosved-thumb://` Custom Protocol on Windows WebView2 (`HIGH`)**
   - *Risk:* On Windows WebView2, custom URI schemes registered via Tauri (`nosved-thumb://...`) are mapped by WebView2 to `http://nosved-thumb.localhost/<path>` (unlike Electron's `nosved-thumb://<hash>`), and `FloatingIsland.tsx` / `VideoThumbnail.tsx` currently hardcode `nosved-thumb://${cleanKey}` (and `nosved-thumb://${thumbnailKey}/`).
   - *Mitigation:* Configure Tauri custom protocol `nosved-thumb` AND normalize thumbnail URLs in one small helper (or intercept both `nosved-thumb://` and `http://nosved-thumb.localhost/` in CSP + `img-src`), verifying `<img src>` loads cached JPEGs in both dev and release builds.

8. **Drag-and-Drop File Paths (`MEDIUM`)**
   - *Risk:* `PlaylistsView.tsx` uses `window.nosvedAPI.getPathForFile(file)` backed by Electron `webUtils.getPathForFile`. WebView2 DOM `DataTransfer.files` does **not** expose full local filesystem paths for security reasons.
   - *Mitigation:* Subscribe to Tauri's native window `onDragDropEvent` (`paths: string[]`) and route dropped paths into the playlist drop handler cleanly without breaking UI drag styling.

9. **SQLite Database Path & Schema Preservation (`HIGH`)**
   - *Risk:* Tauri uses `bundle.identifier` (e.g. `com.nosved.player`) for `app_data_dir()`, which resolves to `%APPDATA%\com.nosved.player` instead of Electron's `%APPDATA%\nosved-player-desktop`, risking apparent data loss of existing `nosved_media.db` and `thumbnails/`.
   - *Mitigation:* Explicitly resolve `%APPDATA%\nosved-player-desktop` (or migrate/fall back cleanly if absent) so existing `nosved_media.db` (V1-V3) and `thumbnails/` remain immediately accessible.

10. **Missing `PRAGMA foreign_keys = ON` in Existing DB (`LOW`)**
    - *Risk:* Existing DB relies on manual `DELETE FROM playlist_items` rather than SQLite cascade enforcement. Enabling `PRAGMA foreign_keys = ON` on a legacy DB with any orphaned rows could expose constraint failures on unrelated updates.
    - *Mitigation:* Preserve manual transactional deletes or audit orphan cleanup before enabling `PRAGMA foreign_keys = ON`.

## 4. Packaging, Security & Test Parity Risks

11. **Dual-Runtime Coexistence & Asset Bundling (`MEDIUM`)**
    - *Risk:* `windows/x64/libmpv-2.dll` (~115MB) must remain untouched in-place while being accessible to both Electron dev/build and Tauri dev/bundle (`resources` in `tauri.conf.json`).
    - *Mitigation:* Reference `../windows/x64/libmpv-2.dll` in Tauri bundle resources and resolve relative to `exe`/resource dir in Rust without moving/copying tracked files in Git.

12. **Automated Test Parity (`MEDIUM`)**
    - *Risk:* Current `scripts/test-shell.mjs` tests Electron `NOSVED_TEST_MODE=1` and `koffi` bindings. Removing or breaking them violates coexistence rules.
    - *Mitigation:* Keep all existing Electron tests intact; add independent Rust `cargo test` unit/integration suites (FFI safety, SQLite V1-V3 migration round-trips, metadata worker queue, Win32 bounds math) plus Tauri shell verification.

