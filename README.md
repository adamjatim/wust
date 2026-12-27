# Wust

Wust is an open-source desktop wallpaper manager built with Rust. The established application target is Windows, with static wallpaper and a managed local media library as the product foundation. Animated playback and virtual-desktop hosting are integrated experimentally and are not yet release-ready.

> **Project status:** active pre-release development. See the [current roadmap](docs/roadmap.md) for implementation state and next milestones.

## Current capabilities

- Select, validate, preview, and apply PNG, JPEG, WebP, and BMP wallpapers.
- Choose Fill, Fit, Stretch, or Center placement, with focal positioning and non-destructive crop controls.
- Import still images, GIFs, and common local video containers into one managed library.
- Search library entries, inspect metadata, mark favorites, rescan missing files, and safely remove Wust-managed copies.
- Detect duplicate imports using SHA-256 content hashes.
- Persist library metadata and placement settings in a versioned JSON manifest.
- Run preview decoding, visible thumbnail work, and final wallpaper rendering outside the UI update loop.
- Experiment with GIF/video playback through a worker-owned libmpv integration and a Windows WorkerW host.
- Configure local runtime paths, storage locations, logs, window dimensions, and selected performance defaults through `.env`.

Animated playback, desktop-switch visibility, Explorer recovery, multi-monitor behavior, GIF correctness, long-run stability, clean-machine packaging, and multimedia redistribution compliance still require acceptance testing. See the [v0.4 update report](docs/versions/v0.4/UPDATE.md).

## Run from source

Requirements:
- Windows 10 or later for the established static wallpaper workflow.
- A stable Rust toolchain and Cargo.
- A compatible Windows build for virtual-desktop integration.

Clone the repository, configure the local environment, and run:

```powershell
if (!(Test-Path .env)) { Copy-Item .env.example .env }
cargo run -p wust-app
```

Adjust the values in `.env` for local runtime paths and preferences. Process/OS environment variables take precedence. See the [development configuration guide](docs/development.md#environment-configuration). Do not commit `.env`, proprietary assets, or locally supplied runtime binaries.

Development logs are written under `logs/dev/` by default; release logs use the configured application data directory. See [logs/README.md](logs/README.md).

## Project updates

Version folders contain one concise `UPDATE.md` per milestone. These reports summarize scope, implementation state, and outstanding acceptance work; they are not release announcements.

- [v0.4 — Animated wallpaper integration](docs/versions/v0.4/UPDATE.md)
- [v0.3 — Local wallpaper library](docs/versions/v0.3/UPDATE.md)
- [v0.2 — UI refinement](docs/versions/v0.2/UPDATE.md)
- [v0.1 — Initial foundation](docs/versions/v0.1/UPDATE.md)

The displayed application version is sourced from the root Cargo workspace version.

## Documentation

Start with the [documentation index](docs/README.md).

- [Current roadmap and implementation status](docs/roadmap.md)
- [Architecture](docs/architecture.md)
- [Development guide](docs/development.md)
- [Testing guide](docs/testing.md)
- [Multimedia engine](docs/multimedia-engine.md)
- [Virtual-desktop contract](docs/virtual-desktop-architecture.md)
- [Windows live-wallpaper validation](docs/live-video-virtual-desktop-testing.md)
- [Performance profiling](docs/performance/profiling.md)
- [Isolated libmpv experiment](docs/multimedia-poc.md)

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening an issue or pull request. Contributor pull requests target `dev`; maintainer promotion pull requests move reviewed changes from `dev` to protected `main`.

## License

Wust is dual-licensed under either the MIT License or Apache License 2.0, at your option. See [LICENSE](LICENSE), [LICENSE-MIT](LICENSE-MIT), and [LICENSE-APACHE](LICENSE-APACHE). Third-party components retain their own licenses; see [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
