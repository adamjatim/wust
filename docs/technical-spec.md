# Wust technical specification (initial / historical)

> Historical MVP 0.1 design snapshot. For the current implementation, use architecture.md, the documentation index, and the versioned roadmaps. This document records the original constraints and must not override newer implementation contracts.

## Product goals

- Provide a lightweight desktop wallpaper manager.
- Separate UI, domain logic, media decoding, rendering, and OS integration.
- Keep unsafe code and platform APIs behind narrow interfaces.
- Make resource usage measurable and controllable.
- Build independently per platform; do not pretend desktop wallpaper integration is identical across OSes.

## Non-goals for MVP 0.1

- Animated wallpaper hosting behind desktop icons.
- Video, audio, GIF, playlist, multi-monitor, shader, pixelation, or ASCII rendering.
- Linux/macOS support beyond compiling portable crates.
- Automatic startup, updater, telemetry, cloud library, or account system.

## Architecture

```text
+-------------------------+
| wust-app (eframe/egui)  |
+------------+------------+
             |
+------------v------------+
| wust-core                |
| validation/domain types  |
+------------+------------+
             |
+------------v------------------+
| wust-platform-windows         |
| image normalization + Win32  |
+-------------------------------+
```

Planned future boundaries:

- `MediaBackend`: open, play, pause, stop, seek, volume, query state.
- `WallpaperHost`: create/attach/detach wallpaper surface and enumerate displays.
- `Renderer`: render a frame into a platform surface; own GPU resources and frame pacing.
- `Effect`: transform image/video frames or GPU textures without coupling to UI.

## MVP behavior

1. User chooses a local image.
2. `wust-core` validates the extension and file existence.
3. Windows backend decodes the image and writes an application-owned BMP.
4. Backend invokes `SystemParametersInfoW` with `SPI_SETDESKWALLPAPER` and update/broadcast flags.
5. UI reports success or a recoverable error.

This first MVP uses the operating system's static wallpaper API. It deliberately does not claim to provide animated wallpaper yet. A separate `WorkerW`-style wallpaper host is a later milestone and must be tested against Explorer lifecycle and Windows version differences.

## Media engine decision

Use `libmpv` behind a Rust adapter in a later milestone. Prefer mpv's render API for custom rendering integration where feasible; native-window embedding is a simpler fallback but creates tighter coupling to a native window handle. The render API has graphics-context and thread-affinity requirements, so it must be prototyped separately before selecting the final integration.

## Performance requirements (targets, not measured claims)

- Idle static wallpaper: no continuous CPU render loop owned by Wust.
- Control panel may be closed while the applied static wallpaper remains set by Windows.
- No unbounded frame queues; future video pipeline must use bounded buffering.
- Pause or reduce rendering when hidden, minimized, locked, or a configured full-screen application is active.
- Track process RSS, CPU utilization, GPU utilization, frame time, and power impact in benchmark reports.

## Security and reliability

- Validate paths and supported formats; never execute media files.
- Keep native FFI isolated in platform crates.
- Avoid shell command construction for file paths.
- Use bounded channels and explicit shutdown for future worker threads.
- Treat media decoders as attack surface; keep libmpv updated and use conservative options.
- Do not download or install codecs automatically.

## Compatibility matrix

| OS | Initial status | Integration plan |
|---|---|---|
| Windows 10/11 | MVP target | Static wallpaper API, then desktop-host prototype |
| Linux X11 | Planned | Desktop environment-specific host |
| Linux Wayland | Research required | Compositor/desktop-specific integration; no universal guarantee |
| macOS | Planned | Separate native desktop integration |

## Acceptance criteria for MVP 0.1

- App opens on Windows 10/11.
- User can choose PNG/JPEG/WebP image.
- Applying produces a BMP in Wust's application data directory and updates desktop wallpaper.
- Invalid/missing files show a useful error and do not crash.
- Core validation tests pass.
- `cargo fmt`, `cargo clippy`, and `cargo test` pass on CI.
