# Development guide

## Requirements

- Stable Rust toolchain with Cargo.
- Windows 10 or later for static wallpaper application.
- A compatible Windows 11 build for the virtual-desktop adapter. The current winvd dependency documents a minimum build of 26100.2605; compatibility must still be verified on the target machine.
- A C/C++ build environment may be required by native GUI dependencies on some platforms.

## Workspace

- `apps/wust-app`: eframe/egui UI, navigation, user interaction, and orchestration of static and experimental live workflows.
- `crates/wust-core`: platform-independent image processing, placement, and virtual-desktop assignment policy.
- `crates/wust-storage`: managed still/animated media library, manifest, and virtual-desktop settings persistence.
- `crates/wust-platform-windows`: Windows wallpaper integration, winvd virtual-desktop adapter, WorkerW host, and host router.
- `crates/wust-media`: dynamically loaded libmpv worker and typed playback command/event API.

## Environment configuration

Wust loads a project-root `.env` file at startup through `dotenvy`. Copy `.env.example` to `.env` and adjust values for your machine:

    cp .env.example .env

The local `.env` file is ignored by Git. Commit changes to `.env.example` when adding configuration keys; never put secrets or machine-specific absolute paths in the template.

The repository template includes the expected local settings:

    WUST_LIBMPV_PATH=vendor/libmpv/windows-x86_64/bin/libmpv-2.dll
    RUST_LOG=info
    WUST_ENV=development
    WUST_FFMPEG_PATH=vendor/ffmpeg/windows-x86_64/bin/ffmpeg.exe
    WUST_FFPROBE_PATH=vendor/ffmpeg/windows-x86_64/bin/ffprobe.exe

Existing process/OS environment variables take precedence over values in `.env`. To use the `.env` value in Git Bash, clear any existing override:

    unset WUST_LIBMPV_PATH

Start the app:

    cargo run -p wust-app

The runtime DLL and its dependent libraries must be supplied locally. Runtime discovery is a development convenience, not a completed release-packaging solution.

## Build, test, and lint

Run from the repository root:

    cargo fmt --all -- --check
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo check --workspace --all-targets

The Windows CI job is required for Windows-specific compilation. Linux checks do not prove HWND visibility, WorkerW behavior, libmpv decoding, or clean-machine packaging.

## Current application pages

- **Wallpaper:** static PNG/JPEG/WebP/BMP selection, metadata, preview, placement/crop controls, and Windows Apply.
- **Library:** import still images/GIF/video, search, favorites, removal, missing-file rescan, and thumbnail gallery.
- **Wallpaper:** static and animated media selection, shared placement/crop controls, and contextual live playback controls.
- **Library:** import still images/GIF/video, search, favorites, removal, missing-file rescan, and thumbnail gallery.
- **Settings:** System, Light, and Dark theme preference.

Animated media is imported into the same Library manifest as still images. Video imports extract a full-resolution midpoint frame using the FFmpeg and FFprobe paths loaded from the project-root `.env`; that frame is stored separately as a PNG poster asset. Wust derives a 480×270 thumbnail from it for Library cards and the in-app preview. The poster is currently retained for future in-host startup rendering and is not applied to the persistent Windows wallpaper. If extraction is unavailable, the app thumbnail falls back to a neutral placeholder and no placeholder is promoted to desktop wallpaper. Re-importing an existing video retries extraction and repairs both assets when the tools become available. Keep configured paths in `.env` rather than setting them manually in each terminal session. On Windows, live lifecycle diagnostics are written to `%LOCALAPPDATA%\\Wust\\logs\\live-wallpaper.log`.

## Runtime architecture notes

The app-level LiveWallpaperRuntime starts VirtualDesktopHostRouter with a Global media assignment, starts libmpv against the active route's HWND, and polls route changes from a background orchestration thread. On a route change it captures the last observed playback position/state, starts a destination player while retaining the previous player/host, and releases the retired host only after the new session reports PlaybackRestarted. Commands and playback events are recorded in the local live-wallpaper diagnostic log for long-run and idle testing. Live playback never applies a temporary poster through `SPI_SETDESKWALLPAPER`; this preserves the user's persistent wallpaper and avoids racing a system-wallpaper update against an active or retiring WorkerW surface. The poster remains a derived Library asset but is not currently displayed during startup. On a live-to-static transition, Wust joins the live runtime and releases its WorkerW host before applying the selected static wallpaper. On Stop or application close, the runtime shuts down libmpv before the router releases its active and retired hosts, revealing the unchanged Windows wallpaper.

This transition is an implementation, not a claim of seamless or visually correct desktop switching. The router now checks the active WorkerW HWND and retries host creation when Explorer invalidates it; it retains the invalid host owner until the replacement player reports `PlaybackRestarted`. Recovery is best-effort: if Explorer is not ready, host discovery retries on a bounded cadence. Known limitations include stale position events during snapshot capture, no reconnection strategy if the virtual-desktop event stream itself disconnects, no Per-desktop assignment editor, and no completed multi-monitor acceptance. A brief reveal of the native Windows wallpaper can still occur during desktop switching because the destination host has no in-host poster surface yet.

## Windows smoke and manual validation

The production-workspace smoke binary is:

    cargo run -p wust-app --release --bin live-wallpaper-smoke -- "C:/path/to/sample.mp4" 120

Run it on Windows with a valid local libmpv runtime. It isolates WorkerW + libmpv from the eframe UI. It does not replace the full [live-video validation checklist](live-video-virtual-desktop-testing.md).

The virtual-desktop router smoke example is:

    cargo run -p wust-platform-windows --example virtual-desktop-router-smoke

Run this only on a compatible Windows machine. It validates event/route lifecycle, not visible video playback.

## Performance work

Thumbnail decoding is lazy and asynchronous, with bounded concurrency and bounded texture dimensions. Performance benchmarks are intentionally excluded from required CI checks: CI focuses on formatting, correctness, linting, and Windows compilation. Run the benchmark locally when investigating a performance change; keep the machine/scenario metadata with the result. For user-facing performance diagnostics, collect opt-in local runtime measurements rather than running synthetic benchmarks on every push. The repeatable benchmark is described in [performance/profiling.md](performance/profiling.md).

On Windows:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1
    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1 -Release

For process CPU and memory samples, start Wust with a representative library loaded, then run:

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

Keep actual outputs in `docs/performance`. Do not claim an optimization or performance budget without comparable measurements and machine/scenario metadata.

## Milestones

- **v0.1:** static wallpaper foundation delivered.
- **v0.2:** UI refinement and metadata implementation delivered; audit document is historical.
- **v0.3:** local library and management implementation baseline delivered; acceptance follow-up remains.
- **v0.4:** media worker, unified Wallpaper workspace, shared media Library, WorkerW host, and Global-mode route orchestration integrated experimentally; Explorer host recreation is implemented but requires real-machine acceptance. Seamless desktop switching, event-stream reconnection, multi-monitor, packaging, and licensing acceptance remain open.

## Contribution guidance

- Keep crate boundaries intact.
- Avoid synchronous decode, disk-heavy work, or Windows API calls in the egui update loop.
- Bound worker concurrency and decoded image dimensions.
- Preserve old manifest compatibility using serde defaults for optional fields.
- Add tests and update docs when behavior changes.
- Do not describe planned features as implemented or experimental features as release-ready.
