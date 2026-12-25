# Wust

A lightweight desktop wallpaper manager for Windows, built with Rust.

Wust is in active pre-release development. The production application currently delivers static wallpaper and local-library management. The root workspace now also contains virtual-desktop policy, persistence, a Windows desktop-event adapter, and a dedicated-thread WorkerW host surface; live animated wallpaper playback and cross-desktop routing are not yet available.

## Current capabilities

- Select, validate, preview, and apply static PNG, JPEG, WebP, and BMP wallpapers.
- Fill, Fit, Stretch, and Center placement with a non-destructive crop viewport, focal position, and aspect-preserving crop zoom.
- Apply wallpapers at the primary display resolution through the Windows wallpaper API.
- Import multiple images into a local library, with SHA-256 duplicate detection.
- Browse/search library entries, inspect metadata, bookmark favorites, rescan missing files, and remove Wust-managed copies.
- Persist library metadata and placement in an atomic, versioned JSON manifest.
- Use System, Light, or Dark theme.
- Keep expensive preview decoding, thumbnail decoding, and wallpaper Apply work off the UI thread. Gallery thumbnail decoding is lazy (visible tiles only), limited to two workers, bounded to 240 x 140 pixels, and retained in a 256-entry texture cache.

Import currently remains synchronous and is a known profiling target.

## Project status and roadmap

- **v0.1 — Static wallpaper foundation:** implemented.
- **v0.2 — UI refinement and metadata:** implemented; see [testing guide](docs/testing.md) and [release-readiness audit](docs/release-readiness-v0.2.md).
- **v0.3 — Wallpaper management:** local library, import, duplicate detection, thumbnails, favorites, safe removal, and crop placement are implemented in the dev branch; validation and Windows acceptance work continue. See [v0.3 roadmap](docs/roadmap-v0.3.md).
- **v0.4 — Animated wallpapers:** isolated Phase A runtime/decode, Phase B visible H.264 playback, and primary-desktop WorkerW visual smoke have passed maintainer-run Windows tests using the GPL package. The root workspace now contains Global/Per-desktop assignment models, persistent settings, and a winvd-backed virtual-desktop adapter. These are infrastructure only: WorkerW routing, live playback, mode UI, LGPL verification, GIF support, Explorer recovery, multi-monitor behavior, and stability acceptance remain open. See [v0.4 roadmap](docs/roadmap-v0.4.md) and the [PoC run guide](experiments/libmpv-poc/README.md).

## Data and safety

On Windows, the managed library is stored under the user's LocalAppData Wust directory. Importing copies files into Wust storage and never moves, modifies, or deletes the original source. Removing an entry deletes only Wust-managed copies. The manifest stores metadata and relative paths; generated JPEG thumbnails have a maximum dimension of 480 px.

## Documentation

Start with the [documentation index](docs/README.md) for the recommended reading order and status of project documents.

- [Agent handoff and project operating guide](AGENTS.md) — current capabilities, architecture, workflow, and next steps for coding agents.
- [Architecture](docs/architecture.md)
- [Virtual desktop architecture and implementation contract](docs/virtual-desktop-architecture.md)
- [Development guide](docs/development.md)
- [v0.3 roadmap](docs/roadmap-v0.3.md)
- [v0.4 animated wallpaper roadmap](docs/roadmap-v0.4.md)
- [libmpv proof-of-concept plan](docs/multimedia-poc.md)
- [isolated libmpv runtime PoC](experiments/libmpv-poc/README.md)
- [Git Bash libmpv PoC test runner](scripts/test-libmpv-poc.sh)\n- [PowerShell libmpv PoC test runner](scripts/test-libmpv-poc.ps1)
- [Windows profiling analysis](docs/performance/profile-analysis-20261225.md)
- [Performance profiling and benchmark instructions](docs/performance/profiling.md)
- [Thumbnail benchmark log](docs/performance/thumbnail-benchmark.log)
- [Multimedia engine / libmpv proposal](docs/multimedia-engine.md)

## Performance validation

Run the repeatable thumbnail benchmark on Windows:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1

For release-profile thumbnail measurements:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1 -Release

For CPU and memory samples, start Wust with a representative library loaded and run:

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

No numeric performance budget is accepted until representative measurements are recorded. See [profiling documentation](docs/performance/profiling.md).

## License

The project license has not yet been selected. Until a license is added, all rights are reserved by the copyright holder.