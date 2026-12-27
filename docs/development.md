# Development guide

## Requirements

- Stable Rust toolchain with Cargo (the workspace MSRV is declared in the root manifest).
- Windows 10 or later for the established static wallpaper workflow.
- A compatible Windows build for virtual-desktop integration; validate the target machine rather than assuming all Windows builds behave identically.
- A C/C++ build environment may be required by native GUI dependencies on some platforms.

## Workspace

- `apps/wust-app`: eframe/egui UI, runtime configuration, and static/live orchestration.
- `crates/wust-core`: platform-independent validation, placement, and desktop-assignment policy.
- `crates/wust-storage`: managed media library, manifest, and settings persistence.
- `crates/wust-platform-windows`: Windows wallpaper integration, virtual-desktop adapter, WorkerW host, and router.
- `crates/wust-media`: dynamically loaded libmpv worker and typed playback API.

## Environment configuration

Wust loads `.env` from the current working directory through `dotenvy`. Start development commands from the repository root:

```sh
cp .env.example .env
cargo run -p wust-app
```

The local `.env` file is ignored by Git. Commit new configuration keys and safe defaults to `.env.example`, but never commit secrets, machine-specific absolute paths, private media, or local runtime binaries.

Process/OS environment variables take precedence over values in `.env`. Blank path values use platform defaults. Relative paths are resolved from the process working directory; when running from source, that should be the repository root. Configuration is read at startup, so restart Wust after editing `.env`.

### Supported settings

| Variable | Purpose | Default |
|---|---|---|
| `WUST_DATA_DIR` | Library manifest, managed media, and application data root | Windows: `%LOCALAPPDATA%/Wust`; Unix: `$XDG_DATA_HOME/wust` or `~/.local/share/wust` |
| `WUST_CACHE_DIR` | Rendered static wallpaper cache | `WUST_DATA_DIR` |
| `WUST_LOG_DIR` | Directory for session/diagnostic logs | Development: `logs/dev`; release: `WUST_DATA_DIR/logs` |
| `WUST_LOG_FILE` | Explicit shared log file; blank creates a unique session log | Unset |
| `WUST_LIBMPV_PATH` | Locally supplied libmpv DLL/shared library | System loader search |
| `WUST_FFMPEG_PATH` | FFmpeg executable used for video poster extraction | `ffmpeg` from `PATH` |
| `WUST_FFPROBE_PATH` | FFprobe executable used to inspect video duration | `ffprobe` from `PATH` |
| `WUST_LIVE_MUTED` | Start live wallpaper playback muted | `true` |
| `WUST_LIVE_LOOPING` | Loop the selected media | `true` |
| `WUST_WINDOW_WIDTH`, `WUST_WINDOW_HEIGHT` | Initial logical window size | `1180`, `800` |
| `WUST_MIN_WINDOW_WIDTH`, `WUST_MIN_WINDOW_HEIGHT` | Minimum logical window size | `900`, `620` |
| `WUST_PREVIEW_MAX_DIMENSION` | Longest edge of the in-app image preview decode | `1280` px |
| `WUST_CROP_ZOOM_MAX` | Maximum crop/video zoom exposed by the UI | `4` |
| `WUST_THUMBNAIL_WIDTH`, `WUST_THUMBNAIL_HEIGHT` | Maximum UI thumbnail texture dimensions | `240`, `140` px |
| `WUST_THUMBNAIL_CACHE_ENTRIES` | Maximum thumbnail textures retained by the UI | `256` |
| `WUST_THUMBNAIL_WORKERS` | Maximum concurrent UI thumbnail decoders | `2` |
| `WUST_LIBRARY_THUMBNAIL_MAX_DIMENSION` | Longest edge of stored still-image thumbnails | `480` px |
| `WUST_VIDEO_THUMBNAIL_WIDTH`, `WUST_VIDEO_THUMBNAIL_HEIGHT` | Maximum video poster-thumbnail dimensions | `480`, `270` px |

Numeric values are parsed and range-checked. Invalid or out-of-range values fall back to the documented defaults. Booleans accept `true/false`, `1/0`, `yes/no`, and `on/off`.

The app package version is not an environment variable. It is read from the root Cargo workspace package version, so the window title and toolbar version cannot silently drift from Cargo metadata. Update the workspace version once when preparing a new milestone/build.

The template may include paths for locally supplied libmpv, FFmpeg, and FFprobe binaries. Those binaries are not committed and are not currently approved for redistribution. Keep each runtime's dependent libraries from the same package/build; do not mix DLL sets.

Development builds write a unique session log under `logs/dev/` by default. Release builds use `WUST_DATA_DIR/logs/`. Setting `WUST_LOG_FILE` overrides this and makes application/live diagnostics append to the same file. See [development log handling](../logs/README.md).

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
