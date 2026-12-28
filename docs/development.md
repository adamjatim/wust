# Development guide

## Requirements

- Stable Rust toolchain with Cargo (the workspace MSRV is declared in the root manifest).
- Windows 10 or later for the established static wallpaper workflow.
- A compatible Windows build for virtual-desktop integration; validate the target machine rather than assuming all Windows builds behave identically.
- A C/C++ build environment may be required by native GUI dependencies on some platforms.

## Workspace

- `apps/wust-app`: eframe/egui UI and static/live orchestration.
- `crates/wust-core`: platform-independent validation, placement, and desktop-assignment policy.
- `crates/wust-storage`: managed media library, manifest, and settings persistence.
- `crates/wust-platform-windows`: Windows wallpaper integration, virtual-desktop adapter, WorkerW host, and router.
- `crates/wust-media`: dynamically loaded libmpv worker and typed playback API.

## Environment configuration

Wust loads a project-root `.env` file through `dotenvy`. Copy the example and adjust values for your machine:

```sh
cp .env.example .env
```

The local `.env` file is ignored by Git. Commit additions to `.env.example`, but never put secrets or machine-specific absolute paths in the template.

The template may include paths for locally supplied libmpv, FFmpeg, and FFprobe binaries. Those binaries are not committed and are not currently approved for redistribution. Keep each runtime's dependent libraries from the same package/build; do not mix DLL sets.

Start the app from the repository root:

```sh
cargo run -p wust-app
```

A development run creates a unique session log under `logs/dev/` and prints its path to the terminal. See [development log handling](../logs/README.md). Release builds do not create these development session logs.

## Build, test, and lint

Run from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```

The Windows CI job is required for Windows-specific compilation. Linux CI does not prove HWND visibility, WorkerW behavior, libmpv decoding, desktop switching, or clean-machine packaging.

## Performance tools

Thumbnail benchmark:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1
```

Release-profile benchmark:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1 -Release
```

CPU/memory capture:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120
```

Measurement instructions and raw evidence are under [performance documentation](performance/profiling.md). Do not claim a performance budget until representative measurements are reviewed and accepted.

## Development safety

- Import copies source media into Wust-managed storage; it must never move, rewrite, or delete originals.
- Removal must only delete files owned by Wust.
- Preserve manifest compatibility and add migration tests for schema changes.
- Keep disk I/O, decoding, and expensive rendering off the egui update thread.
- Do not commit local DLLs, executables, credentials, `.env`, private media, or raw unredacted runtime logs.
