# Wust agent handoff

Read this file and [the documentation index](docs/README.md) before changing the repository. Source code and automated tests define implementation facts. Documentation must distinguish implemented behavior from Windows runtime acceptance.

## Product status

Wust is a Rust desktop wallpaper manager. The established application target is Windows. Static wallpaper and the managed local media library are the current product foundation. Animated playback and virtual-desktop hosting are integrated experimentally and are not release-ready. Linux support is under external PR review and is not part of the default-branch implementation yet.

## Current capabilities

- Select, validate, preview, and apply PNG, JPEG, WebP, and BMP wallpapers.
- Fill, Fit, Stretch, and Center placement, including focal position and non-destructive crop viewport/zoom.
- Import still images, GIFs, and common local video containers into one managed library; SHA-256 duplicate detection.
- Browse/search entries, inspect metadata, favorite items, rescan missing files, and remove only Wust-managed copies.
- Persist library metadata and placement in a versioned JSON manifest with atomic replacement.
- System, Light, and Dark themes.
- Background preview decoding, bounded lazy thumbnail decoding, and background wallpaper rendering/apply.
- A dedicated `wust-media` worker dynamically loads libmpv and owns playback state.
- A Windows WorkerW child host and `VirtualDesktopHostRouter` feed the experimental app-level `LiveWallpaperRuntime`.
- Runtime paths, data/cache/log locations, window sizing, and selected preview/thumbnail/playback defaults are configurable through `.env`.

The app currently uses Global routing. Per-desktop policy and persistence exist below the UI layer, but assignment editing is not exposed in the UI. The router attempts to recreate an invalid WorkerW host after Explorer destroys its parent hierarchy, but successful recovery and visible playback still require real-machine acceptance.

## Release and validation boundaries

Do not describe animated wallpaper as release-ready. The following remain open acceptance gates:

- Visible playback across virtual desktops and repeated route handoffs.
- Explorer restart recovery and event-listener behavior.
- Multi-monitor, DPI/display changes, lock/unlock, and suspend/resume.
- GIF transparency/frame timing and media replacement/error cases.
- Long-run stability and performance profiling.
- Clean-machine packaging and a complete libmpv/dependency provenance and license audit.
- Linux desktop-environment coverage and installer/release validation before Linux support is claimed.

The WorkerW implementation relies on undocumented Explorer behavior. A passing build or route event does not prove a visible wallpaper surface.

## Workspace map

- `apps/wust-app`: eframe UI, navigation, user interactions, runtime configuration, and static/live orchestration.
- `crates/wust-core`: platform-independent validation, placement, rendering, and virtual-desktop policy types.
- `crates/wust-storage`: managed media library, manifest, safe managed paths, and settings persistence.
- `crates/wust-platform-windows`: Windows wallpaper API, display integration, virtual-desktop adapter, WorkerW host, and router.
- `crates/wust-media`: dynamically loaded libmpv and worker-owned playback API.
- `experiments/libmpv-poc`: isolated historical/manual experiments; excluded from the root workspace.
- `docs/roadmap.md`: single source of truth for feature state and planned work.
- `docs/versions/`: one milestone update report per version.
- `docs/performance/`: profiling instructions and raw measurement evidence.

Dependency direction:
- wust-app -> wust-core, wust-storage, wust-platform-windows, wust-media (Windows target).
- wust-storage -> wust-core.
- wust-core must not depend on egui, storage, or Windows APIs.
- Keep libmpv handles/function pointers inside the wust-media worker.

## Configuration and data safety

- Load local settings from `.env.example` -> `.env`; process/OS environment variables take precedence.
- Store Windows managed data under `%LOCALAPPDATA%/Wust` by default; Unix uses XDG data paths where available.
- Keep runtime paths, data/cache/log directories, playback defaults, and tunable UI/performance bounds in the centralized app configuration.
- Keep algorithm invariants, schema identifiers, and security limits in code; do not turn every internal constant into an environment variable.
- Import copies source files; never move, rewrite, or delete originals.
- Remove only Wust-managed copies after validating paths through LibraryStore APIs.
- Preserve manifest compatibility and add migration/regression tests for schema changes.
- Keep static wallpaper behavior unchanged while working on live wallpaper.
- Never claim Windows-only behavior passed based on Linux checks or compilation alone.
- Do not commit local runtime binaries, credentials, machine-specific paths, or raw user logs.

## Build, test, and lint

Run from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```

The Windows CI job is required for Windows-specific compilation. Manual Windows testing remains required for native HWND visibility, shell lifecycle, media decoding, and packaging.

Thumbnail benchmark:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1
```

CPU/memory capture:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120
```

Do not claim a performance baseline unless representative measurements are committed with machine and scenario metadata.

## Repository workflow

- `main` is the protected stable/release branch. Never push directly; use a reviewed PR with required CI and approval.
- `dev` is the long-lived integration/experimentation branch and the default target for contributor PRs.
- Use short-lived branches: `feat/*`, `fix/*`, `docs/*`, `test/*`, or `chore/*`.
- Promote validated `dev` changes to `main` through a dedicated maintainer PR.
- Keep both branches reviewable and CI-green; do not use `dev` as an unreviewed dumping ground.
- Keep changes scoped, testable, and documented.
- Read the relevant feature contract before changing native hosting or media lifecycle.
- Keep expensive decode, disk, rendering, and platform operations off the egui update thread.
- Bound concurrency and image dimensions.
- Add regression tests for lifecycle, serialization, and error paths where testable.
- Distinguish implemented, compiled, runtime-tested, profiled, planned, and release-ready states.
- Update current documentation and the roadmap when implementation scope changes.
