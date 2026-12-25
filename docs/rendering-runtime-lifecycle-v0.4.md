# v0.4 rendering, runtime, and lifecycle decision record

**Status:** Architecture decision recorded; runtime and legal acceptance remain open.  
**Target:** Windows x64, production workspace on `dev`.  
**Decision scope:** eframe rendering, libmpv presentation, LGPL distribution, player lifecycle, and the first usable live-wallpaper vertical slice.

## 1. Repository facts audited

- `apps/wust-app` depends on `eframe = 0.31` through the workspace dependency. It does not currently select a renderer explicitly.
- The current production UI is an eframe/egui application. Its existing import/library path accepts static image formats only.
- The production workspace contains a libmpv worker and a LiveWallpaperRuntime that consumes router updates and binds the player to the supplied WorkerW HWND. This integration is experimental and still requires Windows visual acceptance.
- `experiments/libmpv-poc` dynamically loads libmpv and has separate null-output and native-HWND smoke binaries. It is excluded from the production workspace.
- The maintainer has observed visible H.264 playback behind desktop icons on the primary desktop using the isolated native-HWND/WorkerW PoC and a GPL runtime. This is evidence for that environment only; it is not an LGPL distribution test or a production feature.

These facts mean the next step is not to add an untested libmpv dependency directly to the UI. It is to prove a narrow production presentation boundary first.

## 2. Rendering decision

### 2.1 Keep the eframe control plane separate from the wallpaper surface

Wust's eframe 0.31.1 window is the control plane: library, media selection, settings, and playback controls. Its default native renderer is Glow; wgpu became eframe's default renderer in 0.34.0. The wallpaper is a separate native Windows surface owned by `wust-platform-windows`.

The initial production candidate is:

1. eframe remains on its existing renderer (currently the default eframe configuration; no explicit renderer selection is made in `main.rs`).
2. The Windows platform layer creates the WorkerW child HWND.
3. A worker-owned libmpv instance uses the native-window `wid` embedding path to present directly into that HWND.
4. The UI communicates with the playback worker using typed commands and receives typed status/events. UI code must not call libmpv or own its decoder thread.

This is not the same as rendering libmpv frames into an egui texture. It avoids assuming that eframe's Glow context can be shared with a separately created WorkerW/VO context. It also preserves a direct native presentation target behind desktop icons.

### 2.2 Render API comparison remains a required experiment

libmpv v0.42.0 adds a Direct3D 11 render API backend. The app locks eframe 0.31.1 and does not explicitly select `NativeOptions::renderer`. The 0.31 line predates the 0.34.0 change that made wgpu the default, so the expected native UI renderer with default features is Glow. Confirm the resolved feature graph and runtime renderer on Windows. The wallpaper's native HWND/VO context is still separate from eframe's GL context; do not assume they share textures or synchronization primitives.

Run these comparisons in an isolated Windows harness before changing the production renderer:

| Candidate | What it proves | Main risk | Decision |
|---|---|---|---|
| libmpv native `wid` HWND -> WorkerW child | Direct wallpaper presentation into the native desktop host | Window lifetime, z-order, resize, and re-hosting | **Initial production candidate** |
| libmpv OpenGL render API -> eframe Glow callback | Direct mpv rendering into an eframe-owned GL context for an in-app preview | Thread/current-context rules; does not automatically target WorkerW | Required compatibility experiment |
| libmpv D3D11 render API -> eframe wgpu (only if explicitly enabled) | D3D11/D3D12 or other wgpu backend interop | Device/resource sharing and synchronization are non-trivial | Research only; not the current eframe renderer |
| CPU frame copy -> egui texture | Backend-independent fallback | Per-frame CPU copies, upload cost, latency, and memory bandwidth | Reject unless measured and explicitly accepted |

The OpenGL render API experiment must:
- Run eframe with its Glow renderer explicitly selected for the test build.
- Create the mpv render context only after a valid GL context exists.
- Call mpv rendering only while the expected GL context is current, on the owning render thread.
- Use the libmpv update callback only to schedule a repaint; do not call normal libmpv client commands from that callback.
- Destroy the mpv render context before destroying the GL context.
- Test resize, repeated load/stop, and app close.

The experiment demonstrates preview/context compatibility only. It does not replace the WorkerW HWND presentation proof.

### 2.3 Native HWND attachment contract

The Windows platform layer owns the HWND. The media worker owns the libmpv instance. The orchestration layer enforces this ordering:

**Start**
1. Resolve the selected media ID to a validated local path.
2. Create and validate the WorkerW child host.
3. Start the media worker and pass the host handle as an opaque presentation target.
4. Create the mpv handle, set all startup options (including `wid`, muted audio, and looping), initialize, and load the media.
5. Report `Ready`, then `FileLoaded` / `PlaybackStarted` only after the corresponding libmpv events arrive.

**Stop / shutdown**
1. Stop accepting new media commands.
2. Issue stop/unload and wait for the worker to process it.
3. Destroy the libmpv render/player resources and call `mpv_terminate_destroy`.
4. Join the worker thread and emit `ShutdownComplete`.
5. Only then destroy the WorkerW host HWND.

The player must never retain or render into an HWND after the host is destroyed. Do not detach a playback thread. Use bounded event waits so the worker can observe shutdown promptly.

**Media replacement**
- Validate the new path before disturbing the current session.
- Serialize replacement through the worker.
- Stop/unload the previous item before loading the new one.
- On failure, report a typed error and leave the engine in a known stopped or recoverable state; do not leave the old and new decoder sessions active simultaneously.

### 2.4 Virtual desktop re-hosting

The router recreates a WorkerW host on desktop changes, and the app-level LiveWallpaperRuntime consumes the route update by stopping/joining the old player and starting a new libmpv session against the new HWND. The native `wid` option is configured during player initialization; the runtime therefore recreates the player rather than assuming that an initialized session can be safely retargeted. This integration still needs visual Windows acceptance.

For the first integrated slice, use a deterministic re-host transaction:
1. Capture the current media path, playback position, and play/pause state.
2. Stop and destroy the player before the old host is destroyed.
3. Let the router publish the new host handle and generation.
4. Create a new player bound to the new HWND.
5. Load the same media, seek to the captured position when supported, and restore the previous play/pause state.

This may introduce a short playback discontinuity. Treat it as a documented first-slice limitation, not as seamless session continuity. The Global-mode acceptance test must quantify the discontinuity and verify that playback position does not reset to zero. A later implementation may replace the player session only if the libmpv API and host behavior prove safe retargeting.

For Per-desktop mode, resolve the media assignment by stable desktop GUID, not by desktop index. The first implementation may keep one active player and switch media on desktop changes; do not create an unbounded player per desktop. Persist the last-known position per assignment only after the player reports a valid position.

## 3. Runtime and LGPL distribution gate

### 3.1 Candidate package

The current candidate for investigation is the official mpv v0.42.0 Windows x86_64 libmpv LGPL asset, which the release page describes as an LGPLv3 build made with `-Dgpl=false` against the LGPL FFmpeg variant. The release also introduces the libmpv D3D11 render API.

This is a candidate, not an approved redistributable. The upstream mpv copyright file describes source-level licensing and warns that linked libraries can change the resulting license. The release asset's build label and the source tree's general licensing description must both be checked against the exact binary package.

### 3.2 Required evidence before bundling

Do not ship a runtime until all items below are recorded in a checked-in audit:

- Exact archive URL, release tag, retrieval date, archive SHA-256, and architecture.
- Complete archive file inventory, including `libmpv-2.dll`, import library, headers, runtime DLLs, plugins, and license/notice files.
- SHA-256 for every redistributed binary.
- Exact libmpv client API version returned by `mpv_client_api_version()`.
- Dependency inventory for every bundled DLL, including FFmpeg, libplacebo, libass, zlib, and any additional components actually present.
- License identifier and corresponding license text for every binary and bundled resource.
- Exact corresponding source revision/archive and build recipe for every LGPL component, plus any patches and configuration flags.
- Confirmation that no GPL-only or nonfree FFmpeg options or libraries are present in the selected build.
- Clean Windows x64 machine test with only the packaged runtime directory available; no developer PATH or installed mpv may satisfy missing dependencies.
- A redistribution package containing the required license notices and source/source-offer materials.

A public upstream discussion has raised a source-provenance question for the v0.42.0 Windows LGPL build. Until the exact corresponding sources and build inputs can be established, do not treat the official asset as automatically compliant for redistribution.

### 3.3 LGPL packaging policy

- Prefer dynamic loading of the separate libmpv DLL; do not statically link the LGPL library into Wust.
- Ship the applicable LGPL license text and prominent third-party notices.
- Preserve upstream copyright and attribution notices.
- Provide the exact corresponding source and modifications, or another source-delivery mechanism allowed by the exact license version, for the LGPL binaries that Wust conveys.
- Ensure users can replace/modify the LGPL library and use the modified library with Wust. Keep the application/runtime boundary and packaging layout compatible with this requirement.
- Audit every transitive dependency separately. An LGPL mpv build does not automatically make every dependency LGPL.
- Do not make a legal conclusion based only on an archive filename, a release label, or the absence of a GPL-only feature.
- If source provenance cannot be proven, do not redistribute that binary. Keep it as a local developer-supplied runtime only, or build a reproducible LGPL configuration whose sources and recipe can be published.

This is an engineering compliance checklist, not legal advice. Final redistribution approval requires review of the actual binaries, sources, notices, and license texts.

## 4. Playback worker API and state model

The initial `wust-media` crate now exists as a worker-owned libmpv scaffold. It is not release-ready and has not passed Windows runtime validation. Its public surface should remain backend-neutral:

Commands:
- `Load { path }`
- `Play`
- `Pause`
- `Resume`
- `Stop`
- `Seek { position }`
- `SetMuted { muted }`
- `SetVolume { volume }`
- `SetLooping { enabled }`
- `SetFrameRateLimit { fps }`
- `Shutdown`

Events:
- `EngineReady`
- `FileLoaded { duration }`
- `PlaybackStateChanged { state }`
- `PositionChanged { position }`
- `EndOfFile`
- `MediaError { operation, message }`
- `HostLost`
- `ShutdownComplete`

State transitions:
`Stopped -> Starting -> Ready -> Loading -> Playing <-> Paused -> Stopping -> Stopped`

Errors must transition to a known recoverable state. Commands received after shutdown begins must be rejected. Shutdown must be idempotent from the orchestration layer.

Keep the libmpv handle, function pointers, event polling, and player teardown on one dedicated worker thread. Keep the DLL loaded for at least as long as every function pointer and player handle exists. Do not expose raw libmpv pointers to the UI or platform crate.

## 5. First usable live-wallpaper vertical slice

The first end-to-end feature should be intentionally narrow:

- Windows x64 only.
- One active monitor initially (primary display).
- One selected local H.264 MP4 and one GIF fixture, both redistributable test assets.
- WorkerW child host behind desktop icons.
- Muted by default; looping enabled by default.
- UI actions: choose video/GIF, Apply as live wallpaper, Pause, Resume, Stop.
- A clear playback status and recoverable errors.
- Global mode first, followed by Per-desktop assignment once re-hosting is proven.
- Static image apply remains unchanged and remains the fallback if live playback cannot start.

Do not claim GIF support until a GIF with transparency and variable frame delays is visually verified using the exact runtime that will ship.

### Acceptance sequence

1. **Runtime load:** clean Windows machine loads the selected DLL and all dependencies without PATH leakage.
2. **Presentation:** H.264 appears behind icons, not above application windows; desktop icons remain clickable.
3. **UI coexistence:** eframe remains responsive while playback is active; minimize/restore the UI without stopping the wallpaper.
4. **Controls:** pause, resume, stop, loop, mute, and media replacement work.
5. **GIF:** transparency, variable frame delays, and looping are visibly correct.
6. **Failure:** missing DLL, missing dependency, corrupt media, unsupported codec, and invalid HWND produce actionable errors.
7. **Re-host:** switch virtual desktops repeatedly; verify no orphan HWND, no duplicate player, and playback position restoration.
8. **Shutdown:** close Wust while playing; confirm player termination precedes HWND destruction and all worker threads join.
9. **Stress:** at least 50 media replacement cycles and 100 desktop switches, followed by a multi-hour playback soak and resource capture.
10. **Packaging:** repeat the above on a clean Windows x64 environment using only the packaged LGPL runtime and compliance materials.

## 6. Current status

### Manual WorkerW + libmpv smoke

The production workspace includes a bounded smoke binary. On Windows x64, run:

```bash
export WUST_LIBMPV_PATH="C:/path/to/libmpv-2.dll"
export PATH="$(dirname "$WUST_LIBMPV_PATH"):$PATH"

cargo run -p wust-app --release --bin live-wallpaper-smoke -- "C:/path/to/sample.mp4" 120
```

The binary creates the production WorkerW host, starts the worker-owned player with that HWND, loads one local media file, reports libmpv events for up to the requested duration, then joins the player before releasing the host. The main eframe Live page now starts the same worker for the selected local file. The smoke binary remains useful for isolating WorkerW/player behavior from the rest of the UI. A successful compile is not proof of visible playback or deterministic native-driver shutdown; record the visual result, API version, runtime archive/DLL hashes, and errors.

| Gate | Status | Evidence / next action |
|---|---|---|
| eframe renderer identified | Strongly inferred; runtime check pending | Cargo.lock resolves eframe 0.31.1; upstream changed wgpu to the default only in 0.34.0, so default native renderer is Glow. Confirm the resolved feature graph and log/runtime renderer on Windows. |
| Native HWND presentation | PoC passed | Maintainer observed H.264 behind icons on primary desktop using GPL runtime. Repeat with candidate LGPL runtime. |
| libmpv render API with eframe | Not tested | Add Glow-context experiment; keep it separate from production WorkerW presentation. |
| LGPL runtime identity | Candidate identified | v0.42.0 x86_64 LGPL release asset exists; inspect actual archive. |
| Dependency/license inventory | Blocked | Need archive extraction, DLL inventory, hashes, exact source and build recipe. |
| Deterministic player lifecycle | Worker scaffold implemented; Windows tests pending | `wust-media` owns libmpv on one worker thread and joins on shutdown; run repeated load/stop/shutdown and failure-path tests on Windows. |
| WorkerW attachment in production | Integrated; visual acceptance pending | LiveWallpaperRuntime consumes route updates, stops/joins the old player before releasing retired hosts, starts a player on the new HWND, and restores playback state after FileLoaded. Validate on Windows. |
| User-facing live wallpaper | Main eframe Live page integrated; Windows runtime pending | Choose local GIF/video and Apply/Pause/Resume/Stop on one primary-display WorkerW surface; test on Windows before claiming it works. |

## 7. Upstream references

- [mpv v0.42.0 release notes and Windows LGPL assets](https://github.com/mpv-player/mpv/releases/tag/v0.42.0)
- [libmpv render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render.h)
- [libmpv OpenGL render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render_gl.h)
- [libmpv D3D11 render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render_d3d11.h)
- [libmpv embedding examples](https://github.com/mpv-player/mpv-examples/tree/master/libmpv)
- [mpv source licensing notes](https://github.com/mpv-player/mpv/blob/master/Copyright)
- [LGPL v2.1 text](https://www.gnu.org/licenses/old-licenses/lgpl-2.1.html)
- [LGPL v3 text](https://www.gnu.org/licenses/lgpl-3.0.html)
- [Upstream discussion: source code for the official libmpv 0.42.0 Windows LGPL build](https://github.com/mpv-player/mpv/discussions/18938)
