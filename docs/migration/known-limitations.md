# Known Limitations & Platform Constraints

## 1. Scope & Purpose

This document outlines the known technical constraints, platform dependencies, and architectural boundaries of Nosved Player Desktop under the Tauri 2 + Rust architecture.

## 2. Platform Constraints

### 2.1 Operating System Compatibility
- **Target OS:** Windows 10 (Version 1809+ / Build 17763+) and Windows 11 x64.
- **Legacy OS:** Windows 7, 8, and 8.1 are unsupported due to Microsoft Edge WebView2 and modern Win32 DWM API requirements.
- **Architecture:** Windows x64 only. 32-bit x86 and ARM64 Windows targets require native compilation of `libmpv-2.dll` and are not bundled in this release.

### 2.2 System WebView2 Dependency
- The application relies on the evergreen Microsoft Edge WebView2 runtime.
- On Windows 10 and 11, WebView2 is pre-installed as an OS component.
- The NSIS installer configures a silent bootstrapper download fallback for older installations lacking WebView2.

### 2.3 Direct3D 11 & GPU Acceleration
- Hardware-accelerated decoding and Direct3D 11 output require GPU driver support for DirectX 11.
- In virtual machines or headless server environments lacking DirectX 11 drivers, libmpv automatically falls back to software rendering (`vo=null` or software shaders), which increases CPU usage.

## 3. Native Integration Behaviors

### 3.1 Win32 Child Window Z-Order
- The native video surface is a Win32 child window (`NosvedNativeVideoSurface`) embedded inside the Tauri top-level window.
- Because Win32 child windows always draw on top of their parent client rect unless clipped, Tauri's `WRY_WEBVIEW` enforces `WS_CLIPSIBLINGS`, and the video surface bounds are dynamically synchronized via `window_set_video_bounds` to prevent occlusion of navigation headers and drawer menus.

### 3.2 Offline Media Scanning
- Offscreen thumbnail generation uses offscreen `libmpv` instances in a bounded worker pool (2 workers).
- Batch importing hundreds of 4K / 8K files concurrently may saturate disk I/O; the thumbnail queue automatically serializes and prioritizes active viewport requests over background tasks.

## 4. Planned Future Enhancements
- Hardware decoding support for AV1 10-bit HDR on supported GPUs.
- Native system tray minimize support.
- Windows Media Control Integration (System Media Transport Controls / SMTC).

