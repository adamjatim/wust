# Multimedia engine and libmpv integration

**Status:** An initial production-workspace `wust-media` worker, a Windows WorkerW + libmpv smoke binary, and the unified Wallpaper workspace are integrated on `dev`. The app-level runtime also connects the virtual-desktop router to the player in Global mode. The router now detects an invalid active WorkerW HWND and retries host recreation after Explorer restarts; real-machine recovery acceptance and virtual-desktop visual continuity remain open, as do GIF acceptance, packaging, and LGPL redistribution review.

See [the v0.4 roadmap](roadmap-v0.4.md), [virtual-desktop architecture](virtual-desktop-architecture.md), and [rendering/runtime/lifecycle decision record](rendering-runtime-lifecycle-v0.4.md).

## Current implementation

### wust-media

The `crates/wust-media` crate dynamically loads libmpv using `libloading`. It owns the library handle, function pointers, mpv handle, command processing, event polling, and teardown on a dedicated worker thread.

Current commands:

- `Load(PathBuf)`
- `Play`, `Pause`, `Resume`, `Stop`
- `SeekSeconds(f64)`, `QueryPosition`
- `SetMuted(bool)`, `SetVolume(f64)`, `SetLooping(bool)`, `SetVideoLayout(VideoLayout)`
- `Shutdown`

Current events:

- `EngineReady { api_major, api_minor }`
- `StartFile`, `FileLoaded`, `VideoReconfigured`, `PlaybackRestarted`
- `PositionChanged { seconds }`, `EndFile`
- `PositionQueried { request_id, seconds }` — correlated response to an explicit position snapshot request.
- `DesktopTransitionTiming { teardown_ms, spawn_ms, first_frame_ms }` — app-runtime measurement of desktop handoff stages.
- `ShutdownComplete`
- `Error { operation, message }`

The public API exposes command/event channels and a deterministic shutdown method that joins the worker. This is an initial worker scaffold, not a complete product media engine.

### Windows presentation and app integration

- `wust-platform-windows` creates a primary-display child HWND under the discovered Explorer WorkerW layer and owns its message pump/thread.
- `VirtualDesktopHostRouter` listens for desktop events, resolves Global/Per-desktop media assignments, creates a new host on desktop changes, and retains old hosts until the consumer releases them.
- The Wallpaper workspace selects still or animated media from one Library. Playback controls appear contextually for GIF/video entries; there is no separate Live page.
- The shared placement model is mapped to libmpv video layout properties, including Fill/Fit/Stretch/Center, zoom, and focal alignment.
- `LiveWallpaperRuntime` in the app starts the router in Global mode, starts libmpv against the current HWND, and coordinates route changes. It starts the destination player while retaining the previous player/host, then stops the retired player and releases its host after the new session reports `PlaybackRestarted`. This overlaps startup with teardown and reduces the critical path for desktop switching. The runtime restores the last observed position and paused state after FileLoaded.
- GIF/video files are copied into the same managed Library manifest and media directory as still images. Video imports attempt to extract one full-resolution lossless PNG frame at 50% of the probed duration using FFmpeg/FFprobe. Wust stores that frame separately as a full-resolution PNG poster alongside the managed video, and derives a 480×270 JPEG thumbnail from it for the Library and in-app preview. The full-resolution PNG poster is retained as a derived Library asset for a future in-host startup surface. It is not applied to the persistent Windows desktop wallpaper; reduced-size images remain app presentation assets only. If extraction is unavailable, the app thumbnail falls back to a neutral placeholder and no low-resolution placeholder is promoted to desktop wallpaper. Re-importing an existing video retries and repairs both derived assets. GIF thumbnail extraction remains pending.
- Per-desktop assignment types and persistence exist, but the current UI/runtime path configures Global mode only.

### Validation boundary

A successful build or route update is not proof that video is visible behind desktop icons on every virtual desktop. The WorkerW host source documents that it does not pin the surface across virtual desktops. The implementation still needs real Windows acceptance for destination visibility, repeated switching, Explorer restart and host recreation, multi-monitor/display changes, suspend/resume, GIF transparency and frame timing, error paths, and long-running stability. Destination startup currently has no in-host poster surface, so a brief reveal of the native Windows wallpaper can occur during desktop switching.

Position snapshots now use request-correlated `PositionQueried` responses. The runtime accepts only the response matching its active request ID, preventing an older queued playback notification from being mistaken for the handoff snapshot. Desktop handoffs also emit teardown, player-spawn, and first-frame timing for diagnosis.

On Windows, live wallpaper commands and playback events are appended to `%LOCALAPPDATA%\\Wust\\logs\\live-wallpaper.log`. This diagnostic log is intended to capture lifecycle ordering and playback errors during long-running/idle tests. It is local-only and may contain the selected media path.

## Runtime configuration

The runtime DLL is supplied locally. Set `WUST_LIBMPV_PATH` to the DLL path or use the documented repository-local development layout:

```text
vendor/libmpv/windows-x86_64/bin/libmpv-2.dll
```

Runtime DLLs are intentionally not committed. Use [setup-libmpv.ps1](../scripts/setup-libmpv.ps1) to validate a locally supplied runtime. The script does not download, modify, or certify it.

Configure the local paths in the project-root `.env` (copied from `.env.example`):

```dotenv
WUST_LIBMPV_PATH=vendor/libmpv/windows-x86_64/bin/libmpv-2.dll
WUST_FFMPEG_PATH=vendor/ffmpeg/windows-x86_64/bin/ffmpeg.exe
WUST_FFPROBE_PATH=vendor/ffmpeg/windows-x86_64/bin/ffprobe.exe
WUST_LIVE_MUTED=true
WUST_LIVE_LOOPING=true
```

The complete supported configuration (data/cache/log paths, window dimensions, preview/thumbnail bounds, and crop zoom) is documented in [the development guide](development.md#supported-settings) and `.env.example`. `RUST_LOG` is not currently used by the application logging implementation.

The app loads `.env` at startup through `dotenvy`; existing process/OS environment variables retain precedence. Relative paths are resolved from the process working directory, so launch development commands from the repository root. The exact runtime and its dependent DLLs must be available to the process. Do not assume a successful local launch proves clean-machine packaging.

FFprobe supplies the duration; FFmpeg seeks to its midpoint and emits one lossless PNG frame at the source video's decoded dimensions. Wust stores this frame as a full-resolution PNG poster asset, then derives a separate 480×270 JPEG for app surfaces. The poster is currently retained but not rendered during live-player startup. If a configured `.env` executable path does not exist, Wust also tries `ffprobe`/`ffmpeg` from `PATH`. If either tool is unavailable or extraction fails, import continues with a neutral app thumbnail placeholder; the placeholder is never used as a desktop wallpaper. Re-import the same video to retry poster and thumbnail generation after installing/configuring the tools.

## Smoke tests

Production-workspace smoke binary:

```powershell
cargo run -p wust-app --release --bin live-wallpaper-smoke -- "C:\path\to\sample.mp4" 120
```

This isolates the production WorkerW host and libmpv worker from the eframe UI. It is a manual Windows test and does not replace the complete [live-video validation guide](live-video-virtual-desktop-testing.md).

The isolated `experiments/libmpv-poc` binaries remain historical/manual reproduction tools and are excluded from the root workspace.

## Rendering boundary

The current presentation path uses libmpv's native `wid` target with a WorkerW child HWND; eframe remains the control plane. This is distinct from rendering libmpv frames into an egui texture. Live playback does not call `SPI_SETDESKWALLPAPER` and does not modify the user's persistent Windows wallpaper. The full-resolution PNG poster is currently retained as a Library asset but is not displayed during player startup; the WorkerW/libmpv surface becomes visible when libmpv begins presenting. This deliberately avoids replacing the user's wallpaper with a temporary still or creating a race between a system-wallpaper update and an active/retiring WorkerW player. A future poster surface must be hosted inside the same WorkerW ownership boundary and be hidden only after the first valid video frame. Stopping playback or closing Wust shuts down libmpv before releasing its WorkerW host, revealing the unchanged Windows wallpaper. The app locks eframe 0.31.x; confirm the resolved renderer and feature graph rather than relying solely on upstream defaults. Do not assume libmpv shares eframe's graphics context or resources.

See [rendering/runtime/lifecycle decision record](rendering-runtime-lifecycle-v0.4.md) for thread ownership, presentation alternatives, teardown order, and acceptance gates.

## Packaging and licensing

Do not redistribute a libmpv runtime until the exact archive and all dependent libraries have been audited. Record:

- Archive origin, version, architecture, and cryptographic hashes.
- Complete DLL/dependency inventory and corresponding license/notice files.
- Source provenance and build recipe sufficient to establish binary correspondence.
- Applicable mpv, FFmpeg, and transitive dependency license obligations.
- Clean Windows x64 behavior without developer PATH leakage.
- User ability to replace/modify the LGPL library where required.

The mpv v0.42.0 Windows x86_64 LGPL asset is a candidate, not an approved redistributable. This is an engineering compliance checklist, not legal advice.

## Next engineering work

1. Use transition timing measurements to identify whether teardown, player startup, or first-frame readiness dominates desktop-switch latency; evaluate reuse/pre-warming only after HWND lifecycle safety is established.
2. Monitor invalid HWNDs and define recovery after Explorer restart; reconnect or fail clearly when the desktop event stream closes.
3. Validate visible playback across virtual desktops on supported Windows builds.
4. Test media replacement, shutdown ordering, rapid switching, and long-duration playback.
5. Validate GIF transparency/variable frame delays, codecs, and failure reporting.
6. Validate multi-monitor and display/DPI changes.
7. Complete runtime provenance, packaging, and LGPL review before distribution.
