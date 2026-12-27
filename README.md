# Wust

A Windows desktop wallpaper manager built with Rust.

Wust is in active pre-release development. The static wallpaper and local-library workflows are the established product foundation. The `dev` branch also contains an experimental animated-wallpaper path built around libmpv, a native WorkerW presentation host, and virtual-desktop routing. Still images, GIFs, and videos now share one Library manifest and Wallpaper workspace. Animated playback is integrated into the application, but it is not yet release-ready and has not completed the full Windows acceptance matrix.

## Current capabilities

### Static wallpaper and library

- Select, validate, preview, and apply PNG, JPEG, WebP, and BMP wallpapers.
- Fill, Fit, Stretch, and Center placement with a non-destructive crop viewport, focal position, and aspect-preserving crop zoom.
- Apply at primary-display resolution through the Windows wallpaper API.
- Import still images, GIFs, and common local video containers into one managed library, with SHA-256 duplicate detection.
- Browse and search entries, inspect metadata, favorite items, rescan missing files, and remove Wust-managed copies.
- Persist library metadata and placement in a versioned JSON manifest with atomic replacement.
- Use System, Light, or Dark themes.
- Decode previews and visible gallery thumbnails in bounded background workers; final wallpaper rendering and Apply also run off the UI thread.

Import currently performs storage work synchronously and remains a profiling target.

### Experimental animated wallpaper on `dev`

- The `wust-media` crate dynamically loads libmpv and owns the player session on a dedicated worker thread.
- Typed playback commands/events cover media loading, play, pause, resume, stop, seek, position, mute, volume, looping, errors, and shutdown.
- The Windows platform crate provides virtual-desktop discovery/events, a primary-display WorkerW child-window host, and `VirtualDesktopHostRouter`.
- The eframe application uses one Wallpaper workspace for static and animated media; playback controls appear contextually for GIF/video selections.
- The app-level `LiveWallpaperRuntime` starts the router in Global mode, attaches libmpv to its HWND, and on route changes stops/joins the old player before releasing retired hosts and creating a player for the new route. It restores the last observed position and paused state after the new file loads.

These are implementation facts, not release-acceptance claims. Cross-desktop visibility, Explorer restart recovery, stale-host recovery, multi-monitor behavior, GIF correctness, long-run stability, clean-machine packaging, and LGPL redistribution compliance still require validation. The current app UI uses Global mode; Per-desktop policy and persistence exist in core/storage/router but assignment editing is not exposed in the UI. The WorkerW implementation relies on undocumented Explorer behavior.

## Project status and roadmap

- **v0.1 — Static wallpaper foundation:** implemented.
- **v0.2 — UI refinement and metadata:** implementation delivered; see the historical [release-readiness audit](docs/release-readiness-v0.2.md).
- **v0.3 — Wallpaper management:** local library, import, duplicate detection, thumbnails, favorites, safe removal, and crop placement are implemented on `dev`; Windows acceptance and profiling follow-up remain. See [v0.3 roadmap](docs/roadmap-v0.3.md).
- **v0.4 — Animated wallpapers:** production-workspace media worker, unified Wallpaper workspace, shared media Library, WorkerW host, and Global-mode route orchestration are integrated. Full Windows runtime acceptance and packaging/legal gates remain open. See [v0.4 roadmap](docs/roadmap-v0.4.md), [runtime decision record](docs/rendering-runtime-lifecycle-v0.4.md), and [Windows validation guide](docs/live-video-virtual-desktop-testing.md).

## Data and safety

On Windows, managed library data is stored under the user's LocalAppData Wust directory. Import copies files into Wust storage and never moves, modifies, or deletes the original source. Removing an entry deletes only Wust-managed copies. The manifest stores relative paths.

Animated media is copied into the same managed Library as still images. It currently receives a neutral generated thumbnail; frame extraction and animated preview remain pending. Crop/placement settings are passed to libmpv, but require manual Windows validation.

## Documentation

Start with the [documentation index](docs/README.md).

- [Agent handoff](AGENTS.md)
- [Architecture](docs/architecture.md)
- [Development guide](docs/development.md)
- [Testing guide](docs/testing.md)
- [Virtual desktop architecture contract](docs/virtual-desktop-architecture.md)
- [v0.3 roadmap](docs/roadmap-v0.3.md)
- [v0.4 animated wallpaper roadmap](docs/roadmap-v0.4.md)
- [Rendering/runtime/lifecycle decision record](docs/rendering-runtime-lifecycle-v0.4.md)
- [Windows live-video validation guide](docs/live-video-virtual-desktop-testing.md)
- [Multimedia engine and libmpv integration](docs/multimedia-engine.md)
- [Isolated libmpv proof of concept](experiments/libmpv-poc/README.md)

## Performance validation

Run the repeatable thumbnail benchmark on Windows:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1

For release-profile thumbnail measurements:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1 -Release

For CPU and memory samples, start Wust with a representative library loaded and run:

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

No numeric performance budget is accepted until representative measurements are recorded. See [profiling documentation](docs/performance/profiling.md).

## License

- Source code: [LICENSE](LICENSE)
- Third-party dependencies and external runtime licenses: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)
