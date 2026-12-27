# Linux multi-session static wallpaper support

- **Status:** Implemented on branch; automated checks and live verification passed on Hyprland `0.57.2` (`uwsm 0.27.3`, `hyprpaper v0.8.5`) and KDE Plasma `6.7.4` Wayland (`plasma-apply-wallpaperimage`, `kscreen-doctor`, `qdbus6`). Other sessions and Windows CI/runtime remain open.
- **Target branch:** `dev` (`1cd9ee9186b8cba3873af582cdbc70c2424bf20c`)
- **Initial scope:** Static wallpaper application, platform decoupling, and `--restore` across Linux desktop sessions.

## 1. Problem statement and current state

Wust needs a single Rust binary and shared library/manifest/placement state capable of managing static wallpapers across multiple Linux desktop sessions (Hyprland/wlroots Wayland, KDE Plasma Wayland/X11, GNOME Wayland/X11, and classic X11 window managers) without per-DE glue scripts. A login restore path (`--restore`) must read the same manifest and placement state written by the GUI.

### Verified current state on `dev` (`1cd9ee9`)

- **Workspace & dependency coupling:**
  - `Cargo.toml:5` includes `crates/wust-platform-windows` as a workspace member.
  - `apps/wust-app/Cargo.toml:15` depends on `wust-platform-windows` unconditionally, unlike `wust-media`, which is gated under `[target.'cfg(windows)'.dependencies]` (`apps/wust-app/Cargo.toml:18-19`).
  - `crates/wust-platform-windows/src/lib.rs:34-36` and `96-103` carry `#[cfg(not(windows))]` stubs (`primary_display_size() -> None` and `apply_static_wallpaper_with_placement(...) -> Err(WallpaperError::UnsupportedPlatform)`) solely so `wust-app` compiles on non-Windows targets.
  - `crates/wust-platform-windows/src/lib.rs:59-72` reads `LOCALAPPDATA`, renders via `wust_core::render_wallpaper`, writes `wallpaper.bmp` directly via `save_with_format` (non-atomic), and calls `SystemParametersInfoW`.
- **UI & runtime coupling in `apps/wust-app`:**
  - `apps/wust-app/src/app.rs:19` gates `VirtualDesktopHostRouter` behind `#[cfg(windows)]`.
  - `apps/wust-app/src/app.rs:827-842` (`initialize_library`) resolves `LOCALAPPDATA` -> `$HOME/.local/share` -> `.`, then appends `"Wust"`. It ignores `$XDG_DATA_HOME` and uses Windows-style capitalization on Unix.
  - `apps/wust-app/src/app.rs:1235` (`apply_wallpaper`) calls `wust_platform_windows::apply_static_wallpaper_with_placement` unconditionally.
  - `apps/wust-app/src/app.rs:1265` (`draw_preview`) calls `wust_platform_windows::primary_display_size().unwrap_or((1920, 1080))` on every egui frame. That is a cheap Win32 syscall on Windows, but unacceptable on Linux if backed by a subprocess query.
  - `apps/wust-app/src/app.rs:1920` hardcodes `"System follows the Windows appearance preference."` in Settings.
  - `apps/wust-app/src/main.rs:62-99` parses no CLI arguments and always launches `eframe::run_native`. In debug builds it initializes repository-local development logs (`logs/dev/`).
- **Existing domain & storage contracts:**
  - `wust-core` owns platform-independent `load_image`, `render_wallpaper`, `FocalPoint`, and `WallpaperPlacement` (`Fill`, `Fit`, `Stretch`, `Center`).
  - `crates/wust-storage/src/lib.rs:18` defines `MANIFEST_SCHEMA_VERSION = 1`. `LibraryManifest` (`crates/wust-storage/src/lib.rs:60-63`) holds `entries: Vec<LibraryEntry>`, where each `LibraryEntry` (`38-57`) stores `media_kind`, relative paths, placement, `focal_point`, and `favorite`. It does **not** record which static wallpaper was last applied.
  - `crates/wust-core/src/virtual_desktop.rs:9-31` defines `LiveWallpaperMode` (`Global`, `PerDesktop`), `DesktopWallpaperAssignment` (with `playback_position_ms`), and `VirtualDesktopSettings` (persisted in `virtual-desktops.json`). These types model Windows live-wallpaper routing and are not appropriate for Linux static restore state.
- **Resolved workspace crate versions (`Cargo.lock`):** `eframe 0.31.1`, `image 0.25.10`, `rfd 0.15.4` (uses `ashpd` / XDG Desktop Portal on Linux).

### Out of scope for initial delivery

- Animated/live wallpaper playback on Linux (`wust-media` remains Windows-only).
- Linux per-workspace or virtual-desktop wallpaper routing (and no repurposing of `VirtualDesktopSettings`).
- Per-monitor heterogeneous images or independent per-monitor crop UI.
- Windows runtime behavior changes beyond minimal cross-platform decoupling.

## 2. Minimal platform boundary and crate decoupling

Reuse `wust_core::{load_image, render_wallpaper, FocalPoint, WallpaperPlacement}` and `wust_storage::LibraryStore` without altering image validation, placement math, or manifest ownership rules. Keep `wust-core` free of egui, storage, and OS dependencies.

### Boundary operations

Static wallpaper integration requires two synchronous operations and one typed error:

- `primary_display_size() -> Option<(u32, u32)>`
- `apply_static_wallpaper(source: &Path, placement: WallpaperPlacement, focal: FocalPoint) -> Result<PathBuf, WallpaperPlatformError>`

### Boundary placement options

| Option | Location | Trade-off |
|---|---|---|
| **A (recommended)** | Pure-Rust `StaticWallpaperBackend` trait + `WallpaperPlatformError` in `wust-core` (zero new dependencies) | Enforces identical compile-time contract across `wust-platform-windows` and `wust-platform-linux`; allows unit testing callers with fakes; adds one small module to `wust-core`. |
| **B** | Thin `#[cfg]` dispatch module in `apps/wust-app/src/platform.rs` | Zero changes to `wust-core`; weaker parity enforcement between platform crates and couples `--restore`/UI dispatch directly inside `wust-app`. |

This choice is listed under open maintainer decisions in Section 7.

### Cargo target-gating cleanup

1. Move `wust-platform-windows` in `apps/wust-app/Cargo.toml` under `[target.'cfg(windows)'.dependencies]`.
2. Add `wust-platform-linux` in `apps/wust-app/Cargo.toml` under `[target.'cfg(target_os = "linux")'.dependencies]`.
3. Remove the `#[cfg(not(windows))]` stubs from `crates/wust-platform-windows/src/lib.rs:34-36` and `96-103` once callers are target-gated (keep `wust-platform-windows` compiling cleanly under `cargo check --workspace` on Linux without runtime stub errors).

### Display-size caching in `wust-app`

Remove the per-frame `primary_display_size()` call from `apps/wust-app/src/app.rs:1265`. Query and cache the target display dimensions once on startup (and on explicit refresh), or read the active monitor size from egui viewport metadata while the GUI is open. Background apply workers query the active backend directly before rendering.

### Platform path resolution

Centralize data and cache directory resolution in `wust-storage` using `std::env::var_os` (no extra crate):

- **Windows:** keep `%LOCALAPPDATA%\Wust` unchanged.
- **Linux (XDG Base Directory Spec):**
  - Data: `$XDG_DATA_HOME/wust` (fallback `$HOME/.local/share/wust`)
  - Cache: `$XDG_CACHE_HOME/wust` (fallback `$HOME/.cache/wust`)

Note: current `dev` (`app.rs:832-835`) falls back to `$HOME/.local/share/Wust` (capital `W`). Directory casing (`wust` vs `Wust`) is listed in Section 7 so existing Linux dev testers are not surprised.

## 3. Proposed `crates/wust-platform-linux` layout and session detection

### Dependencies

Initial implementation uses only crates already present in the workspace manifest: `wust-core`, `image`, `tempfile`, `serde`, and `serde_json` (for parsing JSON output from `hyprctl monitors -j` and `kscreen-doctor -j`).

Do **not** add `wayland-client`, `zbus`, `x11rb`, `clap`, or `directories` in this proposal. Native Wayland/D-Bus bindings add significant protocol/build surface without a corresponding requirement for static wallpaper application; all external invocations use `std::process::Command` with explicit argv arrays (never `sh -c`).

### Module layout

```text
crates/wust-platform-linux/
  Cargo.toml
  src/
    lib.rs               # public entrypoint + cache-hit orchestration + retry helper
    cache.rs             # deterministic SHA-256 cache path + fast atomic PNG write + pruning
    session.rs           # env-based session classification + backend selection
    display.rs           # primary display resolution query (and Hyprland monitor list)
    backends/
      mod.rs
      hyprland.rs        # hyprctl hyprpaper (v0.8+ primary, pre-0.8 fallback)
      wlroots.rs         # awww (legacy swww fallback)
      kde.rs             # plasma-apply-wallpaperimage (qdbus6/qdbus fallback)
      gnome.rs           # gsettings org.gnome.desktop.background
      x11.rs             # xwallpaper (feh --no-fehbg fallback)
```

### Session detection order

Inspect environment variables in deterministic order:

1. **Display server check:** require `WAYLAND_DISPLAY` or `DISPLAY` (also inspect `XDG_SESSION_TYPE`). If neither is set, return a typed headless/no-display error.
2. **Hyprland:** `HYPRLAND_INSTANCE_SIGNATURE` is non-empty.
3. **KDE Plasma:** `XDG_CURRENT_DESKTOP` (colon-delimited, case-insensitive) contains `KDE`.
4. **GNOME:** `XDG_CURRENT_DESKTOP` (colon-delimited, case-insensitive) contains `GNOME`.
5. **Other wlroots Wayland:** Wayland session where an active `awww` (or legacy `swww`) daemon responds.
6. **Classic X11 fallback:** `DISPLAY` is set (covers i3, bspwm, dwm, Openbox, Awesome, and X11 fallback sessions).

### Verified backend commands and caveats

All backends receive a pre-rendered PNG path produced by `wust_core::render_wallpaper` (Section 3, Atomic cache), so Wust's `Fill` (with focal point and crop zoom), `Fit`, `Stretch`, and `Center` geometry matches the GUI preview identically regardless of desktop environment.

1. **Hyprland (`hyprpaper`):**
   - Verified against `hyprwm/hyprpaper` v0.8.5 (`src/ipc/IPC.cpp`) and `hyprwm/Hyprland` (`hyprctl/src/hyprpaper/Hyprpaper.cpp`):
     - `hyprpaper` v0.8+ replaced its text Unix socket with **Hyprwire** protocol v2 at `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.hyprpaper.sock`.
     - Current `hyprctl hyprpaper` supports **only** `wallpaper "<monitor>,<path>[,<fit_mode>]"` (`cover`, `contain`, `fit`/`stretch`, `tile`; empty `<monitor>` applies as wildcard fallback) and `listactive`. The older `preload`, `unload`, and `reload` IPC commands were removed and return `"invalid hyprpaper request"`.
     - `hyprpaper` disables IPC when `HYPRLAND_INSTANCE_SIGNATURE` is unset.
   - Invoke `hyprctl hyprpaper wallpaper "<monitor>,<path>,cover"` for each enabled monitor returned by `hyprctl monitors -j`, then send the wildcard `,<path>,cover` fallback (avoids C++ Hyprwire FFI coupling). Confirmed live on `hyprpaper v0.8.5`: sending only `,<path>,cover` does not override an existing per-monitor entry (e.g., `eDP-1`).
   - If `hyprpaper` reports an unpreloaded image (older distro packages pre-0.8), optionally fall back once to `preload` -> `wallpaper` -> `unload unused`.
   - If `.hyprpaper.sock` is unavailable, fall back to the `wlroots` backend (`awww`/`swww`) if running.
2. **Other wlroots Wayland (`awww` / `swww`):**
   - `swww` moved/renamed to `awww` (`codeberg.org/LGFae/awww`). It uses `wlr-layer-shell` through a user-managed `awww-daemon` and accepts one-shot `awww img <path>` (legacy fallback: `swww img <path>`).
   - **Deferred / rejected for static scope:** native `wlr-layer-shell` client (`wayland-client` 0.31.x + `wayland-protocols-wlr`) turns Wust into a resident daemon; `swaybg` requires Wust to track and reap child processes across sessions.
3. **KDE Plasma (Wayland and X11):**
   - Verified against `KDE/plasma-workspace/wallpapers/image/plasma-apply-wallpaperimage.cpp`:
     - `plasma-apply-wallpaperimage --fill-mode <mode> <path>` accepts four fill modes: `stretch` (`0`), `preserveAspectFit` (`1`), `preserveAspectCrop` (`2`), `pad` (`6`).
     - Internally calls session D-Bus `org.kde.plasmashell` `/PlasmaShell` `org.kde.PlasmaShell.evaluateScript`, iterating `desktops()` to set `org.kde.image` `General/Image` (`file://...`) and `FillMode`.
     - Rejects paths containing a literal single quote (`'`). Since Wust controls cached filenames under `$XDG_CACHE_HOME/wust/rendered/`, rendered cache paths avoid `'`.
   - Fallback when `plasma-apply-wallpaperimage` is absent: `qdbus6` (or `qdbus`) invoking the same `evaluateScript` call.
4. **GNOME (Wayland and X11):**
   - Set both `picture-uri` and `picture-uri-dark` under `org.gnome.desktop.background` using a percent-encoded `file://` URI so both Light and Dark modes update.
   - Set `picture-options` (`zoom`, `scaled`, `stretched`, `centered`, `wallpaper`, `spanned`, `none`) matching the chosen mode (default `zoom` for pre-rendered output).
5. **Classic X11 window managers:**
   - Prefer `xwallpaper --zoom <path>` (also supports `--maximize`, `--stretch`, `--center`).
   - Fallback: `feh --no-fehbg --bg-fill <path>`. Passing `--no-fehbg` prevents `feh` from writing `~/.fehbg`, avoiding a competing restore script alongside `wust-app --restore`.

### Atomic cache and same-path reload avoidance

Both GNOME (`gsettings`) and KDE Plasma (`plasma-apply-wallpaperimage` / `org.kde.image`) skip reloading when the target path string matches the previously configured string.

Write rendered output to:

```text
$XDG_CACHE_HOME/wust/rendered/<key>.png
```

where `<key>` is a short SHA-256 digest of `(source_content_hash_or_bytes, target_width, target_height, placement, focal_x, focal_y, crop_zoom)`.

1. Write lossless PNG via `tempfile::NamedTempFile::new_in(...)`, `sync_all()`, and `persist()` (matching `wust-storage`'s atomic write pattern).
2. Invoke the detected backend with the new path.
3. After backend success, prune older files in `rendered/` (keeping the active file).

Because changing any input produces a new filename, GNOME and KDE reload reliably without blanking keys, injecting query strings, or restarting `plasmashell`.

### Display resolution query

Query primary display dimensions only when initializing/refreshing preview state or running `--restore`:

- **Hyprland:** `hyprctl monitors -j`
- **KDE Plasma:** `kscreen-doctor -j`
- **GNOME:** `gdctl show` or `org.gnome.Mutter.DisplayConfig.GetCurrentState` (GUI may use viewport monitor metadata; headless falls back if unavailable)
- **X11:** `xrandr --current`
- **Fallback:** `(1920, 1080)` (matching current `apps/wust-app/src/app.rs:1265`)

### Multi-monitor behavior

Match Windows `v0.3` parity initially: render one target image at the primary display dimensions and apply it across outputs using each backend's default multi-output semantics. Caveat: on Hyprland, an explicit per-monitor `wallpaper { monitor = ... }` block in `hyprpaper.conf` overrides the wildcard `,path` rule; document that behavior rather than mutating the user's `hyprpaper.conf`.

### Failure modes

Return explicit, actionable errors (never silent no-ops):

- Headless / missing `WAYLAND_DISPLAY` and `DISPLAY`
- Missing backend binary on `PATH`
- Daemon or IPC socket unavailable (`hyprpaper` not running / IPC disabled, `awww-daemon` not running)
- Session D-Bus or `plasmashell` not ready (especially during early login)
- Non-zero exit code with captured stderr

## 4. Session-login restore flow (`--restore`)

`LibraryManifest` (`crates/wust-storage/src/lib.rs:60-63`) currently has no field for the last applied static wallpaper. Without it, switching sessions or logging in cannot reuse GUI state.

### Minimal manifest extension (schema stays v1)

Add one optional field using `#[serde(default)]` to preserve backwards compatibility with existing manifests:

- `LibraryManifest.active_static_entry_id: Option<Uuid>`
- `LibraryStore::set_active_static_entry(&self, id: Option<Uuid>) -> Result<(), StorageError>`
- Clear `active_static_entry_id` when `LibraryStore::remove` (`crates/wust-storage/src/lib.rs:642`) deletes the active entry.

Trade-off: users who apply an unimported file via "Choose image" will not have that selection restored unless Wust either stores an optional external path/placement or requires library entries for restore. This is listed under open decisions in Section 7.

### CLI entrypoint

Parse `--restore` in `apps/wust-app/src/main.rs` using `std::env::args_os()` (no `clap`) before calling `eframe::run_native`:

1. Resolve the library root via `wust-storage` and load `manifest.json`.
2. If `active_static_entry_id` is `None`, exit `0` quietly.
3. Look up the entry, resolve its managed file via `LibraryStore::resolve_existing_managed_file`, and read its saved `placement` and `focal_point`.
4. Invoke the platform apply function with bounded startup retry (e.g., 3–5 attempts across ~2–3 seconds) to tolerate early-login races before `hyprpaper`, `awww-daemon`, `plasmashell`, or D-Bus finishes initializing.
5. Exit non-zero with a concise stderr message if restore still fails.

### Login integration without per-DE scripts

Invoke the same binary directly via standard session autostart mechanisms (no generated shell glue scripts). Enable **one** mechanism per session so `--restore` does not race with itself.

**XDG Autostart** (`~/.config/autostart/wust-restore.desktop` — KDE Plasma, GNOME, and XDG-compliant sessions):

```ini
[Desktop Entry]
Type=Application
Name=Wust Wallpaper Restore
Exec=wust-app --restore
OnlyShowIn=KDE;GNOME;XFCE;
NoDisplay=true
```

**`systemd --user` oneshot unit** (`~/.config/systemd/user/wust-restore.service` — recommended for `uwsm`-managed Wayland sessions, where `wayland-session@.target` maps to `graphical-session.target`):

```ini
[Unit]
Description=Restore active Wust static wallpaper
After=graphical-session.target
PartOf=graphical-session.target
ConditionEnvironment=UWSM_FINALIZE_VARNAMES

[Service]
Type=oneshot
ExecStart=/usr/bin/env wust-app --restore

[Install]
WantedBy=graphical-session.target
```

Enable with:

```sh
systemctl --user daemon-reload
systemctl --user enable wust-restore.service
```

**Hyprland config** (non-`uwsm` sessions, or if not using the `systemd --user` unit above):

```ini
exec-once = wust-app --restore
```

## 5. Licensing alignment

On `dev` (`1cd9ee9`), there was a contradiction in the repository root:

- `LICENSE-MIT` (lines 1–17, introduced in commit `79acc676`) ended at `FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.` and omitted the final MIT liability disclaimer sentence (`IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE...`), causing GitHub's API to classify `licenseInfo.key` as `"other"` rather than `"mit"`.
- `README.md:79` (`## License`) stated: `"The project license has not yet been selected. Until a license is added, all rights are reserved by the copyright holder."`

On this branch, the truncated `LICENSE-MIT` file has been renamed to `LICENSE` with the complete standard MIT License text, third-party crate and external runtime licenses (including `mpv`/`libmpv` GPL/LGPL copyleft obligations) are tracked in [THIRD_PARTY_LICENSES.md](../THIRD_PARTY_LICENSES.md), and `README.md` points directly to both files. The maintainer still makes the final decision by accepting or changing this license setup during review/merge.

## 6. Existing repository, documentation, and CI issues

Issues verified directly on `dev` (`1cd9ee9`) that should be fixed at the root rather than worked around:

1. **Unconditional Windows dependency (`apps/wust-app/Cargo.toml:15`)** and `#[cfg(not(windows))]` stub functions (`crates/wust-platform-windows/src/lib.rs:34-36, 96-103`). Fix via target-gated deps and a minimal platform boundary (Section 2).
2. **Per-frame display resolution query (`apps/wust-app/src/app.rs:1265`).** Fix by caching display dimensions rather than calling platform code inside `draw_preview`.
3. **Unix data-path handling (`apps/wust-app/src/app.rs:829-835`).** Fix by honoring `$XDG_DATA_HOME` / `$XDG_CACHE_HOME` inside `wust-storage`.
4. **Windows-only Settings copy (`apps/wust-app/src/app.rs:1920`).** Replace `"System follows the Windows appearance preference."` with platform-neutral wording.
5. **Missing Windows clippy CI check (`.github/workflows/ci.yml:29-41`).** `cargo clippy --workspace --all-targets -- -D warnings` runs only in the `ubuntu-latest` job (lines 26–27), so `#[cfg(windows)]` code is never linted by clippy in CI. Add the clippy step to the `windows` job.
6. **Stale Explorer-recovery docs on `dev`:** `docs/architecture.md:84` and `AGENTS.md:40` still state `VirtualDesktopHostRouter` does not monitor host validity or recover from Explorer restart, whereas `crates/wust-platform-windows/src/desktop_router.rs:27, 176, 185` already implements `DesktopRouteReason::HostRecreated` and `recover_invalid_host()`. Note: on `main` (`436ce87`), `docs/architecture.md` was also stale about `wust-media` not existing; `dev` already fixed that part.
7. **Duplicated bullets in `docs/development.md:57-60`:** `Wallpaper` and `Library` entries are listed twice under `## Current application pages`.

## 7. Risks, trade-offs, open decisions, and test plan

### Risks and trade-offs

- **CLI/IPC backends vs native protocols:** Using `hyprctl`, `awww`, `plasma-apply-wallpaperimage`, `gsettings`, `xwallpaper`, and `feh` keeps initial support small and avoids C++ Hyprwire, Wayland protocol, and D-Bus crate maintenance, at the cost of depending on runtime CLI tools and parsing their error outputs.
- **`hyprpaper` version skew:** Distros ship both v0.8+ (Hyprwire v2, `wallpaper` only) and pre-0.8 (`preload`/`wallpaper`/`unload`). Supporting v0.8+ first with a targeted pre-0.8 fallback avoids breaking older installs without extra dependencies.
- **Single-target multi-monitor parity:** Rendering one primary-display PNG keeps initial behavior aligned with Windows `v0.3`, but mixed-DPI or mixed-aspect multi-monitor setups may crop imperfectly until per-monitor support is added.
- **Login readiness races:** Early autostart can fire before compositor daemons or `plasmashell` expose IPC. Bounded retry mitigates transient races without turning `--restore` into a background daemon.

### Open decisions requested from the maintainer

1. **Scope timing vs `v0.4`:** Should Linux static wallpaper support proceed on `dev` in parallel with `v0.4` Windows live-wallpaper validation, or wait until after a `v0.4` milestone cut?
2. **Platform boundary placement:** Option A (pure-Rust trait + error in `wust-core`) or Option B (`#[cfg]` dispatch module in `apps/wust-app`)?
3. **Linux XDG directory casing:** Use lowercase `$XDG_DATA_HOME/wust` and `$XDG_CACHE_HOME/wust` (standard Linux convention), or keep `$XDG_DATA_HOME/Wust` to match the existing fallback at `apps/wust-app/src/app.rs:835`?
4. **`--restore` scope for non-library images:** Restore only imported library entries (`active_static_entry_id: Option<Uuid>`), or also persist ad-hoc external paths?
5. **Licensing:** Confirm whether the MIT `LICENSE` + `THIRD_PARTY_LICENSES.md` alignment in Section 5 is acceptable (replacing the previous truncated `LICENSE-MIT` vs `README.md` contradiction).

### Test and verification plan

**Automated (headless, `ubuntu-latest` CI):**
- Unit tests in `crates/wust-platform-linux`:
  - Session detection matrix (Hyprland, KDE Wayland/X11, GNOME Wayland/X11, wlroots, X11, headless).
  - Display-size parser fixtures (`hyprctl monitors -j`, `kscreen-doctor -j`, `xrandr --current`, malformed/empty fallback).
  - Command argv construction (paths with spaces, non-UTF-8/special chars, GNOME URI percent-encoding, `feh --no-fehbg`).
  - Atomic cache write, cache key determinism, and pruning after successful apply.
- Unit tests in `crates/wust-storage`:
  - `active_static_entry_id` serialization, legacy manifest defaulting to `None`, and clearing on `remove()`.
- Unit tests in `apps/wust-app`:
  - `--restore` argument parsing and exit path when no active entry exists.
- Workspace checks on both Linux and Windows CI jobs:
  - `cargo fmt --all -- --check`
  - `cargo test --workspace`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo check --workspace --all-targets`

**Manual acceptance matrix (Linux):**
- Hyprland with `hyprpaper` v0.8+ (and pre-0.8 if available) + `awww` fallback.
- KDE Plasma 6 Wayland and X11 (`Fill`, `Fit`, `Stretch`, `Center`, focal crop).
- GNOME Wayland and X11 (both Light and Dark theme modes; verify repeated apply reloads).
- Classic X11 WM (`xwallpaper` and `feh --no-fehbg`, confirming `~/.fehbg` is not created).
- Cross-session switch + login `--restore` reading the same manifest and placement state without glue scripts.
- Windows static wallpaper regression check (`apply_static_wallpaper` and `wust-platform-windows` build).

## 8. Implementation roadmap and TODO

Sequenced checklist for follow-up PRs once maintainer review settles the open decisions in Section 7:

### Milestone 1 — Platform boundary and repo cleanup (no Windows regression)
- [x] Rename `LICENSE-MIT` to `LICENSE` with complete MIT text, add `THIRD_PARTY_LICENSES.md`, and point `README.md` `## License` directly to both files (subject to maintainer approval on merge).
- [x] Add minimal static-wallpaper platform boundary (`StaticWallpaperBackend` + `WallpaperPlatformError` in `wust-core`, pending maintainer sign-off vs `wust-app`-only dispatch).
- [x] Move `wust-platform-windows` to `[target.'cfg(windows)'.dependencies]` in `apps/wust-app/Cargo.toml` and remove `#[cfg(not(windows))]` runtime stubs.
- [x] Cache `primary_display_size()` outside `WustApp::draw_preview()` (`apps/wust-app/src/app.rs:1265`) and neutralize Windows-only Settings copy (`apps/wust-app/src/app.rs:1920`).
- [x] Centralize platform data/cache path resolution in `wust-storage`.
- [x] Add `cargo clippy --workspace --all-targets -- -D warnings` to the `windows` CI job.
- [x] Fix stale Explorer-recovery notes (`docs/architecture.md:84`, `AGENTS.md:40`) and duplicated bullets in `docs/development.md:57-60`.

### Milestone 2 — Active static wallpaper persistence (`wust-storage`)
- [x] Add `#[serde(default)] active_static_entry_id: Option<Uuid>` to `LibraryManifest`, `LibraryStore::set_active_static_entry()`, and clear it in `LibraryStore::remove()`.
- [x] Persist the active entry on successful Apply in `WustApp::apply_wallpaper()`.
- [x] Add manifest compatibility, round-trip, and removal regression tests.

### Milestone 3 — `crates/wust-platform-linux` implementation
- [x] Implement session detection (`session.rs`), display resolution parsers (`display.rs`), and atomic hashed PNG cache with pruning (`lib.rs`).
- [x] Implement backends: Hyprland (`hyprctl hyprpaper` v0.8+ / pre-0.8 fallback), wlroots (`awww`/`swww`), KDE Plasma (`plasma-apply-wallpaperimage` / `qdbus6`/`qdbus` fallback), GNOME (`gsettings` light + dark), and classic X11 (`xwallpaper` / `feh --no-fehbg`).
- [x] Add headless unit tests covering session matrix, parser fixtures, argv/URI encoding, and cache pruning.

### Milestone 4 — Headless `--restore`, installer, releases, and cross-session acceptance
- [x] Parse `--restore` in `apps/wust-app/src/main.rs` before `eframe::run_native` with bounded startup retry.
- [x] Document XDG Autostart `.desktop`, Hyprland `exec-once`, and `systemd --user` oneshot usage.
- [x] Add unified `scripts/install.sh` (prebuilt download with SHA-256 verification for `stable`/`canary`, `--from-binary`, `--from-source`, `--check`, `--uninstall`, multi-session autostart detection).
- [x] Add `.github/workflows/release.yml` (native 4-target builds for `linux`/`windows` × `x86_64`/`aarch64`, `SHA256SUMS.txt`, automatic prerelease handling) and audit `.gitattributes`/`.gitignore`.
- [x] Live-verify Hyprland `0.57.2` (`uwsm 0.27.3`, `hyprpaper v0.8.5`) and KDE Plasma `6.7.4` Wayland.
- [ ] Complete live acceptance across remaining sessions (`plasmax11`, GNOME Wayland/X11, `awww`/`swww`, classic X11), Windows CI/runtime regression check, and first `release.yml` tag execution.

## 9. Development verification record

- **Distro:** `Debian GNU/Linux forky/sid` (`ID=debian`, `VERSION_CODENAME=forky`)
- **Kernel:** `7.3.9+deb14-amd64`
- **Toolchain:** `rustc 1.99.1`, `cargo 1.99.1`
- **Sessions tested live:**
  - **Hyprland `0.57.2` Wayland** (`DESKTOP_SESSION=hyprland-uwsm`, `uwsm 0.27.3`, `hyprpaper v0.8.5`, `eDP-1` `1920x1080`): `wust-app --restore` rendered a valid `1920x1080` PNG, updated `eDP-1` via `hyprctl hyprpaper listactive`, rotated/pruned cache hash on `focal_point.zoom` (`1.0` -> `1.5`), and exited `0` on `--help` and empty manifest. Original wallpaper restored.
  - **KDE Plasma `6.7.4` Wayland** (`DESKTOP_SESSION=plasma`, `plasma-apply-wallpaperimage`, `kscreen-doctor`, `qdbus6`, `1920x1080`): `kscreen-doctor -j` matched parser schema, `wust-app --restore` rendered and applied a valid `1920x1080` PNG (`qdbus6` confirmed active `Image`), rotated/pruned cache hash on `focal_point.zoom` (`1.0` -> `1.6`) without restarting `plasmashell`, and GUI Library/Wallpaper import & preview verified live. Original wallpaper restored.
- **Installed tools not yet live-tested:** `plasmax11` (Plasma X11), `gsettings`, `xrandr`.
- **Not installed on this host:** `awww`, `swww`, `qdbus`, `gdctl`, `feh`, `xwallpaper`.
- **Automated checks passed:**
  - `cargo fmt --all -- --check`
  - `cargo test --workspace --offline` (54 passed, 0 failed, 1 ignored benchmark: `wust-app` 4, `wust-core` 15, `wust-media` 2, `wust-platform-linux` 12, `wust-storage` 21)
  - `cargo clippy --workspace --all-targets --offline -- -D warnings`
  - `cargo check --workspace --all-targets --offline`
  - `bash -n scripts/install.sh` and `./scripts/install.sh --check`
- **Not yet verified (do not claim verified):** `plasmax11`, GNOME (Wayland/X11), `awww`/`swww`, classic X11 (`xwallpaper`/`feh`), Windows CI/runtime regression, and GitHub Actions execution of `.github/workflows/release.yml`.
