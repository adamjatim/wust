# Wust agent handoff

Read this file and `docs/README.md` before changing the repository. Source code and tests define implementation facts; documentation must describe those facts without overstating Windows runtime validation.

## Product and current status

Wust is a Windows desktop wallpaper manager written in Rust. The static wallpaper and local-library workflows are the established foundation. The `dev` branch also contains an experimental live-wallpaper path integrated into the application:

- `wust-media`: dynamically loaded libmpv worker with typed playback commands/events.
- `wust-platform-windows`: virtual-desktop adapter, WorkerW child host, and `VirtualDesktopHostRouter`.
- `wust-app`: unified Wallpaper workspace and `LiveWallpaperRuntime`, which starts the router in Global mode and rebinds playback when route updates arrive.

**Do not describe animated wallpaper as release-ready.** Windows visual acceptance, cross-desktop visibility, Explorer recovery, multi-monitor behavior, GIF correctness, long-run stability, clean-machine packaging, and LGPL redistribution review remain open.

## Established static capabilities

- Select, validate, preview, and apply PNG, JPEG, WebP, and BMP wallpapers.
- Fill, Fit, Stretch, and Center placement; focal point and non-destructive crop viewport/zoom.
- Apply at primary-display resolution through the Windows wallpaper API.
- Import still images, GIFs, and common local video containers into one managed local library; SHA-256 duplicate detection. Animated media uses neutral generated thumbnails pending frame extraction.
- Browse/search entries, inspect metadata, favorite, rescan missing files, and safely remove Wust-managed copies.
- Persist library metadata and placement in a versioned JSON manifest with atomic replacement.
- System, Light, and Dark themes.
- Background preview decoding, lazy visible-thumbnail decoding with bounded workers/cache, and background wallpaper Apply.

Import still performs storage work synchronously and remains a profiling target.

## Experimental live implementation on dev

- `wust-media` dynamically loads libmpv and keeps its handle/function pointers and player lifecycle on a dedicated worker.
- `PlaybackCommand` includes Load, Play, Pause, Resume, Stop, SeekSeconds, QueryPosition, SetMuted, SetVolume, SetLooping, SetVideoLayout, and Shutdown.
- `PlaybackEvent` includes EngineReady, StartFile, FileLoaded, VideoReconfigured, PlaybackRestarted, PositionChanged, PositionQueried, DesktopTransitionTiming, EndFile, ShutdownComplete, and Error.
- The Windows platform crate owns virtual-desktop event listening, primary-display WorkerW HWNDs, and route snapshots.
- The unified Wallpaper workspace selects static or animated media from the same Library. Playback controls appear only for animated entries. The app currently configures Global mode; Per-desktop policy and persistence exist below the UI layer but no assignment editor is exposed.
- Animated placement maps Fill/Fit/Stretch/Center, crop zoom, and focal alignment to libmpv video layout properties. Animated Library entries currently have neutral generated thumbnails and no extracted source dimensions.
- On a route update, the app captures the last observed playback position/state, starts the destination player while retaining the previous player/host, then shuts down the retired player and releases its host after the new session reports PlaybackRestarted. It emits teardown/spawn/first-frame timings for desktop-switch diagnosis.

Important limitations:
- WorkerW uses undocumented Explorer behavior. The host source explicitly says it does not pin the surface across virtual desktops.
- `VirtualDesktopHostRouter` monitors active WorkerW HWND validity and retries host recreation (`DesktopRouteReason::HostRecreated`) on a bounded cadence after Explorer invalidates the hierarchy; event-listener reconnection and real-Windows Explorer-restart acceptance remain open.
- Position snapshots now use request-correlated `PositionQueried` responses, so queued playback notifications cannot be mistaken for the explicit handoff snapshot.
- Route events/HWND creation do not prove visible playback on the destination desktop.
- Multi-monitor, DPI/display changes, lock/unlock, suspend/resume, long-run stability, and clean-machine packaging remain unaccepted.
- The exact libmpv runtime/dependencies, source provenance, hashes, notices, and LGPL obligations must be audited before redistribution.

## Workspace map

- `apps/wust-app`: eframe UI, navigation, user interactions, and static/live orchestration.
- `crates/wust-core`: platform-independent image validation/rendering, placement, and virtual-desktop policy types.
- `crates/wust-storage`: managed image library, manifest, safe managed paths, and virtual-desktop settings persistence.
- `crates/wust-platform-windows`: Windows wallpaper API, display resolution, virtual-desktop adapter, WorkerW host, and route snapshots.
- `crates/wust-media`: libmpv dynamic loader and worker-owned playback API.
- `experiments/libmpv-poc`: isolated historical/manual experiments; excluded from the root workspace.
- `docs/`: architecture, feature contracts, roadmaps, testing, licensing, and profiling evidence.

Dependency direction:
- wust-app -> wust-core, wust-storage, wust-platform-windows, wust-media (Windows target).
- wust-storage -> wust-core.
- wust-core must not depend on egui, storage, or Windows APIs.
- Keep libmpv handles/function pointers inside the wust-media worker.

## Data and safety constraints

- Windows managed data lives under `%LOCALAPPDATA%/Wust`.
- Import copies source files; never move, rewrite, or delete originals.
- Remove only Wust-managed copies after validating managed paths through LibraryStore APIs.
- Preserve manifest compatibility with serde defaults and add migration/regression tests for schema changes.
- Keep static wallpaper behavior unchanged while working on live wallpaper.
- Never claim Windows-only behavior passed based on Linux checks or compilation alone.

## Build, test, and lint

Run from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```

The Windows CI job is required for Windows-specific compilation. Manual Windows testing is still required for native HWND visibility, shell lifecycle, media decoding, and packaging.

Thumbnail benchmark:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1
```

CPU/memory capture:
```powershell
powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120
```

Do not claim a performance baseline unless a representative capture is committed with machine and scenario metadata.

## Coding discipline

- Keep changes scoped, testable, and on `dev` unless instructed otherwise.
- Read the relevant feature contract before changing native hosting or media lifecycle.
- Keep expensive decode, disk, rendering, and platform operations off the egui update thread.
- Bound concurrency and image dimensions.
- Add regression tests for lifecycle, serialization, and error paths where testable.
- Keep README, docs index, architecture, development guide, roadmaps, and this handoff synchronized.
- Distinguish implemented, compiled, runtime-tested, profiled, planned, and release-ready states.
- Do not remove historical evidence or overwrite raw profiling artifacts; add dated evidence instead.
