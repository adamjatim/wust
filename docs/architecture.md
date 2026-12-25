# Architecture

Wust is a Windows desktop wallpaper manager built as a Rust workspace. The application UI is separated from image-domain logic, persistence, Windows integration, and media playback.

## Workspace responsibilities

1. **wust-app** owns the eframe/egui UI, page navigation, user interactions, and orchestration between storage, platform hosting, and playback workers.
2. **wust-core** contains platform-independent image validation, metadata, placement/focal/crop settings, exact-resolution wallpaper rendering, and Global/Per-desktop assignment policy.
3. **wust-storage** owns the local image library, safe managed paths, import transactions, thumbnails, favorites, placement metadata, versioned manifests, and virtual-desktop settings persistence.
4. **wust-platform-windows** contains display discovery, static wallpaper API integration, virtual-desktop enumeration/events, WorkerW child-window lifecycle, and the event-driven host router.
5. **wust-media** dynamically loads libmpv and owns the player session on a dedicated worker thread. It exposes typed commands/events and does not expose libmpv handles to the UI.

Dependency direction:

```text
wust-app
  ├── wust-core
  ├── wust-storage -> wust-core
  ├── wust-platform-windows -> wust-core
  └── wust-media (Windows target)
```

Keep wust-core independent from egui, storage, and Windows APIs. Keep all libmpv handles, function pointers, event polling, and teardown inside the wust-media worker.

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

- Import copies supported images; originals remain untouched.
- SHA-256 detects duplicate content independently of filename.
- JPEG thumbnails are generated with a bounded maximum dimension.
- Visible thumbnail decoding is lazy, asynchronous, and concurrency-limited.
- The JSON manifest stores relative paths, metadata, favorite state, placement, and focal/crop settings; writes use atomic replacement.
- Managed path APIs validate paths before reading or deleting files.
- Missing image/thumbnail state can be rescanned and surfaced in the UI.

## UI pages

- **Wallpaper:** static image selection, placement/crop controls, metadata, preview, and Apply.
- **Library:** search, import, favorites, rescan, and thumbnail grid.
- **Live:** experimental local GIF/video selection and Apply/Pause/Resume/Stop controls on Windows.
- **Settings:** theme preferences.

The Live page is present in the application, but its presence must not be confused with release readiness. Runtime behavior still requires manual Windows acceptance.

## Worker and responsiveness policy

Potentially expensive work must not execute inside the egui update loop:

- Image decode and preview downscale: worker thread.
- Thumbnail decode/downscale: bounded background workers.
- Final wallpaper render, file write, and Windows apply: worker thread.
- Live playback: dedicated libmpv worker plus an app-level orchestration worker.
- Import currently performs storage work synchronously and remains a profiling target.

UI texture creation/upload occurs on the UI thread, with pixel payloads bounded before upload.

## Live playback and virtual-desktop routing (experimental)

The live runtime currently follows this ownership model:

- wust-platform-windows owns WorkerW host HWNDs and virtual-desktop notifications.
- VirtualDesktopHostRouter resolves the active desktop's media assignment and creates a fresh primary-display WorkerW host on route changes.
- The router retains retired hosts until the playback consumer has stopped and joined the player, then the consumer acknowledges them with `release_retired_hosts()`.
- wust-media owns libmpv and its native-window presentation target on a dedicated worker thread.
- wust-app orchestrates the route transition: capture position/play-pause state, stop/join the old player, release retired hosts, start a new player on the new HWND, and restore state after FileLoaded.

The current Live page configures **Global** mode. Per-desktop policy, stable desktop GUID assignments, and persistence exist in core/storage/router, but per-desktop assignment editing is not exposed in the UI.

### Validation limits

WorkerW/Progman behavior is undocumented Explorer behavior. A successful compile, CI run, desktop-change event, or HWND creation does not prove that video is visible on the destination virtual desktop. The host implementation itself documents that it does not pin a surface across virtual desktops.

Still-open acceptance includes:
- Visual playback and cross-desktop visibility on supported Windows builds.
- Explorer restart and invalid-host recovery.
- Correct playback position/state restoration through rapid switching.
- Multi-monitor and display/DPI changes.
- GIF transparency and variable frame delays; codec/error handling.
- Repeated media replacement, long-run stability, and deterministic shutdown.
- Exact libmpv runtime/dependency/source provenance and LGPL redistribution audit.

Static image apply remains an independent path and must not regress.

## Related documents

- [Documentation index](README.md)
- [Virtual desktop architecture contract](virtual-desktop-architecture.md)
- [Rendering/runtime/lifecycle decision record](rendering-runtime-lifecycle-v0.4.md)
- [v0.4 animated wallpaper roadmap](roadmap-v0.4.md)
- [Development guide](development.md)
- [Testing guide](testing.md)
