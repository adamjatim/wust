# v0.4.0 design — Animated Wallpapers

**Milestone:** v0.4.0  
**Status:** The production workspace contains the libmpv worker scaffold, Windows WorkerW host, virtual-desktop adapter/router, and a unified eframe Wallpaper workspace. The app-level LiveWallpaperRuntime connects the router to the player in Global mode and recreates the player when route updates arrive. This integration compiles and is covered by workspace CI, but full Windows visual acceptance remains open. Cross-desktop visibility, Explorer/host recovery, multi-monitor behavior, GIF correctness, long-run stability, clean-machine packaging, and LGPL redistribution verification are not release-validated.  
**Target branch:** `dev`  
**Current capability:** static wallpapers are the established workflow; animated playback is experimental and not release-ready.

## 1. Goal

Extend Wust from a static wallpaper manager into an animated wallpaper application while preserving the existing static-image path, bounded background work, and separation between media playback and Windows desktop hosting.

The first implementation target is Windows x64. The design must keep the media engine independent from the Windows-specific desktop-hosting mechanism.

## 2. Scope

### In scope for the milestone

- GIF wallpaper playback with looping.
- Video wallpaper playback using a maintained multimedia backend, with libmpv as the leading candidate.
- Play, pause, resume, stop, and media replacement.
- Seeking for seekable video formats.
- Audio muted by default, with explicit user opt-in and volume control.
- Playback state and actionable error reporting.
- Configurable frame-rate cap / playback pacing.
- Correct cleanup on replacement, application shutdown, display changes, and suspend/resume.
- Windows desktop hosting using WorkerW/Progman, including both Global and Per-desktop virtual-desktop policies.
- Resource and stability measurements for long-running playback.

### Not in the first implementation

- Audio-reactive wallpapers.
- Playlists, schedules, and independent per-monitor playlists (separate from Global/Per-desktop virtual desktop modes).
- Streaming URLs or network playback.
- User-authored shaders and post-processing.
- Transcoding or media editing.
- Linux/macOS desktop hosting.
- Automatic codec downloads.

## 3. Architecture boundaries

Proposed workspace:

```text
apps/wust-app
  ├── wust-core
  ├── wust-storage
  ├── wust-platform-windows
  └── wust-media (new)
```

Responsibilities:

- **wust-app:** media selection, controls, settings, status, and orchestration. It must not own decoder threads or call the libmpv API directly.
- **wust-media:** backend abstraction, playback session lifecycle, command/event types, worker ownership, playback telemetry, and audio/FPS policy.
- **wust-platform-windows:** WorkerW/Progman discovery, native window hosting, window lifecycle, monitor topology, and Windows-specific presentation.
- **wust-storage:** managed media files, metadata, playback preferences, and schema migration.
- **wust-core:** existing static image and placement logic. Keep it independent from multimedia and OS APIs.

The media engine must not assume a desktop parent window remains valid. Presentation handles can be recreated after Explorer restart or display topology changes.

## 4. Backend and rendering decision

See [rendering-runtime-lifecycle-v0.4.md](rendering-runtime-lifecycle-v0.4.md) for the full decision record. The initial production candidate is a native libmpv `wid` surface hosted by the WorkerW child HWND, with eframe remaining the UI/control plane. This is separate from rendering mpv frames into an egui texture. The app locks eframe 0.31.1, whose default native renderer is Glow; eframe changed the default to wgpu in 0.34.0. A separate OpenGL render API experiment against the eframe Glow context remains required as a compatibility comparison. The official mpv v0.42.0 x86_64 LGPL asset is only a candidate: archive contents, DLL dependencies, hashes, source provenance, and notices must be audited before redistribution.

## 4.1. Backend decision and rendering gate

libmpv is the leading candidate because its client API is intended for embedding playback in another application and exposes commands, properties, and events. It supports both GIF and video through its media stack, subject to validation of the selected Windows build and codecs.

Do not choose a Rust binding or add libmpv to the production workspace until the following proof-of-concept gates pass:

1. Identify a maintained Rust binding or a small, auditable FFI boundary.
2. Pin and record the libmpv API/runtime version.
3. Create a standalone Windows x64 playback window.
4. Play a known-good GIF and at least two video samples with different codecs.
5. Verify pause/resume, stop, seek, looping, mute, volume, and playback events.
6. Verify rendering integration with the graphics backend used by eframe.
7. Verify worker-thread ownership and deterministic shutdown.
8. Verify DLL discovery and packaging on a clean Windows machine.
9. Record license obligations for libmpv, FFmpeg, codecs, and all redistributed binaries.

### Rendering integration

Prefer the current libmpv render API when integrating into an application-owned graphics context. Native child-window embedding may be used as a short-lived experiment to validate decoding and playback, but it is not automatically the final architecture: native window embedding can conflict with GUI toolkit behavior and desktop z-order requirements.

The render API has explicit graphics-context and threading constraints. Keep renderer callbacks and normal playback commands on the correct execution paths; never call arbitrary libmpv client functions from a render callback.

If eframe's active renderer cannot share a compatible context safely, compare these options before proceeding:

- A dedicated native media child window hosted by the Windows platform layer.
- A supported graphics interop path between libmpv and eframe.
- A separate presentation process with a narrow IPC protocol.

Do not silently fall back to copying every decoded frame through CPU memory. Any software-frame path must be measured and explicitly accepted.

## 4.2. Unified media library implementation status

The app now imports GIF and common local video containers into the same managed
`library/` collection and the same manifest as still images. Each entry records
a backward-compatible `media_kind` field (`image`, `gif`, or `video`); existing
manifest entries deserialize as `image`. Animated items are selectable from the
Library and open in the shared Wallpaper workspace, where playback controls are
shown contextually rather than on a separate Live page.

Current limitations: animated imports currently receive a neutral generated
thumbnail because video/GIF frame extraction has not yet been integrated.
Animated source dimensions are not populated yet. Placement and focal-point
settings are now passed to libmpv through `panscan`, `video-zoom`, and bounded
`video-align-x` / `video-align-y` settings, but crop behavior still requires
manual Windows validation across source aspect ratios, zoom levels, and codecs.
Do not describe frame-based preview as complete until thumbnail extraction is
implemented and tested.

## 5. GIF and video policy

Start with one backend for GIF and video if the proof of concept confirms reliable behavior. Avoid implementing a second GIF decoder before measuring a concrete need.

Validate these cases separately:

- GIF with transparency.
- GIF with variable frame delays and looping.
- Small animated GIF and high-resolution / high-frame-count GIF.
- H.264 video in a common container.
- A second video codec/container supported by the shipped build.
- Variable-frame-rate media.
- Media with an audio stream and media without audio.
- Corrupt, truncated, unsupported, and zero-duration media.

Audio must be muted by default. A wallpaper must not unexpectedly start sound after app restart or media replacement.

The FPS limit is a presentation/pacing control, not a claim that the encoded source frame rate has changed. Document whether the cap drops presentation updates, adjusts playback speed, or uses backend-specific frame timing.

## 6. Playback session model

A playback session owns one backend instance and has a deterministic lifecycle.

Suggested commands:

- `Load(path)`
- `Play`
- `Pause`
- `Resume`
- `Stop`
- `Seek(position)`
- `SetMuted(bool)`
- `SetVolume(value)`
- `SetFrameRateLimit(value)`
- `Shutdown`

Suggested events:

- `Ready`
- `FileLoaded`
- `PlaybackChanged`
- `PositionChanged`
- `EndOfFile`
- `MediaError`
- `ShutdownComplete`

Use a dedicated worker thread to own the libmpv handle and serialize commands. The UI communicates through channels and receives typed events. The worker must observe shutdown, unload the active media, release render resources, terminate the backend, and join cleanly. Do not detach an unmanaged playback thread.

Media replacement must not leave the previous decoder, audio stream, or GPU resources alive.

## 7. Windows desktop-hosting proof of concept

Implement and validate desktop hosting separately from playback.

Test at minimum:

- Correct placement behind desktop icons.
- Explorer restart and recovery of the desktop host.
- Multiple displays and display topology changes.
- Resolution and DPI changes.
- Lock/unlock and sleep/resume.
- Wallpaper replacement while playback is active.
- App exit and restart.
- Window recreation after invalidation of the native parent/host handle.

The Windows layer owns native window handles and must notify the media presentation layer when the target surface is created, resized, invalidated, or destroyed.

## 8. Performance and stability budgets

Do not set numeric budgets before collecting representative measurements. Every test record must include machine, CPU/GPU, RAM, Windows build, Rust version, backend version, media dimensions, codec, source FPS, playback FPS cap, display resolution, and power mode.

Capture:

- Process CPU time and normalized CPU percentage.
- Working Set and Private Bytes.
- GPU engine utilization and dedicated/shared GPU memory where available.
- Thread and handle counts.
- Frame presentation cadence and dropped/late frames if exposed by the backend.
- Startup-to-first-frame latency.
- Resource behavior after repeated media replacement.
- Resource behavior during a multi-hour playback session.

Test at least idle desktop, GIF playback, 1080p video playback, high-resolution video playback, pause, mute, and repeated switching. Working Set alone is not sufficient evidence of a memory leak.

## 9. Parallel work plan

The milestone is split into independently reviewable tracks to avoid serializing all work:

| Track | Work | Can proceed in parallel? | Output |
|---|---|---|---|
| A — Backend research | Binding/FFI comparison, libmpv version, license and DLL packaging | Yes | Backend decision record |
| B — Playback PoC | Standalone window, GIF/video, controls, events, shutdown | Yes, after minimal backend choice | Reproducible PoC and test notes |
| C — Windows hosting | WorkerW/Progman lifecycle and multi-monitor experiments | Yes, independently of decoder | Native hosting PoC |
| D — Performance | Release thumbnail benchmark and static app CPU/RAM baseline | Yes | Comparable profiling records |
| E — Product/storage | Animated media manifest fields and UI control proposal | Yes, after data model review | Migration and UX design |

Integration begins only after the playback PoC and Windows hosting PoC expose compatible presentation requirements. The first integration should be behind a feature flag or isolated branch until shutdown and recovery behavior are verified.

## 10. Acceptance criteria

- [ ] GIF playback works with transparency, frame delays, and looping.
- [ ] Video playback works for the documented supported codec/container set.
- [ ] Playback controls and playback-state events are reliable.
- [ ] Audio is muted by default and volume preference is persisted.
- [ ] FPS cap behavior is documented and tested.
- [ ] Replacing media releases the previous session and its resources.
- [ ] Shutdown is deterministic; no unmanaged playback threads remain.
- [ ] Desktop hosting stays behind icons and recovers from Explorer restart.
- [ ] Define and validate live-wallpaper behavior across Windows virtual desktop switches.
- [ ] Display changes, lock/unlock, and sleep/resume are handled.
- [ ] Static wallpaper behavior remains unchanged.
- [ ] Clean-machine Windows packaging is verified.
- [ ] Third-party license notices and redistribution obligations are documented.
- [ ] Multi-hour CPU, memory, and stability measurements are recorded.

## 11. Work sequencing

1. Repeat Phase A with the official LGPL runtime, GIF + H.264 samples, error cases, repeated runs, and recorded hashes. Current evidence and commands are in `experiments/libmpv-poc/README.md`.
2. Extend Phase B validation with GIF, resize, explicit window close, repeated load/stop, and clean libmpv teardown. The executable is intentionally separate from eframe.
3. Compare native embedding with the current libmpv render API after verifying eframe's resolved renderer features and context constraints.
4. Treat the isolated WorkerW/Progman PoC as historical evidence only: primary-desktop behind-icons playback passed a maintainer smoke test; switching virtual desktops hides the presentation. Production host discovery, routing, libmpv worker, and app-level Global-mode re-host orchestration now exist. Validate actual visibility and playback restoration on supported Windows builds; a route snapshot or successful HWND creation is not proof of visible playback. Then harden Explorer/host recovery and multi-monitor behavior.
5. Implement both approved Windows virtual desktop modes using the root wust-platform-windows adapter: Global (one media source visible on every desktop) and Per-desktop (stable desktop GUID to media assignment). Policy and persistence contracts are already in wust-core and wust-storage. Validate winvd compatibility on Windows 11 26H2 build 26300.10251 and supported stable builds; its internal COM interfaces remain a compatibility risk.
6. Record compatibility decisions and choose the final presentation path.
7. Add `wust-media` with typed commands/events and deterministic worker lifecycle only after presentation, hosting, and licensing gates pass.
8. Add animated media metadata and preferences to storage with schema migration tests.
9. Integrate playback controls and error states in the UI, then run packaging, recovery, multi-monitor, and long-duration tests.
10. Update user-facing release claims only after acceptance criteria pass.

## 12. References

- [mpv manual — embedding into other programs](https://mpv.io/manual/stable/)
- [libmpv client API](https://github.com/mpv-player/mpv/blob/master/include/mpv/client.h)
- [libmpv render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render.h)
- [libmpv examples and embedding approaches](https://github.com/mpv-player/mpv-examples/tree/master/libmpv)
