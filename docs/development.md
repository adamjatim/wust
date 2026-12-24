# Development guide

## Requirements

- Rust toolchain (stable) with Cargo
- Windows 10 or later for applying a wallpaper
- A C/C++ build environment may be required by native GUI dependencies on some platforms

## Workspace

- `apps/wust-app`: desktop application and UI
- `crates/wust-core`: platform-independent image validation and metadata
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

The UI refinement milestone focuses on:

- Separating wallpaper controls and image preview into distinct areas.
- Supporting Fit, Fill, and Actual size preview modes.
- Showing image filename, dimensions, format, and file size.
- Keeping the static wallpaper application flow unchanged.

Wallpaper library/history and animated wallpaper embedding remain out of scope for this milestone.
