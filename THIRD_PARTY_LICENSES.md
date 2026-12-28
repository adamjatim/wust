# Third-party components and notices

This file records components that may be used by Wust or supplied by developers. It is not a blanket relicensing of third-party software. Each component remains subject to its own license and notices.

## Runtime and external tools

| Component | Role | Current distribution status | License handling |
|---|---|---|---|
| libmpv | Experimental animated-media playback | Developer-supplied runtime; binaries are not committed or approved for redistribution | Audit the exact build, transitive DLLs, corresponding source, build flags, and notices before bundling. See [runtime lifecycle](docs/rendering-runtime-lifecycle-v0.4.md). |
| FFmpeg / FFprobe | Optional local video poster extraction tools | Developer-supplied tools; binaries are not committed or approved for redistribution | Audit the exact build configuration and all linked libraries before redistribution. |
| Linux desktop utilities (`hyprctl`, `hyprpaper`, `awww`/`swww`, `plasma-apply-wallpaperimage`, `kscreen-doctor`, `qdbus6`/`qdbus`, `gsettings`, `gdctl`, `xwallpaper`, `feh`, `xrandr`) | Linux static wallpaper backends and display probing (`wust-platform-linux`) | Distribution-supplied system tools; neither linked nor bundled | Retain their respective upstream/distribution licenses. |

## Rust dependencies

Rust crates are resolved through Cargo and recorded in `Cargo.lock`. Their licenses are independent of Wust's MIT OR Apache-2.0 license. Before preparing a release or binary distribution, generate and review a license inventory for the exact dependency graph and target features, preserve required notices, and include applicable license texts.

## Adding or redistributing a component

Before adding a bundled binary, SDK, codec, font, image, or other third-party asset:

1. Record its name, version, source URL, retrieval date, and SHA-256.
2. Identify the exact license and preserve copyright and notice files.
3. Audit transitive dependencies and build options.
4. Record corresponding source or source-offer obligations where applicable.
5. Add the component to this inventory and include notices in the distribution package.
6. Do not redistribute a component while its provenance or license status is uncertain.

A permissive license on Wust does not remove obligations attached to third-party dependencies.
