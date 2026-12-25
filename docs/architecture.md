# Architecture

Wust is a Windows desktop wallpaper manager built as a small Rust workspace. The application UI is intentionally separate from image-domain logic, persistence, and operating-system integration.

## Workspace responsibilities

1. **wust-app** owns the eframe/egui desktop UI, page navigation, user interactions, and worker orchestration.
2. **wust-core** contains platform-independent image validation, metadata extraction, focal/crop settings, and exact-resolution wallpaper rendering.
3. **wust-storage** owns the local wallpaper library's filesystem layout, import transactions, thumbnails, favorites, placement metadata, and versioned manifest.
4. **wust-platform-windows** contains Windows display discovery, wallpaper image persistence, and Windows desktop wallpaper API integration.
5. **wust-media** is a proposed future crate; it does not exist in the current workspace.

Dependency direction:

    wust-app
      - wust-core
      - wust-storage -> wust-core
      - wust-platform-windows -> wust-core

wust-core must not depend on egui, storage, or Windows APIs.

## Static wallpaper flow

1. The user selects a supported static image (PNG, JPEG, WebP, or BMP) through the native file picker or local library.
2. wust-core validates the file and extracts dimensions, format, and file size.
3. Full-resolution decode and preview downscaling happen in a worker thread. The UI preview is bounded to 1280 px on its longest edge.
4. The UI renders Fill, Fit, Stretch, or Center placement. Fill supports a normalized focal point and an aspect-preserving crop zoom. The dashed crop viewport is non-destructive; it describes the visible region and does not modify the source file.
5. On Apply, a worker calls the Windows platform crate. wust-core renders the final wallpaper at the primary display dimensions; the platform crate persists a BMP and invokes the Windows wallpaper API.
6. The UI receives completion/error state through a channel rather than waiting synchronously.

The cached BMP is retained because Windows needs a stable file path after the operation returns.

## Library flow

The v0.3 library stores imported copies under %LOCALAPPDATA%/Wust on Windows:

    Wust/
      library/
      thumbnails/
      manifest.json
      wallpaper.bmp

- Import supports multiple PNG, JPEG, WebP, and BMP files.
- Imports copy files; originals remain untouched.
- SHA-256 detects identical content regardless of filename.
- JPEG thumbnails are generated during import with a 480 px maximum dimension.
- Gallery thumbnail decoding is lazy (visible tiles only), asynchronous, limited to two concurrent decoder workers, and bounded to 240 x 140 pixels before UI texture upload. The texture cache retains at most 256 entries and evicts older items.
- The UI caches successful and failed thumbnail loads to avoid repeated work.
- The JSON manifest stores relative paths, metadata, favorite state, placement, and focal point/crop zoom. Manifest writes use atomic replacement.
- Managed path APIs validate paths before reading or deleting files.
- Missing image/thumbnail state can be rescanned and surfaced in the UI.

## UI responsibilities

The toolbar exposes Wallpaper, Library, and Settings navigation plus contextual primary actions. The Wallpaper page contains placement controls, crop controls, metadata, and a preview. The Library page contains search, import, favorites, rescan, and a thumbnail grid. Settings contains theme preferences.

Preview and crop selection never modify the original image. Crop zoom and focal position are persisted with library entries and passed to the same platform-independent renderer used for the final output.

## Worker and responsiveness policy

Potentially expensive work must not execute inside the egui update loop:

- Full-resolution image decode and preview downscale: worker thread.
- Thumbnail decode and downscale: at most two background workers.
- Final wallpaper render, BMP write, and Windows apply: worker thread.
- Import remains a known synchronous path and is a profiling target.

UI texture creation/upload occurs on the UI thread, but the pixel payload is bounded before upload.

## Future multimedia architecture

Animated wallpaper support is not implemented. See [multimedia-engine.md](multimedia-engine.md) for the engine proposal and [v0.4 roadmap](roadmap-v0.4.md) for the proof-of-concept gates, parallel work tracks, and acceptance criteria. The intended boundary is a future wust-media crate owning a libmpv session on a dedicated worker thread, while wust-platform-windows owns WorkerW/Progman desktop hosting. GIF, video, audio, pause/resume, seek, volume, and FPS pacing are planned capabilities only.
