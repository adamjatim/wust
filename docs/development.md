# Development guide

## Requirements

- Stable Rust toolchain with Cargo.
- Windows 10 or later for static wallpaper application. The virtual-desktop adapter targets compatible Windows 11 builds; winvd 0.0.49 documents a minimum of build 26100.2605.
- A C/C++ build environment may be required by native GUI dependencies on some platforms.

## Workspace

- apps/wust-app: eframe/egui desktop application.
- crates/wust-core: platform-independent image processing and placement.
- crates/wust-storage: local wallpaper library and manifest.
- crates/wust-platform-windows: Windows wallpaper integration, the winvd virtual-desktop adapter, and the primary-display WorkerW child-window host.
- crates/wust-media: initial libmpv worker scaffold and playback command/event layer; Windows runtime acceptance remains open.

## Environment configuration

Wust loads a project-root `.env` file at startup through `dotenvy`. Copy `.env.example` to `.env` and adjust values for your machine:

    cp .env.example .env

The local `.env` file is ignored by Git. Commit changes to `.env.example` when adding or documenting configuration keys; never put secrets or machine-specific absolute paths in the template.

Example libmpv configuration:

    WUST_LIBMPV_PATH=vendor/libmpv/windows-x86_64/bin/libmpv-2.dll

Existing process/OS environment variables take precedence over values in `.env`. This means a value exported in Git Bash or set in Windows will not be overwritten by the file. To run using the `.env` value in Git Bash, clear any existing override:

    unset WUST_LIBMPV_PATH

The app can then be started normally:

    cargo run -p wust-app

## Commands

Format:

    cargo fmt --all

Test:

    cargo test --workspace

Lint:

    cargo clippy --workspace --all-targets -- -D warnings

Check:

    cargo check --workspace --all-targets

Applying a wallpaper is currently supported only on Windows. Other platforms return an explicit unsupported-platform error.

## Current functionality

- Static PNG/JPEG/WebP/BMP selection, metadata, preview, placement, and Windows Apply.
- Local library import, duplicate detection, thumbnails, search, favorites, removal, and integrity rescan.
- Toolbar navigation for Wallpaper, Library, and Settings.
- Fill crop viewport with persisted focal position and crop zoom.
- Background preview decode, bounded thumbnail decode (two workers), and asynchronous Apply.
- System, Light, and Dark theme preferences.

See [the documentation index](README.md), [architecture](architecture.md), [virtual desktop architecture](virtual-desktop-architecture.md), and [roadmap-v0.3](roadmap-v0.3.md).

## Performance work

Thumbnail decode/downscale is performed on background workers with a maximum concurrency of two. Each decoded thumbnail is bounded to 240 x 140 before egui texture upload. The repeatable benchmark is described in [performance/profiling.md](performance/profiling.md).

On Windows, run:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1

For process CPU and memory samples, start Wust with a representative library loaded, then run:

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

Keep actual outputs in docs/performance. No numeric performance budget has been accepted yet.

## Milestones

- v0.1 static wallpaper foundation: delivered.
- v0.2 UI refinement and metadata: implemented; consult testing.md and release-readiness-v0.2.md.
- v0.3 local wallpaper library and management: implementation baseline delivered on dev; validation/acceptance follow-up remains.
- v0.4 animated wallpaper: isolated libmpv/WorkerW PoCs and root virtual-desktop policy/storage/adapter/WorkerW-host foundations exist; cross-desktop routing and production playback are not implemented.

## Contribution guidance

- Keep crate boundaries intact.
- Avoid synchronous decode, disk-heavy work, or Windows API calls in the egui update loop.
- Bound worker concurrency and decoded image dimensions.
- Preserve old manifest compatibility using serde defaults for optional fields.
- Add tests and update docs for behavior changes.
- Do not describe planned features as implemented.

## Virtual desktop adapter smoke test

The Windows-only adapter and WorkerW host are compiled by the Windows workspace CI job. On a compatible Windows 11 machine, manually enumerate the desktop inventory, query the current desktop, receive a switch event, create the primary-display WorkerW host, verify it is behind icons, and drop both resources cleanly. Do not use the adapter to switch desktops programmatically. The root WorkerW host has not yet been manually validated.

The maintainer's current test machine reports Windows 11 26H2, OS build 26300.10251. This is above the minimum build documented by winvd 0.0.49, but the exact build still requires runtime validation. See [virtual desktop architecture](virtual-desktop-architecture.md).
