# libmpv proof of concept — implementation plan

**Target:** Windows x64  
**Status:** Phase A runtime smoke, Phase B visible native-window playback, and the first Phase C WorkerW desktop-host smoke test have passed maintainer-run Windows x64 tests using the mpv v0.42.0 GPL build. The maintainer confirmed that H.264 video renders behind desktop icons on the primary virtual desktop and that the PoC reaches its clean runtime-limit shutdown. Switching to another Windows virtual desktop makes the wallpaper presentation disappear; cross-virtual-desktop behavior is not implemented or validated. The intended LGPL build still needs separate verification. No libmpv dependency or native binary has been added to the production workspace. The root workspace now includes platform-independent Global/Per-desktop assignment models, atomic settings persistence, a Windows-only winvd adapter, and a WorkerW child-window host lifecycle. The root host still needs manual visual validation and does not implement cross-desktop routing or playback.  
**Related roadmap:** [v0.4 animated wallpaper](roadmap-v0.4.md)

## 1. Current technical facts

- Wust is a Rust 2021 workspace and currently uses eframe 0.31 with default features enabled.
- The application does not explicitly select a renderer in NativeOptions.
- eframe changed its default renderer to wgpu in version 0.34. The current 0.31 line therefore predates that change; verify the actual resolved feature graph with `cargo tree -e features -i eframe` on the target build before implementing graphics interop.
- libmpv recommends the render API for GUI embedding. Native window embedding via the `wid` option is simpler but can have GUI toolkit and platform-specific issues.
- libmpv's current render API exposes OpenGL, Direct3D 11, and software backends. Its OpenGL path requires the same current context on the render thread and strict serialization of render API calls. Do not call client API functions from render callbacks.
- The render API's update callback is notification-only; it must not call mpv APIs. Rendering/update work must be scheduled onto the correct render thread.
- `libmpv2` 7.0.1 is edition 2024, while Wust declares edition 2021 and MSRV 1.81. Compatibility of older `libmpv2` releases with the project's MSRV has not been verified, so the PoC does not depend on that wrapper.
- The Phase A harness uses a small, explicit dynamic-loading FFI boundary against the public libmpv client API. This avoids a build-time import-library requirement and keeps the experiment isolated; it is not yet the final production binding decision.
- The wrapper project's documented minimum is libmpv API 2.0 / mpv 0.35.0. Its Windows `build_libmpv` path expects prebuilt 32/64-bit artifacts through `MPV_SOURCE`.

## 2. Candidate selection

Do not select a production Rust binding yet. The isolated PoC currently uses direct dynamic loading for the small Phase A API surface. Revisit a maintained wrapper or retain a carefully audited FFI layer only after the runtime and rendering experiments identify the required API surface.

Use the official mpv **v0.42.0 Windows x86_64 LGPL** package as the distribution-oriented runtime candidate: `libmpv-v0.42.0-x86_64-w64-mingw32-lgpl.zip`. The release page identifies the Windows LGPL assets as LGPLv3, while the GPL assets are GPLv3. Avoid the `git-release` development build for the baseline. Verify the archive's license notices and complete dependency stack; do not infer redistribution obligations from the DLL label alone.

Record the exact release tag, binary hashes, API version, and license notices used by the PoC. Never commit DLLs or import libraries into the source repository.

## 3. PoC phases

### Phase A — runtime and decoding

**Implemented:** `experiments/libmpv-poc` contains a standalone CLI harness that dynamically loads libmpv, checks the client API version, initializes an instance, requests a local file, listens for `file-loaded`, `video-reconfig`, and `playback-restart`, and tears down deterministically. It mutes audio and uses null audio/video outputs, so this is a media-load/playback-start smoke test rather than visible playback. Both PowerShell and Git Bash helpers are provided and capture SHA-256 hashes for the selected DLL and media files.

**Maintainer runtime evidence (Windows x64):**

- Shell: Git Bash, also the default terminal in Zed.
- Runtime package: mpv v0.42.0 x86_64 **GPL** build. It loaded successfully; this does not satisfy the intended LGPL distribution check.
- Reported client API: 2.6.
- Sample: local H.264 MP4.
- Runtime cap: 15 seconds.
- Observed: `start-file`, `file-loaded`, `video-reconfig` twice, and `playback-restart`.
- Outcome: PASS; the media loaded and the playback pipeline started.
- `end-file` was not observed because `loop-file=inf` is enabled and the run stopped at the runtime limit.
- No visible frame was presented because `vo=null`; this is not a rendering test.
- DLL/media SHA-256 values were not captured in this first manual run.

The test establishes that this particular DLL and media file work in the maintainer's environment. It does not establish clean-machine DLL dependency resolution, LGPL compliance, full codec coverage, visible presentation, playback controls, or wallpaper hosting.

Remaining Phase A checks:

1. Repeat using the official LGPL x64 asset and capture hashes.
2. Test both GIF and H.264 MP4.
3. Exercise malformed/unsupported media and repeated process runs.
4. Verify clean shutdown and stable resource counters.

### Phase B — visible presentation

**Maintainer runtime evidence (Windows x64):**

- The `wust-libmpv-native-window` target compiled successfully with the `native-window` feature after enabling the required `windows-sys` bindings.
- The standalone Win32 host window displayed and played the local H.264 MP4 sample successfully using `vo=gpu` and `wid`.
- Runtime invocation used the 60-second limit; the maintainer reported smooth playback.
- Runtime package was the mpv v0.42.0 x86_64 **GPL** build. This confirms the presentation path in this environment, not the intended LGPL distribution candidate.
- DLL/media hashes were not captured in this manual run.
- Resize behavior, explicit close-before-timeout behavior, repeated load/stop cycles, and clean-machine DLL resolution remain to be tested separately.

This is a successful standalone visible-presentation proof, not an eframe integration or desktop wallpaper host.

Two presentation paths are being evaluated independently:

- **Native child/window embedding:** the standalone top-level Win32 host-window experiment has passed a maintainer-run visible H.264 playback test on Windows x64 using `wid` (`vo=gpu`). It remains separate from eframe. Resize behavior, explicit close, and shutdown stress tests remain open.
- **Render API:** next compare a GL context compatible with the resolved eframe renderer and use the current libmpv render API. Verify context ownership, update notifications, resizing, and teardown.

Do not use the deprecated `opengl-cb` API. Do not copy every decoded frame through CPU memory as the default path.

Start with native HWND embedding to validate that the selected libmpv runtime can present frames in a normal window. Then compare with the render API. If native window embedding proves reliable and WorkerW can host it correctly, it may be the pragmatic Windows presentation path. If not, investigate render API integration or a separate presentation process.

### Phase C — Windows desktop host

**Implemented and visually smoke-tested on the maintainer's Windows machine:** the isolated native-window PoC accepts `--desktop`. It locates `Progman`, tries three commonly used parameter variants of the undocumented Explorer message `0x052C` with a one-second timeout each, then checks both the classic top-level `WorkerW` sibling following the window containing `SHELLDLL_DefView` and a direct `WorkerW` child of `Progman`. A candidate is checked with `IsWindow` before it is used as the parent of a child host window sized to the primary display. libmpv receives that child HWND through `wid` and continues to use `vo=gpu`. The maintainer confirmed visible looping H.264 playback behind desktop icons on the primary virtual desktop. When switching to another Windows virtual desktop, the wallpaper presentation disappears. This is a known limitation of the current WorkerW child-host experiment, not evidence that decoding or playback stopped; process behavior during the switch still needs a separate observation.

This is a feasibility experiment, not a stable Windows API contract. The technique depends on undocumented Explorer behavior and may differ across Windows builds. It currently targets only the primary display.

Required manual validation:

1. Confirm the video appears behind desktop icons, not above application windows.
2. Confirm the desktop remains interactive and icons can be selected.
3. Let the runtime limit expire and confirm the child window and libmpv session shut down cleanly.
4. Test Explorer restart and host recreation.
5. Test multi-monitor, DPI/resolution changes, lock/unlock, and sleep/resume.

Playback and desktop hosting remain separate modules. A successful standalone HWND test does not count as WorkerW validation.

### Virtual desktop behavior

The first WorkerW smoke test is confirmed only on the virtual desktop where the PoC starts. The host is a child HWND of an Explorer `WorkerW`; when Windows switches virtual desktops, that shell host may no longer be the visible desktop surface, so the child wallpaper is not visible on the newly active desktop. This is currently an observed limitation, not a supported cross-desktop behavior.

Do not try to solve this by calling `IVirtualDesktopManager::MoveWindowToDesktop` on the child HWND: the documented API operates on top-level windows and is intended to move an auxiliary window alongside its owning application's window, not to pin a wallpaper child to every desktop. Avoid undocumented `IVirtualDesktopManagerInternal` interfaces until a separately justified compatibility decision exists. The product decision is now to support both modes: Global (one media source on every desktop) and Per-desktop (one assignment per stable desktop GUID). The root workspace has the policy/persistence contract, a winvd-backed event adapter, and a dedicated-thread WorkerW host. Next validate the root host, implement cross-desktop host routing for both modes, and attach the media engine.

## 4. Experiment layout

Keep the first experiment out of the production Cargo workspace:

```text
experiments/
  libmpv-poc/
    README.md
    Cargo.toml
    src/
      main.rs
      bin/
        native-window.rs
scripts/
  test-libmpv-poc.ps1
  test-libmpv-poc.sh
```

The experiment remains excluded from the root Cargo workspace and root CI. The Phase A CLI depends on `libloading`; the optional `native-window` feature adds `windows-sys` only for the Windows presentation binary. Production virtual-desktop policy, persistence, the winvd platform adapter, and the primary-display WorkerW host now live in the root workspace; libmpv and the PoC's native playback binary remain isolated. Keep the experiment as a historical/manual reproduction reference, not as the implementation location.

## 5. Required test media

Use redistributable local test files and record their SHA-256 hashes:

- Transparent GIF with variable frame delays.
- Short H.264 MP4 with no audio.
- Short H.264 MP4 with an audio stream.
- One additional codec/container supported by the selected LGPL build.
- Corrupt/truncated file for error-path testing.

Do not commit media files unless their redistribution license is clear. Document where the test files were obtained and their licenses.

## 6. Acceptance criteria

- [x] Standalone Phase A harness and documented DLL discovery are implemented.
- [x] One Windows x64 runtime smoke test loaded an MP4 and observed playback-start events (GPL build; see qualification above).
- [x] Git Bash/Zed workflow is documented and has a helper script.
- [ ] libmpv DLL loads from the documented runtime location on a clean Windows x64 machine.
- [ ] The selected LGPL binary is confirmed and its hash recorded.
- [ ] GIF and H.264 files load successfully in the headless decode smoke test.
- [x] H.264 playback is visible in a standalone Win32 window (one maintainer-run Windows x64 test; GPL runtime).
- [ ] GIF playback is visible in a standalone window.
- [ ] Pause, resume, stop, looping, and end-of-file events work.
- [ ] Audio is muted by default.
- [ ] Unsupported/corrupt media produces a recoverable error.
- [ ] Window resize and close do not crash or leak the process.
- [ ] Repeated load/stop cycles return resource counters to a stable range.
- [ ] The render API experiment follows the required context/thread rules.
- [x] WorkerW desktop-host mode compiles and visibly renders behind desktop icons on the primary virtual desktop (maintainer smoke test; not full acceptance).
- [ ] The PoC can be built on a clean Windows x64 machine using documented steps.
- [ ] Exact third-party versions, binary hashes, and license notices are recorded.

## 7. References

- [libmpv2 release history and changelog](https://docs.rs/crate/libmpv2/latest/source/CHANGELOG.md)
- [libmpv2 7.0.1 package manifest and license](https://docs.rs/crate/libmpv2/7.0.1/source/Cargo.toml)
- [libmpv client API](https://github.com/mpv-player/mpv/blob/master/include/mpv/client.h)
- [libmpv render API](https://github.com/mpv-player/mpv/blob/master/include/mpv/render.h)
- [mpv embedding examples](https://github.com/mpv-player/mpv-examples/tree/master/libmpv)
- [Official mpv releases and Windows LGPL builds](https://github.com/mpv-player/mpv/releases)


## 8. Native-window experiment invocation

Build on Windows x64:

```bash
cargo check --manifest-path experiments/libmpv-poc/Cargo.toml --features native-window --bin wust-libmpv-native-window
cargo build --manifest-path experiments/libmpv-poc/Cargo.toml --release --features native-window --bin wust-libmpv-native-window
```

Run from Git Bash (the DLL directory should remain available on `PATH` for dependent DLL resolution):

```bash
export WUST_LIBMPV_PATH="C:/path/to/libmpv-2.dll"
export PATH="$(dirname "$WUST_LIBMPV_PATH"):$PATH"

cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release --features native-window --bin wust-libmpv-native-window -- \
  "C:/path/to/sample.mp4" --runtime-seconds 60
```

This executable creates a standalone Win32 window, configures libmpv with `vo=gpu` and the window handle via `wid`, mutes audio, and loops the media. Close the window or wait for the runtime limit. It is not integrated into eframe or the Windows desktop layer. Record whether the window displays frames, whether resizing works, and whether close/shutdown is clean. A successful compile is not evidence of successful presentation.
