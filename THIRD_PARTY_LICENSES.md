# Third-party licenses

Wust's own source code is licensed under [LICENSE](LICENSE). Third-party crates and external runtimes remain subject to their respective upstream licenses below.

## Direct Rust workspace dependencies

Versions and SPDX identifiers verified against `Cargo.lock` and upstream `Cargo.toml` manifests:

| Crate | Version | License | Scope |
|---|---|---|---|
| `eframe` | `0.31.1` | `MIT OR Apache-2.0` | UI framework (`wust-app`) |
| `libloading` | `0.8.9` | `ISC` | Runtime dynamic loader (`wust-media`) |
| `image` | `0.25.10` | `MIT OR Apache-2.0` | Image decoding/encoding |
| `rfd` | `0.15.4` | `MIT` | Native file dialogs |
| `dotenvy` | `0.15.7` | `MIT` | Development `.env` loading |
| `serde` | `1.0.230` | `MIT OR Apache-2.0` | Serialization |
| `serde_json` | `1.0.157` | `MIT OR Apache-2.0` | JSON manifest and display output parsing |
| `sha2` | `0.10.9` | `MIT OR Apache-2.0` | Content and cache hashing |
| `chrono` | `0.4.46` | `MIT OR Apache-2.0` | Timestamps |
| `tempfile` | `3.27.0` | `MIT OR Apache-2.0` | Atomic file writes |
| `thiserror` | `2.0.24` | `MIT OR Apache-2.0` | Error types |
| `uuid` | `1.30.0` | `Apache-2.0 OR MIT` | Library entry identifiers |
| `windows-sys` | `0.59.0` | `MIT OR Apache-2.0` | Windows target only |
| `windows-core` | `0.58.0` | `MIT OR Apache-2.0` | Windows target only |
| `winvd` | `0.0.49` | `MIT` | Windows target only |

Transitive Rust dependencies are locked in `Cargo.lock`. Before public binary releases, generate and verify a complete transitive notice inventory (for example via `cargo metadata` or `cargo-deny`).

## External optional runtimes (not bundled in this repository)

| Component | Upstream license | How Wust uses it | Copyleft / redistribution obligations |
|---|---|---|---|
| `mpv` / `libmpv` | Default build: **GPL-2.0-or-later** (strong copyleft). Built with `-Dgpl=false` and LGPL FFmpeg: **LGPL-2.1-or-later** (weak copyleft; note the Windows v0.42.0 LGPL candidate is described as LGPLv3). | Windows experimental live wallpaper playback, dynamically loaded at runtime via `libloading` (`wust-media`). Not used on Linux. | Not bundled in this repo. Any binary release that redistributes `libmpv` must include the exact applicable GPL/LGPL license text, copyright notices, dependency inventory, and corresponding source / build recipe per [rendering-runtime-lifecycle-v0.4.md](docs/rendering-runtime-lifecycle-v0.4.md) Section 3. |
| `FFmpeg` / `FFprobe` | **LGPL-2.1-or-later** or **GPL-2.0-or-later** depending on upstream build flags. | Optional external CLI invoked for video poster extraction (`wust-storage`). | Not bundled. Follow the exact license of any distributed build. |
| Linux desktop utilities (`hyprctl`, `hyprpaper`, `awww`/`swww`, `plasma-apply-wallpaperimage`, `kscreen-doctor`, `qdbus6`/`qdbus`, `gsettings`, `gdctl`, `xwallpaper`, `feh`, `xrandr`) | Various upstream licenses. | Invoked as external system processes/IPC tools on Linux (`wust-platform-linux`). | Neither linked nor bundled; supplied by the user's distribution. |
