# Architecture

Wust is a Windows desktop wallpaper manager built as a Rust workspace. The application UI is separated from image-domain logic, persistence, operating-system integration, and media playback.

## Workspace responsibilities

1. **wust-app** owns the eframe/egui UI, page navigation, user interactions, background task coordination, and live-runtime orchestration.
2. **wust-core** contains platform-independent image validation, metadata, placement/focal/crop settings, exact-resolution wallpaper rendering, and Global/Per-desktop assignment policy.
3. **wust-storage** owns the unified still/animated media library, safe managed paths, import transactions, thumbnails, favorites, placement metadata, versioned manifests, and virtual-desktop settings persistence.
4. **wust-platform-windows** contains display discovery, static wallpaper API integration, virtual-desktop enumeration/events, WorkerW child-window lifecycle, and `VirtualDesktopHostRouter`.
5. **wust-media** dynamically loads libmpv and owns its session and event loop on a dedicated worker thread. It exposes typed commands/events and does not expose libmpv handles to the UI.

Dependency direction:

```text
wust-app
  ├── wust-core
  ├── wust-storage -> wust-core
  ├── wust-platform-windows -> wust-core
  └── wust-media (Windows target)
```

Keep wust-core independent from egui, storage, and Windows APIs. Keep libmpv handles, function pointers, event polling, and player teardown inside the wust-media worker.

## Static wallpaper flow

1. The user selects a supported static image through the file picker or local library.
2. wust-core validates and decodes the image and extracts dimensions, format, and file size.
3. Full-resolution decode and preview downscaling run in a worker; the UI preview is bounded.
4. The UI previews Fill, Fit, Stretch, or Center placement. Fill supports focal positioning and aspect-preserving crop zoom; the crop viewport is non-destructive.
5. On Apply, a worker renders the final image at primary-display resolution and the Windows platform crate persists a BMP and invokes the Windows wallpaper API.
6. The UI receives completion/error state through a channel.

The cached BMP is retained because Windows needs a stable file path after the operation returns.

## Library flow

The managed library lives under `%LOCALAPPDATA%/Wust` on Windows.

- Import copies supported still images, GIFs, and common local video containers into one collection; originals remain untouched.
- SHA-256 detects duplicate content independently of filename.
- JPEG thumbnails are generated with a bounded maximum dimension.
- Visible thumbnail decoding is lazy, asynchronous, and concurrency-limited.
- The manifest stores relative media/thumbnail paths, media kind, metadata, favorite state, placement, and focal/crop settings; existing entries default to `image` through a serde default, and writes use atomic replacement.
- Animated media currently receives a neutral generated thumbnail; frame extraction and source-dimension probing remain pending.
- Managed path APIs validate paths before reading or deleting files.
- Missing image/thumbnail state can be rescanned and surfaced in the UI.

## UI pages

- **Wallpaper:** shared static/animated media selection, placement/crop controls, metadata, preview, and Apply. Playback controls appear contextually for animated entries.
- **Library:** one collection for still images, GIFs, and video; search, import, favorites, rescan, and thumbnail grid.
- **Settings:** theme preferences.

Animated playback remains experimental and is not release-ready. The app currently uses Global routing. Per-desktop assignment policy and persistence exist in core/storage/router, but assignment editing is not exposed in the app UI.

## Worker and responsiveness policy

Potentially expensive work must not execute inside the egui update loop:

- Image decode and preview downscale: worker thread.
- Thumbnail decode/downscale: bounded background workers.
- Final wallpaper render, file write, and Windows apply: worker thread.
- Live playback: dedicated libmpv worker plus an app-level orchestration worker.
- Import currently performs storage work synchronously and remains a profiling target.

UI texture creation/upload occurs on the UI thread, with pixel payloads bounded before upload.

## Live playback and virtual-desktop routing (experimental)

The current app-level runtime uses this ownership model:

1. wust-platform-windows owns the virtual-desktop event subscription and WorkerW host HWNDs.
2. VirtualDesktopHostRouter resolves the active desktop's media assignment and creates a fresh primary-display WorkerW host when the active desktop changes.
3. The router retains retired hosts until the playback consumer has stopped and joined the player, then the consumer acknowledges them with `release_retired_hosts()`.
4. wust-media owns libmpv and its native-window presentation target on a dedicated worker thread.
5. wust-app starts the router in Global mode, starts the player against the active HWND, and coordinates route changes. On a route update it captures the last observed position/state, starts a new player on the destination HWND while retaining the previous player/host, and only stops the retired player and releases its host after the new session reports `PlaybackRestarted`. This overlaps startup with teardown; the runtime restores position/paused state after `FileLoaded`.

The app currently configures Global mode only. Per-desktop assignment policy and persistence are implemented below the UI layer but are not yet user-configurable. Video placement is passed as a `VideoLayout` to libmpv; the runtime reports teardown, spawn, and first-frame timing after a desktop switch.

### Known limitations and validation gates

- The WorkerW/Progman host relies on undocumented Explorer behavior. Its source documentation explicitly warns that it does not pin the surface across virtual desktops.
- `VirtualDesktopHostRouter` monitors active WorkerW HWND validity and retries host recreation (`DesktopRouteReason::HostRecreated`) on a bounded cadence after Explorer invalidates the hierarchy; event-listener reconnection after channel disconnect and real-Windows Explorer-restart acceptance remain open.
- Route handoff requests an explicit position snapshot with a monotonically advancing request ID; only the matching `PositionQueried` response can update the saved playback position. Ordinary position notifications cannot satisfy the handoff query.
- Creating a new HWND and receiving a route event do not prove that video is visible on the destination desktop.
- Multi-monitor routing, display/DPI changes, lock/unlock, suspend/resume, event-listener reconnection, and long-duration playback still require Windows testing.
- GIF transparency/frame timing, codec failures, and repeated media replacement need explicit acceptance tests.
- The exact libmpv runtime, dependent DLLs, source provenance, hashes, notices, and LGPL obligations must be audited before redistribution.

Static wallpaper apply remains an independent path and must not regress.

## Related documents

- [Documentation index](README.md)
- [Development guide](development.md)
- [Testing guide](testing.md)
- [Virtual desktop architecture contract](virtual-desktop-architecture.md)
- [v0.4 animated wallpaper roadmap](roadmap-v0.4.md)
- [Rendering/runtime/lifecycle decision record](rendering-runtime-lifecycle-v0.4.md)
