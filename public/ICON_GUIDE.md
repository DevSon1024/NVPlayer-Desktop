# Nosved Player Icon & SVG Guide

This guide explains how the Nosved Player SVG logo works, how to customize it, and how to generate PNG, ICO, and ICNS assets into `src-tauri/icons/`.

## 1. Where Icon Files Live

- **Master Desktop Icon SVG:** `src-tauri/icons/app-icon.svg` (used by Tauri to generate Windows `.ico`, macOS `.icns`, and `.png` files)
- **Theme-Adaptive Web SVG:** `public/app-icon.svg` (adapts automatically via `@media (prefers-color-scheme: dark)`)
- **Theme-Adaptive React Component:** `src/components/NosvedLogo.tsx` (uses `currentColor` and Material 3 CSS variables from `src/index.css` so it matches Light, Dark, AMOLED, Dynamic Color, and all 12 Accent Palettes)
- **Generated Desktop Icons Folder:** `src-tauri/icons/`
  - `src-tauri/icons/icon.ico` (Windows executable, taskbar, installer, and Explorer thumbnail corner badge)
  - `src-tauri/icons/icon.icns` (macOS bundle icon)
  - `src-tauri/icons/icon.png` (512x512 base PNG)
  - `src-tauri/icons/32x32.png`, `64x64.png`, `128x128.png`, `128x128@2x.png`
  - `src-tauri/icons/StoreLogo.png` and `Square*.png` (Windows Store / AppX assets)

`src-tauri/tauri.conf.json` reads these paths under `bundle.icon` and `bundle.windows.nsis`.

## 2. How to Edit the SVG

1. Open `src-tauri/icons/app-icon.svg` (square `viewBox="0 0 1000 1000"`).
2. Keep the outer `<rect>` rounded squircle padding (`x="48" y="48" width="904" height="904" rx="220"`) so the icon has clean breathing room at 16x16 and 32x32.
3. Edit the gradient `<stop>` colors (`#nosvedBg` and `#nosvedMark`) or replace the `<path>` with any `fill-rule="evenodd"` vector path.
4. For in-app UI theme adaptation, edit `src/components/NosvedLogo.tsx` (`NOSVED_LOGO_PATH`) so the React UI stays in sync with the desktop icon.

## 3. Commands to Generate PNG, ICO & ICNS Icons

Run from the project root (`d:\NosvedPlayerDesktop`):

```powershell
# Generate all standard Tauri icons (PNG, ICO, ICNS, Store logos) into src-tauri/icons/
npx tauri icon src-tauri/icons/app-icon.svg
```

### Useful Options

```powershell
# Output to a custom directory instead of src-tauri/icons/
npx tauri icon src-tauri/icons/app-icon.svg -o src-tauri/icons

# Generate only specific PNG sizes
npx tauri icon src-tauri/icons/app-icon.svg -p 32,64,128,256,512

# Fit a non-square SVG or PNG into a square canvas
npx tauri icon path/to/logo.svg --fit contain
```

## 4. Refreshing Windows Explorer Icons & Thumbnail Badges

After regenerating `src-tauri/icons/icon.ico` and rebuilding the app:

1. Rebuild the Tauri binary (`npm run tauri:build` or `npm run tauri:dev`).
2. Open **Settings -> Player & Controls -> Default Video Player** and click **Refresh File Associations** (calls `SHChangeNotify(SHCNE_ASSOCCHANGED)`).
3. If Windows Explorer still shows an old cached icon, flush the Windows icon cache:

```powershell
ie4uinit.exe -show
```
