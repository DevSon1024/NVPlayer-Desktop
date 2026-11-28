# Win32 Rendering, HWND Ownership & Overlay Analysis

## 1. Main Window HWND Acquisition (`electron/main.ts`)

- Electron obtains the Win32 `HWND` via:
  ```ts
  const nativeHwnd = mainWindow.getNativeWindowHandle().readBigInt64LE();
  ```
- On Windows x64, `getNativeWindowHandle()` returns an 8-byte little-endian `Buffer` containing the `HWND` of the top-level Chromium `BrowserWindow`.
- The same `readBigInt64LE()` pattern is used in `electron/native/title-bar.ts` (for DWM attributes) and `electron/services/overlay-window.ts` (for `WS_EX_NOACTIVATE`).

## 2. Parent-Child Video Surface Relationship (`electron/native/video-window.ts`)

- `NativeVideoWindow` binds `user32.dll` (`CreateWindowExW`, `DestroyWindow`, `SetWindowPos`, `ShowWindow`, `IsWindow`) via `koffi`.
- On main window creation (`electron/main.ts:118-131`), `videoWindow.create(nativeHwnd)` creates a Win32 `STATIC` child window:
  - **Parent:** `hWndParent = mainWindow HWND`
  - **Class / Name:** `'STATIC'`, `'NosvedNativeVideoSurface'`
  - **Window Style (`dwStyle`):** `WS_CHILD | WS_CLIPSIBLINGS | WS_CLIPCHILDREN | WS_DISABLED` (`0x46000000 | 0x08000000`)
  - **Extended Style (`dwExStyle`):** `WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` (`0x08000020`)
  - **Initial State:** `SW_HIDE`, `0x0` bounds.
- `childHwnd` is passed to `playerService.setVideoWindowHwnd(childHwnd)`, which sets libmpv `wid = String(childHwnd)` and `vo = 'gpu'` before `mpv_initialize`.
- **Why `WS_DISABLED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`:** Prevents the child `STATIC` HWND from stealing keyboard focus or intercepting standard mouse events away from the React DOM container (`#nosved-video-viewport`) in windowed mode. (Note: `mpv` still binds `MBTN_LEFT_DBL` on its internal swapchain/cursor hook when `input-cursor=yes`, producing `window:video-double-clicked`.)
- **Geometry Synchronization:**
  - `src/hooks/useFullscreen.ts` and `src/components/PlayerView.tsx` measure `videoViewportEl.getBoundingClientRect()`, multiply by `window.devicePixelRatio || 1`, and invoke `window.nosvedAPI.setVideoBounds({ x, y, width, height, visible })`.
  - Sync triggers on `ResizeObserver`, `window.resize`, `matchMedia` DPR changes, `window:restored`, double `requestAnimationFrame` on tab/modal/fullscreen transitions, and sets `visible: false` on minimize or non-player tabs.
  - `NativeVideoWindow.setBounds` calls `SetWindowPos(..., SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS)`.

## 3. Fullscreen, Floating Island & Win32 Airspace Occlusion

- **The Airspace Problem:** A native Direct3D `WS_CHILD` HWND owned by the main `HWND` renders in front of Chromium/WebView2 DOM layers within its bounding rect. Any HTML overlay rendered inside the main window over the video rectangle is occluded by the child HWND.
- **Windowed & Non-Player Mode (`FloatingIsland.tsx`):**
  - Rendered as a regular HTML `<aside>` mini-player on non-player tabs while media is loaded (`showHoverIsland`). Since `videoWindow` is hidden (`visible: false`) on non-player tabs, no airspace conflict occurs.
- **Windowed Player Controls (`PlayerView.tsx`):**
  - The `#nosved-video-viewport` container sits strictly *above* the docked bottom control bar and *beside* any docked `AudioSubtitleModal` (`modalDock: 'left' | 'right'`), so controls never overlap the native child HWND rect.
- **Fullscreen Mode (`NativeOverlayWindow` in `electron/services/overlay-window.ts`):**
  - Video viewport expands full-bleed (`inset-0 w-full h-full`) across the monitor.
  - To float `FullscreenFloatingIsland` over full-bleed Direct3D video without shrinking video bounds, Electron creates a **second transparent, frameless `BrowserWindow`** (`?window=overlay`):
    - **Dimensions:** `580 x 310` logical px, centered horizontally at the bottom of the active display (`screen.getDisplayMatching(mainWindow.getBounds())`).
    - **Window Flags:** `transparent: true`, `backgroundColor: '#00000000'`, `frame: false`, `hasShadow: false`, `skipTaskbar: true`, `focusable: false`, `alwaysOnTop: true` (`'pop-up-menu'` level).
    - **Win32 Extended Style Enforcement:** `GWL_EXSTYLE |= WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` + `SWP_FRAMECHANGED`, preventing clicks on the island from activating the overlay window or popping up the Windows taskbar over fullscreen video.
    - **Transparent Root CSS (`src/main.tsx`, `index.html`, `src/index.css`):** Forces `background: transparent !important` on `html.overlay-window-html`, `body`, and `#root`.
    - **Dynamic Click-Through:** Defaults to `setIgnoreMouseEvents(true, { forward: true })`. When the pointer enters/focuses the island in `FullscreenIslandOverlay.tsx`, it calls `setOverlayIgnoreMouse(false)` + `notifyOverlayInteraction(true)`, switching back to `(true, true)` on mouse leave/blur.
    - **Activity Wakeup:** `fullscreen-tracker.ts` polls `screen.getCursorScreenPoint()` every 100ms while fullscreen and emits `window:user-active` when the cursor moves inside main window bounds (+20px margin). Overlay `mousemove` throttled at 150ms also emits `overlay:user-activity`.

## 4. Native Title Bar Integration (`electron/native/title-bar.ts`)

- Uses `dwmapi.dll` `DwmSetWindowAttribute` on the main `HWND`:
  - `DWMWA_USE_IMMERSIVE_DARK_MODE` (`20`) with fallback to `19`
  - `DWMWA_CAPTION_COLOR` (`35`) with `COLORREF` (`0x00BBGGRR`)
  - `DWMWA_TEXT_COLOR` (`36`) with `COLORREF`
- Color presets (`TITLE_BAR_COLORS`): `dark` (`#12141a` / `#e2e2e9`), `amoled` (`#000000` / `#ffffff`), `light` (`#f8fafc` / `#0f172a`).
- Tracks `nativeTheme.on('updated')` to auto-reapply when `themeMode === 'system'`.

## 5. Target Tauri 2 / WebView2 Mapping & Implications

- **Main HWND in Tauri 2:** Obtain directly via `window.hwnd()` (via `raw-window-handle` / `tauri::WebviewWindow::hwnd()` on Windows) without `Buffer` bit-reading.
- **Child HWND Hosting:** Notice a critical WebView2 architectural difference: in Tauri/Wry on Windows, the WebView2 controller hosts its own child `Chrome_WidgetWin_0` covering the Tauri window client area. Creating a `WS_CHILD` `STATIC` HWND directly under the top-level `HWND` requires either:
  1. Parenting/z-ordering the video HWND properly relative to WebView2's `HWND` (with `WS_CLIPSIBLINGS` / clipping or `SetWindowPos` z-order management so WebView2 doesn't paint over the child `STATIC` window, OR embedding `libmpv` behind a transparent WebView2 area), OR
  2. Using Tauri/WebView2 transparency + bottom-z-order video HWND (which can even solve airspace occlusion natively if WebView2 paints controls over a behind-WebView2 video HWND, though transparent WebView2 compositing vs Direct3D swapchain performance/flicker must be benchmarked carefully!).
- **Overlay Window in Tauri 2:** Supported via a secondary `WebviewWindow` (`transparent: true`, `decorations: false`, `always_on_top: true`, `skip_taskbar: true`, `focusable: false`) plus `windows-sys` `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST` and `set_ignore_cursor_events(true)` (note: WebView2 click-through forwarding behavior differs from Chromium `setIgnoreMouseEvents(true, { forward: true })` and must be tested explicitly).

