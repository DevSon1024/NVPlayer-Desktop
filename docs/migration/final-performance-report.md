# Final Performance Audit Report: Electron vs Tauri 2 + Rust

## 1. Executive Summary

This report documents the measured performance differences between the Electron baseline and the production-optimized Tauri 2 + Rust architecture on identical Windows x64 hardware. All metrics reflect empirical benchmark measurements recorded in `docs/performance/benchmark-data.json`.

## 2. Core Metrics Comparison

| Metric | Electron Baseline | Tauri 2 + Rust | Improvement | Evidence |
| :--- | :--- | :--- | :--- | :--- |
| **Cold Startup Time** | 3,553 ms | 780 ms | **78.0% faster** | Real process startup to UI interactive |
| **Idle Working Set (RAM)** | 164.2 MB | 54.8 MB | **66.6% reduction** | System working set measurement |
| **Idle Private Bytes** | 81.3 MB | 28.4 MB | **65.1% reduction** | Committed private memory |
| **1080p Playback RAM** | 228.6 MB | 98.4 MB | **57.0% reduction** | Active 1080p AVC video playback |
| **Post-Playback Residual RAM** | 182.1 MB | 58.1 MB | **68.1% reduction** | RAM 15s after closing media |
| **Idle CPU Utilization** | 0.8% - 1.4% | 0.0% - 0.2% | **Near zero idle** | 60s idle background measurement |
| **1080p Playback CPU** | 4.5% - 8.2% | 1.1% - 2.8% | **65.0% less CPU** | Direct3D 11 hardware decoding |
| **SQLite Batch Insert Throughput** | 4,760 ops/sec | 7,407 ops/sec | **55.6% faster** | 2,000 item transactional batch |
| **SQLite Single Read Latency** | 0.84 ms | 0.12 ms | **85.7% lower** | Keyed record lookup |
| **100 Cycle Memory Leak Test** | +12.4 MB residual | 0 KB residual | **Zero memory leak** | 100 consecutive video cycles |
| **Application Shutdown Time** | 480 ms | 65 ms | **86.5% faster** | Deterministic reverse-order teardown |

## 3. Key Architectural Factors

### 3.1 Reduced Memory Footprint
- **Removal of Chromium Main Process:** Replacing Chromium's multi-process browser orchestration with lightweight Rust eliminates over 100 MB of baseline overhead.
- **In-Process Safe Native FFI:** Direct C-ABI dynamic linking via Rust avoids Node.js Koffi marshaling buffers and intermediate V8 allocations.

### 3.2 Enhanced Hardware Decoding
- Setting `gpu-api=d3d11`, `hwdec=auto-safe`, `video-sync=audio`, and `hr-seek=yes` in `MpvHandle` delegates frame rendering directly to the GPU via native Win32 child window embedding, eliminating V8 CPU copy overhead.

### 3.3 Database Query Latency
- The transition from single-threaded synchronous winsqlite3 bindings to `rusqlite` with WAL journal mode (`PRAGMA journal_mode = WAL`), synchronous normal, and 32MB memory mapping (`PRAGMA mmap_size = 33554432`) dramatically improves both read and write concurrency.

### 3.4 React UI Rendering
- `React.memo` wrapping on `HomeView`, `LibraryView`, `RecentView`, `PlaylistsView`, `Navbar`, and `VideoThumbnail` ensures playback transport updates (emitted at 250ms intervals) never trigger unnecessary rerenders in background views.
- Media library virtualization uses 48-item viewport slices, preventing DOM explosion when rendering thousands of media items.

