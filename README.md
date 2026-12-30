# Nosved Player Desktop

**Nosved Player Desktop** is a native Windows x64 media player built in **pure Rust**, **Slint**, and **libmpv** — with **zero embedded browser runtime** (no Electron, no WebView2).

---

## Architecture

- **UI Layer:** [Slint](https://slint.dev/) declarative `.slint` components (`src-tauri/ui/`) styled with Windows 11 Fluent Design tokens (Dark, Light, AMOLED).
- **Video Engine:** Native `libmpv-2.dll` (`D3D11VA` zero-copy hardware decoding, `vo=gpu`, bilinear scalers, capped `32 MiB / 16 MiB` demuxer cache) embedded in a Win32 child HWND.
- **Library & Persistence:** SQLite (`rusqlite`) storing library root folders, metadata/thumbnail cache, watch history, playlists, and settings, backed by a live filesystem scanner and background thumbnail hydrator.
- **Windows Integration:** Native DWM title bar theming, `ITaskbarList2` fullscreen taskbar hiding, single-instance Win32 mutex, hardware media keys (`WM_HOTKEY` / `WM_APPCOMMAND`), and Windows Default Video Player registration.

---

## Build & Run Commands

### Prerequisites
- Rust 1.77+ (`x86_64-pc-windows-msvc`)
- Visual Studio C++ Build Tools & Windows SDK
- `windows/x64/libmpv-2.dll` present on disk

### Development & Testing
```powershell
# Run the native Rust + Slint app
cargo run --manifest-path src-tauri/Cargo.toml

# Typecheck / compile check
cargo check --manifest-path src-tauri/Cargo.toml

# Run all Rust unit & native libmpv tests
cargo test --manifest-path src-tauri/Cargo.toml

# Build optimized release binary & stage portable output
powershell -ExecutionPolicy Bypass -File scripts/build-release.ps1
```

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Space` | Play / Pause |
| `Left` / `Right` | Seek -5s / +5s |
| `M` | Mute / Unmute |
| `F` / `F11` | Toggle Fullscreen |
| `Esc` | Close modal or exit Fullscreen |
| `Backspace` | Return from Player view |
| `Alt+Enter` | Open Media Properties |
| `Ctrl+F` | Global Search (Videos, Folders, Playlists) |
| `Ctrl+U` | Open Network Stream / URL (`yt-dlp` / HLS / RTSP) |
| `Ctrl+B` | Collapse / Expand Sidebar |
