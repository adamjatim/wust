# Wust

A lightweight, open-source live wallpaper application for Windows, built with Rust.

Wust is in early development. The first milestone focuses on a reliable static-wallpaper foundation; animated wallpaper support is a later research milestone.

## Project status

Pre-release development. APIs and project structure may change.

## Roadmap

- **v0.1.0 — Static Wallpaper Foundation:** workspace, basic desktop UI, image selection and validation, and Windows static wallpaper integration.
- **v0.2.0 — UI Refinement:** improved layout, preview modes, and image metadata. See the [v0.2 testing guide](docs/testing.md) and [release-readiness audit](docs/release-readiness-v0.2.md).
- **v0.3.0 — Wallpaper Management:** local library, multi-file import, duplicate detection, thumbnails, safe managed removal, and aspect-aware wallpaper placement. Implementation and verification are in progress; see the [v0.3 roadmap](docs/roadmap-v0.3.md).
- **v0.4.0 — Animated Wallpaper Research:** WorkerW and libmpv proof of concept.

## Local wallpaper library

The v0.3 library stores imported copies under `%LOCALAPPDATA%/Wust/` on Windows. Importing never moves or modifies the original file. Wust keeps a versioned JSON manifest, SHA-256 content hashes, and JPEG gallery thumbnails (maximum dimension 480 px). Removing a library item deletes only Wust-managed copies.

Wallpaper placement supports Fill, Fit, Stretch, and Center. Fill supports a focal point that can be adjusted with the preview or sliders so portrait and off-ratio images retain the intended subject. Placement and focal-point choices are saved with each library item.

## Development

See [docs/development.md](docs/development.md) for setup and contribution guidance.

## License

The project license has not yet been selected. Until a license is added, all rights are reserved by the copyright holder.
