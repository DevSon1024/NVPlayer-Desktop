Based on your **NVPlayer-Desktop** repository structure (Tauri v2 + Rust + React/TypeScript + `libmpv`), items clearly backed by existing modules are pre-checked `[x]`, while missing features and cross-platform (Linux/macOS) requirements are left unchecked `[ ]`.

---

### 1. Required Pages, Views & Modals

* [x] **Home / Dashboard View:** Entry view (`HomeView.tsx`) for quick access and continue watching.
* [x] **Media Library View:** Local media browsing (`LibraryView.tsx`) with thumbnails (`VideoThumbnail.tsx`) and metadata indexing (`metadata/extractor.rs`).
* [x] **Recent / Watch History View:** Dedicated history view (`RecentView.tsx`) backed by SQLite (`db/service.rs`).
* [x] **Playlists View & Modals:** Playlist management (`PlaylistsView.tsx`, `PlaylistModals.tsx`).
* [x] **Main Video Player View:** Full playback surface (`PlayerView.tsx`) with custom scrubber (`M3GappedScrubber.tsx`), floating islands (`FloatingIsland.tsx`, `FullscreenFloatingIsland.tsx`), and frame capture (`FrameCaptureModal.tsx`).
* [x] **Audio & Subtitle Track Modal:** Track selection and configuration (`AudioSubtitleModal.tsx`).
* [x] **Settings View:** Preferences panel (`SettingsView.tsx`) persisted via `useAppSettings.ts`.
* [x] **Diagnostics / Debug View:** Diagnostics backend (`commands/diagnostics.rs`, `tauriDiagnostics.ts`).
* [x] **Open Network Stream / URL Modal:** Input dialog for direct URLs (HLS, DASH, RTSP, HTTP) or `yt-dlp` streams.
* [ ] **Media Info / Properties Modal:** Detailed codec, bitrate, HDR/color space, frame rate, and stream inspector.
* [ ] **Global Search & Filter Overlay:** Instant search across library, folders, and playlists (`Ctrl+F` / `Cmd+F`).
* [ ] **Keyboard Shortcuts Cheatsheet / Remapper:** View and customize desktop hotkeys inside Settings.



---

### 2. App & UI States

* [ ] **Empty Library State:** First-run state with "Add Folder" / "Open File" / "Drag & Drop videos here" actions.
* [ ] **Empty Playlists / History / Search States:** Clear zero-data prompts with reset or creation CTAs.
* [ ] **Missing / Moved File State:** Graceful handling when a library or history entry's file path no longer exists on disk (with "Locate File" or "Remove" options).
* [ ] **Library Scanning / Indexing State:** Non-blocking progress indicator while scanning folders and generating thumbnails.
* [ ] **Playback Error State:** Actionable overlay for corrupt files, missing `libmpv` libraries, or network timeouts (with Retry / Switch HW-SW Decoder).
* [ ] **Buffering & Seeking State:** Subtle indicator for network streams or heavy 4K/HDR seeks.
* [ ] **Playback Ended State:** Auto-play next countdown, Replay, or return to library.
* [ ] **Drag-and-Drop Hover State:** Visual drop-zone overlay when dragging video files, folders, or external `.srt`/`.ass` subtitles onto the window.

---

### 3. Desktop Player Controls & Interactions

* [x] **Custom Title Bar & Window Controls:** Frameless/custom chrome (`windows/title_bar.rs`).
* [x] **Native & Custom Context Menus:** Right-click menus (`windows/video_context_menu.rs`, `ContextMenu.tsx`).
* [x] **Cursor Auto-Hide in Fullscreen:** Idle cursor tracking (`windows/cursor_tracker.rs`).
* [x] **Hardware Media Keys:** Play/Pause/Next/Prev key capture (`windows/media_keys.rs`).
* [x] **Frame-by-Frame Capture:** Screenshot/frame export (`FrameCaptureModal.tsx`).
* [ ] **Full Desktop Hotkey Suite:** Space (Play/Pause), Arrows (Seek/Volume), `F` (Fullscreen), `M` (Mute), `,`/`.` (Frame step), `[`/`]` (Speed), `Z`/`Shift+Z` (Sub delay), `A` (A-B Loop), `P` (Mini-player).
* [ ] **Mouse Interactions:** Scroll wheel for volume/seek, double-click for fullscreen, middle-click for pause, `Ctrl+Scroll` for zoom/pan.
* [ ] **Mini-Player / Always-on-Top Mode:** Compact floating window that stays above other desktop apps.
* [ ] **Chapter Markers & Seekbar Thumbnail Previews:** Hovering the scrubber shows frame previews and chapter titles.



---

### 4. OS Integration (Windows 11, Linux, macOS)

* [x] **Win32 Native Video Surface & Overlay:** Embedded `libmpv` HWND surface (`windows/video_surface.rs`, `windows/overlay_window.rs`) and `windows/x64` `libmpv` headers/libs.


* [ ] **Single-Instance & CLI Argument Handling:** Opening a file from Explorer/Finder/terminal routes to the already-running window instead of spawning duplicates.
* [ ] **OS File Associations:** Register `.mp4`, `.mkv`, `.webm`, `.avi`, `.mov`, etc. ("Open With" and default app support).
* [ ] **Power / Sleep Inhibition:** Prevent display sleep and screensaver while a video is actively playing (and release lock when paused).
* [ ] **Windows 11 Specifics:**
* [ ] **SMTC (System Media Transport Controls):** Lock screen and taskbar flyout controls + album/thumbnail art.
* [ ] **Taskbar Progress & Thumbnail Toolbar:** Playback progress bar on the taskbar icon and hover play/pause buttons.
* [ ] **Hardware Decoding:** `d3d11va` / `dxva2` with HDR passthrough (`vo=gpu-next`).


* [ ] **Linux Specifics (X11 & Wayland):**
* [ ] **Native Surface Embedding:** Abstract `src-tauri/src/windows/` into a cross-platform `platform/` module supporting X11 (`wid`) and Wayland/OpenGL render context (`mpv_render_context`).
* [ ] **MPRIS D-Bus Integration:** Native GNOME/KDE media controls and lock-screen widget.
* [ ] **Hardware Decoding:** `vaapi` (Intel/AMD) and `nvdec` (NVIDIA).
* [ ] **Library Bundling:** Link system `libmpv.so` or bundle inside AppImage/Flatpak.


* [ ] **macOS Specifics:**
* [ ] **Native Surface Embedding:** `NSView` / Metal / OpenGL layer for `libmpv` behind the Tauri WebView.
* [ ] **Native Menu Bar & Apple Events:** macOS top menu bar (`File`, `Playback`, `Audio`, `Subtitles`) and `NSApplication` open-file events.
* [ ] **Now Playing Integration:** macOS Control Center and Touch Bar / media key integration.
* [ ] **Hardware Decoding:** `videotoolbox` and universal (`arm64` + `x86_64`) `libmpv.dylib` bundling.



---

### 5. Packaging, Performance & Distribution

* [x] **SQLite Local Persistence:** Structured database schema and tests (`db/schema.rs`, `db/tests.rs`).
* [x] **Performance Benchmarking:** Baseline and memory profiling docs (`docs/performance/`).
* [ ] **Windows Installers:** MSI / NSIS installer via Tauri bundler with `libmpv-2.dll` bundled.
* [ ] **Linux Packages:** `.AppImage`, `.deb`, `.rpm`, or Flatpak manifest.
* [ ] **macOS Distribution:** `.dmg` bundle, code signing, and Apple notarization.
* [ ] **Auto-Updater:** Tauri updater plugin (`tauri-plugin-updater`) pointing to GitHub Releases.