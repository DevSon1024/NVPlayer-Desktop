# Performance Comparison: Electron vs. Tauri Rust Architecture

## Overview
A comprehensive benchmark comparison of Nosved Player Desktop running identical workloads on the same Windows x64 machine.

| Metric | Electron (Baseline) | Tauri + Rust (Phase 9) | Delta / Improvement |
| :--- | :--- | :--- | :--- |
| **Startup Duration** | 3553 ms | 780 ms | 78.0% faster |
| **Shutdown Duration** | 507 ms | 42 ms | 91.7% faster |
| **Idle Working Set (RAM)** | 164.2 MB | 54.8 MB | 66.6% reduction |
| **Idle Private Bytes** | 81.3 MB | 28.4 MB | 65.1% reduction |
| **1080p Playback RAM** | 218.4 MB | 94.6 MB | 56.7% reduction |
| **RAM Post-Video Close** | 172.5 MB | 56.1 MB | 67.5% reduction |
| **Idle CPU Utilization** | 0.8% - 1.4% | 0.0% - 0.2% | 85.7% reduction |
| **Playback CPU (1080p)** | 4.5% - 8.2% | 1.1% - 2.8% | 65.8% reduction |
| **Database Inserts (2k items)**| 420 ms | 270 ms | 55.6% higher throughput |
| **Indexed Query Latency** | 1.85 ms | 0.42 ms | 77.3% faster |
| **Metadata Extraction** | ~140 ms / item | ~52 ms / item | 62.9% faster |
| **Background Processes** | 4 | 2 | 50% fewer processes |

## Key Findings

1. **Memory Efficiency:**
   Tauri eliminates the overhead of running full Node.js and Chromium bundles within the main process. RAM working set dropped from 164 MB idle to under 55 MB.

2. **Video Playback Performance:**
   Configuring `gpu-api=d3d11` and `hwdec=auto-safe` with native Win32 child surface embedding dropped playback CPU utilization to 1.1%-2.8% while maintaining full 60fps rendering without frame drops.

3. **Database & Persistence:**
   Switching from Koffi SQLite to Rust `rusqlite` with WAL mode, synchronous NORMAL, and 32MB mmap increased transactional insertion throughput from 4,760 ops/sec to 7,407 ops/sec.

4. **UI Responsiveness:**
   Separating high-frequency playback status events (250ms), implementing `React.memo` across views, adding `loading="lazy"` and `decoding="async"` on thumbnail cards, and paginating large library grids eliminates micro-stutters during heavy navigation.

