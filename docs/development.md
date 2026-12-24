# Development guide

## Requirements

- Rust toolchain (stable) with Cargo
- Windows 10 or later for applying a wallpaper
- A C/C++ build environment may be required by native GUI dependencies on some platforms

## Workspace

- `apps/wust-app`: desktop application and UI
- `crates/wust-core`: platform-independent image validation and metadata
- `crates/wust-storage`: local library directories and manifest persistence
- `crates/wust-platform-windows`: Windows wallpaper integration

## Commands

Format the workspace:

```sh
cargo fmt --all
```

Run tests:

```sh
cargo test --workspace
```

Check all targets:

```sh
cargo check --workspace --all-targets
```

Run the application:

```sh
cargo run -p wust-app
```

Applying a wallpaper is currently supported only on Windows. Other platforms return an explicit unsupported-platform error.

## Scope of v0.1

The first milestone delivered the static-wallpaper foundation: selecting, validating, previewing, and applying a static image.

## Scope of v0.2

The UI refinement milestone includes:

- Separating wallpaper controls and image preview into distinct areas.
- Supporting Fit, Fill, and Actual size preview modes.
- Showing image filename, dimensions, format, and file size.
- Keeping the static wallpaper application flow unchanged.

For manual acceptance, use the [testing guide](testing.md). Before publishing, review the [v0.2 release-readiness audit](release-readiness-v0.2.md).

## Scope of v0.3

The v0.3 milestone introduces a local wallpaper library. The first implementation slice is the storage foundation:

- A dedicated `wust-storage` crate.
- Per-library `library/` and `thumbnails/` directories.
- A schema-versioned JSON manifest.
- Atomic manifest persistence.
- Validation of relative managed paths.

Import transactions, SHA-256 duplicate detection, thumbnail generation, gallery UI, and safe removal are subsequent slices. See [roadmap-v0.3.md](roadmap-v0.3.md) for the implementation baseline.
