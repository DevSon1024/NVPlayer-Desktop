# AI Agent Instructions for Nosved Player Desktop Development

This document serves as the absolute source of truth for any AI agent assisting with the development of the **Nosved Player Desktop** project. You must strictly adhere to these rules, architectural guidelines, and development philosophies before generating or modifying any code.

## 1. Core Development Philosophy

- **Goal:** Nosved Player Desktop is a high-performance, native Windows x64 desktop video player application built with pure Rust, Slint (`.slint`), SQLite, and the native `libmpv` engine — with zero embedded browser/WebView2 runtime.
- **Greeting Requirement:** Always start every chat response with the words "Hey Devson".
- **One Line Explanation & Brevity:** Be extremely short, precise, and direct. Never provide long explanatory essays, filler, or unrequested conversational text.
- **Flawless Execution:** The application MUST run smoothly without stutter, memory leaks, or UI lag.
- **Zero Crash Tolerance:** Graceful degradation over unhandled exceptions. Handle errors safely in both Rust Backend and React Renderer without taking down the app.
- **No Hallucinations:** Only use verified APIs, packages, files, and assets present in the project. If unsure, request inspection before assuming.
- **Forbidden Character:** Do not add the unicode box-drawing character '─' anywhere in any file.

## 2. Native UI & Styling Guidelines

- **Framework:** Slint (`.slint` declarative UI in `src-tauri/ui/`) with pure Rust backend (`src-tauri/src/`).
- **Styling:** Windows 11 Fluent Design tokens in `src-tauri/ui/tokens.slint` (Dark, Light, AMOLED).
- **Iconography Consistency:** All UI icons must be crisp, uniform 24x24 single-color (`#000000`) `.svg` files in `src-tauri/ui/assets/icons/` (with `<name>-filled.svg` variants for active/expanded states), rendered exclusively via `AppIcon` in `src-tauri/ui/components/Icons.slint` using `Image` + `@image-url(...)` + `colorize: root.icon-color`. Never add hand-coded `Path`/`Rectangle` icon primitives or inline Unicode icon glyphs.
- **UI Thread Hygiene:** Keep `.slint` views declarative and lightweight. Run filesystem scanning, SQLite queries, and thumbnail decoding off the UI event loop and push updates via `slint::invoke_from_event_loop`.

## 3. Native Windows & Security Boundaries

- **Path Validation:** All local file paths and network stream URLs must pass validation in `src-tauri/src/app/paths.rs`.
- **Single-Instance & Lifecycle:** Enforce single-instance mutex on Windows and deterministically shut down `libmpv`, watcher threads, and Win32 hooks on exit.

## 4. Code Quality, Toolchain & Native Asset Preservation

- **Language & Formatting:**
  - Rust formatting (`cargo fmt --check`) and clean `cargo check --manifest-path src-tauri/Cargo.toml`.
- **Native libmpv Assets:**
  - Never move, rename, delete, or overwrite assets in `windows/x64/` (`libmpv-2.dll`, `libmpv.dll.a`, `include/mpv/*`, `note.md`).
  - `libmpv-2.dll` is an untracked binary (>100MB) preserved locally on disk. Never attempt to force-track it into standard Git commits without authorization.
- **Build & Quality Gates:**
  - After any change, verify: `cargo check --manifest-path src-tauri/Cargo.toml` and `cargo test --manifest-path src-tauri/Cargo.toml`.
  - Never leave broken builds or failed tests.

## 5. Strict Limits for Agent Actions

- **Phase Discipline:** Strictly follow current phase objectives. Never jump to future phases, implement ahead of approval, or preload unapproved libraries.
- **Package Management:** Do not install, upgrade, or remove packages without explicit developer direction or approval.
- **Git Restrictions:**
  - Do not automatically commit or push to Git repositories.
  - Never automatically modify `.gitignore`.
  - Never discard user changes or force-rewrite git history.

## 6. Documentation & Update Tracking

You must actively maintain the project's changelog. After every completed task, error resolution, or feature addition, you must append an entry to the `update_details.md` file.

**Format and Rules for `update_details.md`:**

- Do NOT read or rewrite the whole file every time. Simply append the new data at the very end of the document.
- Include a Date and Time stamp for the update.
- Use the following format:
  - **Issue:** (Briefly describe the exact issue or bottleneck that was solved)
  - **Type:** (Specify category: e.g., Error, Bug, UI, Performance, Architecture, Feature, Dependency)
  - **Solution:** (Explain how the issue was solved. Maximum 10 lines.)
- Append exactly `---` on a new line after the update details to close the entry.
- Do not include any conversational filler in the file.
- let /scripts in .gitignore
