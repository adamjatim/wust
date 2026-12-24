# Development guide

## Requirements

- Stable Rust toolchain with Cargo.
- Windows 10 or later for applying a wallpaper.
- A C/C++ build environment may be required by native GUI dependencies on some platforms.

## Workspace

- apps/wust-app: eframe/egui desktop application.
- crates/wust-core: platform-independent image processing and placement.
- crates/wust-storage: local wallpaper library and manifest.
- crates/wust-platform-windows: Windows wallpaper integration.
- docs/multimedia-engine.md: future libmpv architecture proposal (not implemented).

## Commands

Format:

    cargo fmt --all

Test:

    cargo test --workspace

Lint:

    cargo clippy --workspace --all-targets -- -D warnings

Check:

    cargo check --workspace --all-targets

Run:

    cargo run -p wust-app

Applying a wallpaper is currently supported only on Windows. Other platforms return an explicit unsupported-platform error.

## Current functionality

- Static PNG/JPEG/WebP/BMP selection, metadata, preview, placement, and Windows Apply.
- Local library import, duplicate detection, thumbnails, search, favorites, removal, and integrity rescan.
- Toolbar navigation for Wallpaper, Library, and Settings.
- Fill crop viewport with persisted focal position and crop zoom.
- Background preview decode, bounded thumbnail decode (two workers), and asynchronous Apply.
- System, Light, and Dark theme preferences.

See [architecture.md](architecture.md) and [roadmap-v0.3.md](roadmap-v0.3.md).

## Performance work

Thumbnail decode/downscale is performed on background workers with a maximum concurrency of two. Each decoded thumbnail is bounded to 240 x 140 before egui texture upload. The repeatable benchmark is described in [performance/profiling.md](performance/profiling.md).

On Windows, run:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1

For process CPU and memory samples, start Wust with a representative library loaded, then run:

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

Keep actual outputs in docs/performance. No numeric performance budget has been accepted yet.

## Milestones

- v0.1 static wallpaper foundation: delivered.
- v0.2 UI refinement and metadata: implemented; consult testing.md and release-readiness-v0.2.md.
- v0.3 local wallpaper library and management: implementation in progress on dev.
- v0.4 animated wallpaper research: planned; no libmpv or WorkerW implementation yet.

## Contribution guidance

- Keep crate boundaries intact.
- Avoid synchronous decode, disk-heavy work, or Windows API calls in the egui update loop.
- Bound worker concurrency and decoded image dimensions.
- Preserve old manifest compatibility using serde defaults for optional fields.
- Add tests and update docs for behavior changes.
- Do not describe planned features as implemented.
