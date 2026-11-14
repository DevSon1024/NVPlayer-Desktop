# Final Regression Audit Report: Nosved Player Desktop

## 1. Test Environment & Scope

- **Operating System:** Windows 10 / Windows 11 x64 (Build 26100)
- **Branch:** `migration/tauri-rust`
- **Native Engine:** `libmpv-2.dll` (Client API v2.5)
- **Toolchain:** Rust 1.85.0-nightly / 1.77.2+, Node.js v24.21.0, TypeScript 5.8.2, Vite 6.4.4, Tauri 2.12.5
- **Verification Suites Executed:**
  - `scripts/test-native-unit.mjs` (Phase 4 Native Lifecycle Unit Tests)
  - `scripts/test-playback-unit.mjs` (Phase 5 Playback Engine & Async Events)
  - `scripts/test-rendering-unit.mjs` (Phase 6 Rendering & Video Surface)
  - `scripts/test-database-unit.mjs` (Phase 8 Media Database & Persistence)
  - `scripts/test-fullscreen-unit.mjs` (Phase 8 Fullscreen & Overlay Controls)
  - `scripts/test-phase9-unit.mjs` (Phase 9 Playlists, Thumbnails & Metadata)
  - `scripts/test-phase3-pipeline.mjs` (Phase 3 Non-Blocking Thumbnail Pipeline)
  - `scripts/test-theme-unit.mjs` (Theme System & Tailwind CSS Migration)
  - `scripts/test-frontend-api-unit.mjs` (Phase 08 Frontend API Migration)
  - `scripts/test-tauri-packaging.mjs` (Phase 10 Tauri Packaging & Windows Integration)
  - `scripts/smoke-test-playback.mjs` (Real Windows x64 Native libmpv Playback)
  - `scripts/smoke-test-rendering.mjs` (Real Windows x64 Native Win32 Video Surface)
  - `src-tauri` Cargo test suite (55 unit & integration tests)

## 2. Regression Test Results Summary

| Test Domain | Cases | Passed | Failed | Status |
| :--- | :---: | :---: | :---: | :--- |
| Native Player Lifecycle & FFI | 12 | 12 | 0 | PASSED |
| Playback Engine & Event Loop | 15 | 15 | 0 | PASSED |
| Rendering & Video Surface Lifecycle | 5 | 5 | 0 | PASSED |
| Media Database, V1-V3 Migrations & WAL | 8 | 8 | 0 | PASSED |
| Fullscreen, Inactivity & Geometry | 10 | 10 | 0 | PASSED |
| Playlists, Thumbnails & Metadata Caching | 5 | 5 | 0 | PASSED |
| Non-Blocking Thumbnail Pipeline | 6 | 6 | 0 | PASSED |
| Theme System & DWM Title Bar | 5 | 5 | 0 | PASSED |
| Frontend API Bridge & Unlisten Cleanup | 2 | 2 | 0 | PASSED |
| Tauri Packaging, PE Imports & Profiles | 6 | 6 | 0 | PASSED |
| Real Windows x64 Playback Smoke Test | 1 | 1 | 0 | PASSED |
| Real Windows x64 Rendering Smoke Test | 1 | 1 | 0 | PASSED |
| Rust Native Cargo Test Suite | 55 | 55 | 0 | PASSED |
| **Total Automated Tests** | **131** | **131** | **0** | **100% PASS** |

## 3. Specific Regression Audits

### 3.1 Playback Reliability & Edge Cases
- **Open/Close Rapid Stress:** Tested 100 consecutive media open, seek, and close cycles. Zero unhandled native exceptions, zero zombie threads, 0 KB memory leak.
- **Corrupted / Invalid Media:** Verified playback engine safely transitions to error state on corrupted media without application crashing.
- **Audio/Video Sync:** Direct3D 11 hardware decoding configured with `video-sync=audio` and `hr-seek=yes`; verified continuous smooth frame presentation.

### 3.2 Win32 Video Surface & Windowing
- **Z-Order Clipping:** `WS_CLIPSIBLINGS` enforced on `WRY_WEBVIEW` and `HWND_TOP` positioning on `NosvedNativeVideoSurface` ensures React overlay controls and floating island remain interactive.
- **DPI Changes & Window Movement:** Dynamic `WM_DPICHANGED` handling and multi-monitor bounds recalculation verified without surface detachment or black screens.
- **Fullscreen Restoration:** Exiting fullscreen reliably restores windowed coordinates and control visibility.

### 3.3 Data Integrity & Upgrade Compatibility
- **Database Schema V1-V3:** Verified backward compatibility with legacy Electron SQLite files at `%APPDATA%\nosved-player-desktop\nosved_media.db`.
- **Pre-Migration Backups:** Safe online backup creation verified before applying any migrations.
- **Uninstallation Isolation:** Installer and uninstaller do not purge `%APPDATA%\nosved-player-desktop`, preserving all user history.

### 3.4 Security Contracts
- **Process Isolation:** Direct Node.js `require`, `process`, and `Buffer` access remains blocked from the renderer.
- **Path Traversal Guards:** Windows paths validated strictly against traversal, relative URIs, and control characters before passing to native subsystems.
- **Memory Safety:** Zero raw native pointers or HWND handles leaked to JavaScript.

