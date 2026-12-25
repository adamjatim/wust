# Wust agent handoff

Read this file and `docs/README.md` before changing the repository. Source code and tests are authoritative; documentation must describe what is implemented without overstating runtime validation.

## Product and current status

Wust is a Windows desktop wallpaper manager written in Rust. The static wallpaper and local-library workflows are the established product foundation. The `dev` branch also contains an experimental live-wallpaper stack: a dynamically loaded libmpv worker, a Windows WorkerW host, a virtual-desktop event adapter/router, and an eframe Live page.

**Important status distinction:** the live stack compiles and is integrated in the application, but visual playback, cross-virtual-desktop behavior, Explorer recovery, multi-monitor behavior, clean-machine packaging, and LGPL redistribution have not all passed acceptance. Do not describe animated wallpaper as release-ready.

## Implemented static capabilities

- Select, validate, preview, and apply PNG, JPEG, WebP, and BMP wallpapers.
- Fill, Fit, Stretch, and Center placement; focal point and non-destructive crop viewport/zoom.
- Apply at primary-display resolution through the Windows wallpaper API.
- Import multiple images into the managed local library; SHA-256 duplicate detection.
- Browse/search entries, inspect metadata, favorite, rescan missing files, and safely remove Wust-managed copies.
- Persist library metadata and placement in a versioned JSON manifest with atomic replacement.
- System, Light, and Dark themes.
- Background preview decoding, lazy visible-thumbnail decoding (bounded workers and texture cache), and background wallpaper Apply.

Import still performs storage work synchronously and remains a profiling target.

## Experimental live-wallpaper capabilities on dev

- `wust-media` dynamically loads libmpv and owns its handle/function pointers on a dedicated worker thread.
- Typed commands/events cover load, play, pause, resume, stop, seek, position query, mute, volume, looping, errors, and shutdown.
- `wust-platform-windows` provides virtual-desktop discovery/events, a primary-display WorkerW child HWND host, and `VirtualDesktopHostRouter`.
- The eframe Live page supports local GIF/video selection and Apply/Pause/Resume/Stop controls on Windows.
- The app runtime connects the router to the player in Global mode. On route changes it captures position/state, stops and joins the old player, releases retired hosts, starts a new player on the new HWND, and restores state after FileLoaded.
- Per-desktop assignment policy and persistence exist in core/storage/router, but the app Live page currently configures Global mode only.

These are implementation facts, not proof that all Windows shell behaviors work. The WorkerW host uses undocumented Explorer behavior and its source comment explicitly warns that it does not pin a surface across virtual desktops. Manual Windows acceptance is required.

## Known gaps / next work

1. Validate live playback visually on supported Windows builds with the exact runtime DLL and record the API version and hashes.
2. Verify whether WorkerW child HWND recreation actually makes playback visible on each virtual desktop. Do not assume route events or HWND creation prove visibility.
3. Add host validity monitoring and recovery after Explorer restart / invalid HWND; define behavior when the virtual-desktop event stream disconnects.
4. Harden playback lifecycle state and position restoration; avoid stale queued position events and ensure stopped/failed sessions are not restarted unexpectedly.
5. Add regression tests for rapid desktop switching, paused playback, media replacement, worker shutdown, and host invalidation where testable.
6. Validate GIF transparency/frame timing, codec failures, repeated replacement, long-running playback, display changes, suspend/resume, and multi-monitor behavior.
7. Audit the exact libmpv DLL, transitive dependencies, corresponding sources/build recipe, hashes, notices, and LGPL obligations before redistribution.
8. Run Windows profiling and record machine/scenario metadata before making performance claims.

## Workspace map

- `apps/wust-app`: eframe UI, navigation, user interaction, and worker orchestration.
- `crates/wust-core`: platform-independent image validation/rendering, placement, and virtual-desktop policy types.
- `crates/wust-storage`: managed image library, manifest, favorites/placement persistence, and virtual-desktop settings persistence.
- `crates/wust-platform-windows`: Windows wallpaper API, virtual-desktop adapter, WorkerW host lifecycle, and route snapshots.
- `crates/wust-media`: dynamically loaded libmpv session and typed worker API.
- `experiments/libmpv-poc`: isolated historical/reproduction experiments; not the production runtime.
- `docs/`: architecture, feature contracts, roadmaps, testing, licensing, and profiling evidence.

Dependency direction:
- wust-app -> wust-core, wust-storage, wust-platform-windows, wust-media (Windows target).
- wust-storage -> wust-core.
- wust-core must not depend on egui, storage, or Windows APIs.
- Keep libmpv handles and function pointers inside the wust-media worker.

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

- Keep changes scoped, small, testable, and on `dev` unless instructed otherwise.
- Read the relevant feature contract before changing native hosting or media lifecycle.
- Keep potentially expensive decode, disk, render, and platform operations off the egui update thread.
- Bound concurrency and image dimensions; avoid one worker per library item.
- Add unit/regression tests and keep README, docs, and this handoff synchronized.
- Distinguish implemented, compiled, runtime-tested, profiled, planned, and release-ready states.
