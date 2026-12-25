# Wust agent handoff

This file is the first-stop project brief for coding agents. Read it before changing code. The repository's source code and tests are authoritative; docs describe intended behavior and must be kept aligned with implementation.

## Product identity and current stage

Wust is a lightweight Windows desktop wallpaper manager written in Rust. It is in active pre-release development on the dev branch. The current user-facing implementation is the static wallpaper and local-library foundation. The root workspace includes virtual-desktop assignment policy/persistence, a Windows virtual-desktop adapter, a WorkerW host, and an event-driven host router. The router does not own a media player or render video. Read docs/README.md, docs/virtual-desktop-architecture.md, and docs/rendering-runtime-lifecycle-v0.4.md before changing multimedia or desktop-hosting code.

Do not describe planned multimedia features as available. Do not claim performance is optimized or measured unless a benchmark/profile log exists for the relevant scenario.

## What works today

- Select static PNG, JPEG, WebP, and BMP files.
- Validate and decode images and display image metadata.
- Preview wallpaper placement modes: Fill, Fit, Stretch, and Center.
- Apply a static wallpaper on Windows using the Windows desktop wallpaper API.
- Store imported copies in the per-user Wust data directory.
- Import multiple supported images; detect duplicate file contents with SHA-256.
- Generate bounded JPEG thumbnails during import.
- Persist library entries in a versioned JSON manifest with atomic replacement.
- Browse/search the local library, select a wallpaper, and inspect metadata.
- Bookmark/favorite library entries and persist the favorite flag.
- Remove Wust-managed copies with confirmation while preserving original imported files.
- Detect missing managed images and thumbnails and rescan library integrity.
- Persist placement/focal point per library entry.
- Show a dashed, non-destructive Fill crop viewport. Crop zoom preserves the target display aspect ratio; the frame can be repositioned within the image.
- Decode wallpaper previews in a worker thread and downscale preview images to a maximum 1280 px longest edge.
- Decode/downscale only visible library thumbnails in background workers (maximum two concurrent decoders); upload bounded 240 x 140 textures to egui and retain at most 256 thumbnail textures in the cache.
- Run wallpaper rendering and apply in a worker thread.
- Offer System, Light, and Dark UI themes.

## Not implemented / known work

- Import currently performs storage work synchronously and must be profiled/converted to a background task if it causes UI stalls.
- Thumbnail benchmark harness exists, but no accepted performance baseline is recorded until it is run on a Windows development machine.
- CPU/memory profiling scripts exist; real workload measurements still need to be captured and committed.
- The isolated experiments/libmpv-poc WorkerW/Progman executable passed a maintainer-run visual smoke test: looping H.264 appears behind desktop icons on the primary virtual desktop. Switching to another Windows virtual desktop makes the presentation disappear. This experiment remains outside the production workspace and does not prove production hosting.
- The local libmpv runtime layout is `vendor/libmpv/windows-x86_64/bin/`. Runtime DLLs are intentionally gitignored; contributors copy/extract the matching x86_64 runtime there and run `scripts/setup-libmpv.ps1` to verify the expected DLL and hashes. The loader checks the explicit `WUST_LIBMPV_PATH`, executable-relative locations, and the workspace vendor directory. This is a development convenience, not a completed release packaging or LGPL audit.
- An initial `wust-media` crate now dynamically loads libmpv on a dedicated worker thread, supports typed load/play/pause/resume/stop/seek/position/mute/volume/loop commands, emits playback events, and joins on shutdown. `apps/wust-app/src/bin/live-wallpaper-smoke.rs` provides a bounded Windows WorkerW + libmpv manual smoke target. The eframe Live page now exposes local media selection and Apply/Pause/Resume/Stop controls for one primary-display WorkerW surface. It is not connected to the virtual-desktop router and still needs Windows runtime acceptance. The app locks eframe 0.31.1; with default features its expected native renderer is Glow (wgpu became the default in 0.34.0). The initial rendering path is native `wid` HWND presentation under WorkerW with eframe retained as the control plane; direct mpv render-API integration into eframe remains untested.
- The official mpv v0.42.0 Windows x86_64 LGPL asset is only a candidate. Do not redistribute it until the archive, transitive DLLs, hashes, corresponding source, build recipe, and notices are audited. The production Windows platform crate now includes a VirtualDesktopHostRouter that consumes desktop-change notifications, resolves the active desktop's Global/Per-desktop media assignment, and recreates the primary-display WorkerW host. This is routing infrastructure only: it is not started by the UI, has not passed manual cross-desktop runtime validation, and is not connected to a renderer/player. Follow docs/virtual-desktop-architecture.md.
- An isolated libmpv Phase A CLI smoke test has passed once on Windows x64 using the mpv v0.42.0 GPL build (API 2.6; H.264 MP4 reached file-loaded/video-reconfig/playback-restart). It used null video output, so it did not display frames; repeat with the official LGPL package and record hashes.
- An isolated Phase B native HWND presentation executable exists at `experiments/libmpv-poc/src/bin/native-window.rs`. It creates a standalone Win32 window and configures libmpv `vo=gpu` + `wid`; the maintainer has reported smooth visible H.264 playback for 60 seconds using the GPL runtime. The same executable has a Phase C `--desktop` mode that creates a child window under the discovered WorkerW layer, sized to the primary display. The maintainer confirmed visible looping H.264 behind desktop icons on the primary virtual desktop; switching to another virtual desktop hides the presentation. This is isolated PoC evidence, not production hosting.
- Multi-monitor wallpaper selection and per-monitor playback are not implemented.
- No release claim should be made before Windows manual acceptance testing.

## Workspace map

- apps/wust-app: egui/eframe desktop UI, navigation, user interactions, worker orchestration.
- crates/wust-core: platform-independent image validation, metadata, placement enum, focal point, final wallpaper rendering, and Global/Per-desktop assignment policy types.
- crates/wust-storage: local library manifest, safe managed paths, imports, hashing, thumbnails, favorites, placement persistence, removal, and separate atomic virtual-desktop settings persistence.
- crates/wust-platform-windows: Windows display resolution, rendered BMP persistence, Windows wallpaper API, winvd-backed virtual-desktop enumeration/events, WorkerW child-window host lifecycle, and a VirtualDesktopHostRouter that consumes desktop-change notifications, resolves Global/Per-desktop media assignments, and recreates the primary-display host for the active desktop. The router emits route snapshots but is not connected to a production media renderer or player.
- docs/: architecture, development, test guides, milestone roadmaps, profiling, multimedia design, and the [virtual desktop architecture contract](docs/virtual-desktop-architecture.md).
- scripts/: Windows benchmark/CPU-memory profiling helpers plus Git Bash and PowerShell libmpv PoC runners.

Dependency direction:
- wust-app -> wust-core, wust-storage, wust-platform-windows, wust-media.
- wust-storage -> wust-core (including virtual-desktop settings serialization).
- wust-core must not depend on egui, storage, or Windows APIs.
- `wust-media` is present as an initial worker scaffold, not a release-ready engine. Keep libmpv handles/function pointers on its dedicated worker thread. The eframe Live page starts it for one primary-display WorkerW host; virtual-desktop routing and re-hosting remain unconnected.

## Key runtime flows

### Select and preview
1. UI obtains a user-selected path or a safely resolved library path.
2. A worker calls wust_core::load_image and creates a bounded 1280 px preview.
3. UI thread receives the decoded result and uploads the bounded image as an egui texture.
4. Library thumbnail workers decode/downscale to 240 x 140; no thumbnail decode should occur in the egui update thread.

### Apply
1. Save selected library placement metadata when applicable.
2. A worker calls wust-platform-windows with source path, placement, and focal point (including crop zoom).
3. wust-core renders the final output at the primary display dimensions.
4. Windows platform code persists the BMP and updates the desktop wallpaper.
5. UI polls the worker channel and updates status; never block the UI waiting for the result.

### Library
- Wust-managed data lives under %LOCALAPPDATA%/Wust on Windows.
- Import copies source files; it must never move, rewrite, or delete originals.
- The manifest is the authoritative index and stores relative managed paths.
- Resolve managed paths through LibraryStore APIs. Never concatenate arbitrary manifest paths and delete/read them directly.
- Favorite and placement metadata changes must be persisted through LibraryStore methods.

## Build, test, and lint

Run from the repository root:

    cargo fmt --all -- --check
    cargo test --workspace
    cargo clippy --workspace --all-targets -- -D warnings
    cargo check --workspace --all-targets

The Windows CI job is important because wallpaper platform integration is Windows-specific. Do not treat Linux-only compilation as sufficient validation.

Thumbnail benchmark on Windows:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1

CPU/memory sampling on Windows (start Wust and load a representative library first):

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

Keep benchmark/profile outputs with machine specs, build profile, library size, and scenario notes. The current thumbnail log explicitly says no baseline has been recorded.

## Coding constraints

- Keep changes scoped, small, testable, and committed to dev unless the user asks otherwise.
- Preserve crate boundaries; do not introduce UI dependencies into wust-core or wust-storage.
- Use worker threads/channels for potentially slow image decode, resize, disk, and platform apply operations.
- Bound concurrency and image dimensions. Avoid spawning one worker per library item.
- Cache failed thumbnail loads so they are not retried every frame.
- Use explicit f32 suffixes for egui geometry/stroke literals where type inference is ambiguous; CI denies warnings.
- Keep old manifest compatibility with serde defaults when adding optional fields.
- Add unit tests for core placement and storage behavior. Add regression tests for serialization/migration.
- Keep README, docs/architecture.md, docs/development.md, and this file synchronized when capabilities change.
- Do not add libmpv to production app dependencies or create wust-media until standalone visible presentation, WorkerW feasibility, packaging/licensing review, and profiling gates are completed.

## Roadmap

1. Finish static v0.3 behavior and CI.
2. Run and record thumbnail benchmark on Windows.
3. Capture CPU/memory profiles for startup, library browsing, selection, and repeated Apply.
4. Move import to a background worker if profiling confirms a visible stall; profile before/after.
5. Verify crop preview and final applied output match, including crop zoom persistence.
6. Complete Windows manual acceptance and update release-readiness documentation.
7. Complete Phase A libmpv verification with the official LGPL runtime, GIF + H.264, error cases, repeated runs, and binary hashes (see `docs/multimedia-poc.md`).
8. Run the Phase B native HWND executable and verify visible playback, resizing, and clean shutdown; then compare against the libmpv render API.
9. Move from the isolated WorkerW smoke test to production host lifecycle/routing. The root adapter enumerates desktops and emits desktop lifecycle/switch events through winvd; validate on Windows 11 26H2 build 26300.10251 and supported stable builds, then implement Global/Per-desktop routing, Explorer recovery, cleanup, and multi-monitor geometry.
10. Complete packaging/licensing, codec coverage, and long-run resource tests before designing a production `wust-media` crate.
11. Only then consider `wust-media` with a worker-owned libmpv session, typed commands/events, pause/resume, seeking, volume/mute, and FPS pacing.

## Required handoff discipline

Before coding, read docs/README.md, then inspect the relevant implementation and tests. docs/technical-spec.md and docs/release-readiness-v0.2.md are historical snapshots. After coding, run or inspect CI. Distinguish clearly between implemented, tested, profiled, and merely planned. Update docs when the behavior or architecture changes. Do not silently change manifest semantics or user data paths.
