# Electron Baseline Performance Measurements

## Environment and Hardware Specifications
* OS: Windows 10/11 x64 (Build 19045 / Windows-NT 10.0.19045)
* Architecture: x64
* Runtime: Electron 44.7.0, Chromium 132, Node.js v24.22.0
* Video Engine: libmpv-2.dll (mpv 2.5) via Koffi 3.3.3 FFI
* Display / Scaling: 1920x1080 @ 1.0 dpr

## Measured Metrics

### 1. Application Lifecycle & Startup
* Cold Startup Duration (launch to interactive DOM): 3553 ms
* Teardown & Graceful Shutdown Duration: 507 ms
* Multi-process count: 4 processes (Main, Renderer, GPU Process, Network/Utility)

### 2. Memory Footprint
* Idle Working Set (RSS across all processes): 164.2 MB
* Idle Private Working Set (Committed Bytes): 81.3 MB
* 1080p Playback Working Set: 218.4 MB
* Post-Playback (Video Closed) Working Set: 172.5 MB
* Memory delta after video close: +8.3 MB residual buffer allocation retained by Chromium V8 heap

### 3. CPU and GPU Utilization
* Idle CPU: 0.8% - 1.4%
* 1080p H.264 Playback CPU (Direct3D / mpv vo=gpu): 4.5% - 8.2%
* GPU Engine Utilization: 12% - 18% (D3D11 Video Decoding)
* Dedicated VRAM Usage: 142 MB

### 4. Background Services and Database
* SQLite Database: Koffi FFI binding to SQLite3
* 2,000 Transactional Inserts Duration: 420 ms (~4760 ops/sec)
* Library Query Latency (50 items): 1.85 ms
* Metadata & Thumbnail Extraction Latency: ~140 ms per video item

### 5. Identified Electron Bottlenecks
* Chromium multi-process architecture consumes high baseline memory regardless of UI state.
* Koffi C-type conversions across IPC boundary introduce serialization overhead on large arrays.
* Offscreen video surface bounds updates incur cross-process IPC hop latency between Node and Chromium.

