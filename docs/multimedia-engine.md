# Multimedia engine design (planned)

**Status:** architecture proposal. No production libmpv dependency or playback implementation has been merged. The production workspace now contains virtual-desktop policy, persistence, and a Windows desktop-event adapter; see virtual-desktop-architecture.md. See [the v0.4 roadmap](roadmap-v0.4.md) for parallel proof-of-concept tracks, rendering compatibility gates, licensing checks, and release acceptance criteria.

## Goals

The multimedia engine will support animated wallpapers without coupling media decoding to the egui UI or the Windows desktop-hosting layer.

Planned capabilities:

- GIF playback.
- Video playback through libmpv.
- Audio playback and volume control.
- Play, pause, resume, and stop.
- Seeking where the media format supports it.
- Configurable playback FPS / frame pacing.
- Playback state and error reporting.
- Resource release when a wallpaper is replaced, the app exits, or playback is suspended.

## Proposed workspace boundary

Add a wust-media crate after render-path, WorkerW hosting, licensing, and lifecycle gates are met:

    apps/wust-app
      - wust-core
      - wust-storage
      - wust-platform-windows
      - wust-media
           - playback state and commands
           - libmpv client/event loop
           - audio policy
           - frame pacing / telemetry

wust-media owns media-engine lifecycle and a narrow playback API. wust-app sends commands and renders controls; it must not own raw decoder threads. wust-platform-windows owns WorkerW child-window hosting, virtual-desktop discovery/events, host lifecycle, and native presentation integration. Keep the platform-independent media policy separate from Windows WorkerW behavior.

## Engine model

- One engine session owns one libmpv instance.
- A dedicated worker thread owns libmpv calls and processes a command channel.
- The worker emits typed events (initialized, file loaded, playback state, time position, end-of-file, error, shutdown).
- Commands include load, play, pause, resume, stop, seek, set volume, set FPS limit, and shutdown.
- The worker must drain events and respond to shutdown; never detach an unmanaged playback thread.
- Media replacement must stop or unload the previous item before releasing its resources.
- Audio policy must be explicit: mute by default for wallpaper playback, with user-controlled enablement and volume.
- FPS limiting is a pacing policy; it must not pretend to alter a video's encoded frame rate.

## GIF and video strategy

Start with a proof of concept for a single video file rendered into a standalone test window. Verify libmpv availability, renderer compatibility with eframe's active graphics backend, event handling, pause/resume, audio mute/volume, and clean shutdown before integrating desktop wallpaper hosting. The render API is preferred for an application-owned graphics context; native window embedding is only a short-lived experiment until z-order and GUI toolkit behavior are validated.

GIF can be supported through libmpv initially if codec/build behavior is validated. A native GIF decoder can be considered later if it provides a clear footprint or latency advantage. Avoid implementing two independent playback stacks before measurement.

## Windows desktop hosting

WorkerW/Progman behavior is Windows-specific and needs an isolated proof of concept. Verify behavior across Explorer restart, display topology changes, lock/unlock, sleep/resume, multiple monitors, and DPI changes. The media engine must not assume that a desktop parent window remains valid forever.

## Dependency and distribution gate

Before selecting a Rust binding or shipping libmpv binaries, document:

- Supported libmpv API version and binding maintenance status.
- Windows x64 packaging and runtime DLL discovery.
- Codec availability and hardware-decoding fallback behavior.
- License obligations for libmpv and every bundled codec/dependency.
- Crash isolation and recovery behavior.
- Memory, CPU, GPU, and audio-device usage under long-running playback.

Do not add libmpv to the production dependency graph until the static wallpaper path, profiling baseline, and native rendering proof of concept are stable.

## Implementation sequence

1. Research and record libmpv API/binding options.
2. Build a standalone Windows playback window proof of concept.
3. Validate video, GIF, audio mute/volume, pause/resume, seeking, FPS cap, and shutdown.
4. Introduce wust-media with worker-thread ownership and typed commands/events.
5. Add persistent media library metadata and playback preferences.
6. Prototype WorkerW desktop hosting behind wust-platform-windows.
7. Run multi-hour stability and resource profiling before release.


## Virtual desktop integration

The media engine must not know about Windows desktop GUIDs. The app/orchestrator resolves the active mode and media identifier through wust-core::VirtualDesktopSettings; wust-platform-windows supplies typed desktop events; wust-storage persists assignments. A future wust-media worker receives only media/session commands and a presentation target abstraction. The current WorkerWHost exposes an HWND-sized integer handle but does not attach or own a libmpv session. Do not create one player per desktop without a bounded resource policy.
