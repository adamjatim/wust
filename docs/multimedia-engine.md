# Multimedia engine design (planned)

**Status:** initial `wust-media` worker scaffold and Windows smoke binary are now in the production workspace. The main eframe UI now has a Live page with media selection and Apply/Pause/Resume/Stop controls. No Windows runtime acceptance has been recorded yet. The production workspace also contains virtual-desktop policy, persistence, a Windows desktop-event adapter, WorkerW host, and event-driven host router. See [the v0.4 roadmap](roadmap-v0.4.md) and [the rendering/runtime/lifecycle decision record](rendering-runtime-lifecycle-v0.4.md).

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

## Rendering decision

The current app locks eframe 0.31.1 and does not explicitly select a renderer in `main.rs`. The upstream changelog makes wgpu the default only in eframe 0.34.0, so the expected native renderer here is Glow with default features. Confirm the resolved feature graph and runtime backend on Windows. The libmpv wallpaper HWND still owns a separate native presentation context; do not assume it shares eframe's GL context or GPU resources.

The initial production candidate is a native libmpv `wid` surface hosted by the WorkerW child HWND, while eframe remains the control plane. This is a separate native presentation surface, not an egui texture. A libmpv OpenGL render API experiment against eframe Glow remains a required compatibility comparison, not proof that wgpu and D3D11 share a device.

See `rendering-runtime-lifecycle-v0.4.md` for the decision matrix, context/thread rules, host/player teardown order, virtual-desktop re-host transaction, and acceptance criteria.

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

The initial production candidate is native libmpv `wid` embedding into the WorkerW child HWND, with eframe Glow remaining the control plane. Verify native-window playback, eframe responsiveness, event handling, pause/resume, mute/volume policy, and clean shutdown on Windows. Separately test the libmpv OpenGL render API against an eframe Glow context for an in-app preview; that experiment does not automatically solve presentation on WorkerW because the two windows own separate graphics contexts.

GIF can be supported through libmpv initially if codec/build behavior is validated. A native GIF decoder can be considered later if it provides a clear footprint or latency advantage. Avoid implementing two independent playback stacks before measurement.

## Windows desktop hosting

WorkerW/Progman behavior is Windows-specific and needs an isolated proof of concept. Verify behavior across Explorer restart, display topology changes, lock/unlock, sleep/resume, multiple monitors, and DPI changes. The media engine must not assume that a desktop parent window remains valid forever.

## Dependency and distribution gate

The current runtime candidate is the official mpv v0.42.0 Windows x86_64 libmpv LGPL asset. Its release page labels the Windows LGPL build LGPLv3 and says it is built with `-Dgpl=false` against the LGPL FFmpeg variant. This label does not replace an audit of the actual archive, transitive DLLs, source provenance, hashes, and license notices. Do not bundle the candidate until exact binary-to-source correspondence and obligations for every redistributed dependency are recorded. If source provenance cannot be established, do not redistribute that package.

Before selecting a Rust binding or shipping libmpv binaries, document:

- Supported libmpv API version and binding maintenance status.
- Windows x64 packaging and runtime DLL discovery.
- Codec availability and hardware-decoding fallback behavior.
- License obligations for libmpv and every bundled codec/dependency.
- Crash isolation and recovery behavior.
- Memory, CPU, GPU, and audio-device usage under long-running playback.

Do not add libmpv to the production dependency graph until the static wallpaper path, profiling baseline, and native rendering proof of concept are stable.

## Current implementation slice

`crates/wust-media` dynamically loads libmpv, owns the handle and function pointers on one worker thread, accepts typed playback commands, emits typed events, supports position queries, and joins the worker during shutdown. `apps/wust-app/src/bin/live-wallpaper-smoke.rs` combines that worker with a production WorkerW host for a bounded manual Windows test. The main UI now starts this worker for one primary-display surface. Media is read from the selected path and is not copied into the library; Global/Per-desktop router integration and player re-hosting are still pending. Do not call the feature user-ready until Windows tests pass.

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


## Local libmpv runtime (Windows x86_64)

For local development, place the extracted libmpv runtime files in
`vendor/libmpv/windows-x86_64/bin/`. Keep `libmpv-2.dll` (or the supported
`mpv-2.dll` name) and all DLL dependencies supplied by the same runtime
package together in that directory. Do not commit the binary files; this
repository tracks the directory instructions, setup script, and runtime
manifest only.

The loader resolution order is:

1. Explicit `WUST_LIBMPV_PATH`, when set.
2. DLL next to the application executable.
3. `vendor/libmpv/windows-x86_64/bin/` next to the executable (portable package layout).
4. The workspace `vendor/libmpv/windows-x86_64/bin/` directory (Cargo development layout).
5. Existing Windows DLL search locations.

Run the validation helper after copying/extracting the runtime:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/setup-libmpv.ps1
```

The helper validates the expected DLL and prints SHA-256 hashes; it does not
download, modify, or certify the runtime. The selected archive, transitive
dependencies, codec build options, source correspondence, and LGPL notices
remain a separate release-audit requirement. Local presence is not approval
to redistribute.
