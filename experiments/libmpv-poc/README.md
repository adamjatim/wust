# Wust libmpv runtime PoC

This is a historical, isolated experiment intentionally excluded from the production workspace. It dynamically loads the native libmpv shared library and does not add libmpv to the Wust application or link it at build time. Production virtual-desktop policy, persistence, and a Windows desktop-event adapter now live under the root workspace; this experiment remains evidence for standalone playback and WorkerW presentation only.

## What it proves

The current harness is **Phase A: runtime/decode smoke test only**. It checks that the selected library can be loaded, creates and initializes an mpv instance, loads a local media file, receives the `file-loaded` event, and shuts down through RAII. It also reports the named `video-reconfig` and `playback-restart` events when emitted.

For a safe, deterministic smoke test it sets:

- `config=no` and `terminal=no`;
- `vo=null` and `ao=null` (no visible output);
- `mute=yes`;
- `loop-file=inf`.

This validates libmpv initialization and media loading/playback startup, not visible rendering, codec completeness, WorkerW hosting, or production playback quality. It deliberately does not claim that GIF/video wallpaper playback is implemented.

## Requirements

- Rust 1.81 or newer (edition 2021).
- Windows x64 for the initial runtime experiment.
- The official mpv **v0.42.0 Windows x86_64 LGPL** package is the intended distribution candidate: `libmpv-v0.42.0-x86_64-w64-mingw32-lgpl.zip`. Confirm the archive contents and hash when downloading.
- Extract the complete archive outside the repository; keep the DLL and any runtime dependencies together. Do not commit third-party binaries.

The official release page distinguishes GPLv3 and LGPLv3 Windows builds. Use the LGPL x64 asset for distribution-oriented validation, retain its license notices, and verify the complete dependency stack before redistribution. Dynamic loading does not remove third-party license obligations.

## Build

From the repository root:

```bash
cargo check --manifest-path experiments/libmpv-poc/Cargo.toml
cargo build --manifest-path experiments/libmpv-poc/Cargo.toml --release
```

## Run from Git Bash (including Zed)

Set the DLL path using Bash syntax. Use forward slashes in Windows paths:

```bash
export WUST_LIBMPV_PATH="C:/path/to/libmpv-2.dll"
export PATH="$(dirname "$WUST_LIBMPV_PATH"):$PATH"

cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release -- \
  "C:/path/to/sample.mp4" \
  --runtime-seconds 15
```

Or use the Bash helper for multiple media files and SHA-256 capture:

```bash
bash scripts/test-libmpv-poc.sh \
  --libmpv "C:/path/to/libmpv-2.dll" \
  --runtime-seconds 15 \
  --media "C:/path/to/sample.gif" \
  --media "C:/path/to/sample.mp4"
```

## Run from PowerShell

The PowerShell helper remains available:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/test-libmpv-poc.ps1 `
  -LibraryPath "C:\path\to\libmpv-2.dll" `
  -MediaPath "C:\path\to\sample.gif","C:\path\to\sample.mp4" `
  -RuntimeSeconds 15
```

Or invoke the harness directly:

```powershell
$env:WUST_LIBMPV_PATH = "C:\path\to\libmpv-2.dll"
cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release -- "C:\path\to\sample.mp4" --runtime-seconds 15
```

A successful run prints `PASS` after receiving `file-loaded`. Try both a small GIF and an H.264 MP4. Use media that you are permitted to test and redistribute; do not commit media files unless their license allows it.

## Recorded runtime result

Initial Windows x64 test supplied by the project maintainer:

- Shell: Git Bash (also used as the default terminal in Zed).
- Library: mpv v0.42.0 Windows x86_64 **GPL** package, loaded from `libmpv-2.dll`; this was a functional smoke test, not the intended LGPL distribution candidate.
- Client API reported: `2.6`.
- Input: local H.264 MP4 sample.
- Runtime limit: 15 seconds.
- Events observed: `start-file`, `file-loaded`, `video-reconfig` (twice), and `playback-restart`.
- Result: PASS; the media loaded and the playback pipeline started.
- `end-file` was not observed because looping is enabled and the harness stopped at its 15-second runtime limit. This is expected for this run.
- The harness used null video/audio outputs and mute, so this result does **not** demonstrate visible frame presentation.

The DLL and media SHA-256 values were not captured for this first manual run. Repeat with the helper script and the official LGPL asset to produce reproducible hashes and a distribution-relevant record.

## Phase B: visible native-window experiment

A separate Windows-only binary creates a normal Win32 top-level window and passes its HWND to libmpv using `wid` with `vo=gpu`. It is deliberately isolated from eframe and the production workspace. The same binary now also exposes an experimental `--desktop` mode described below.

Build from Git Bash on Windows x64:

```bash
cargo check --manifest-path experiments/libmpv-poc/Cargo.toml --features native-window --bin wust-libmpv-native-window
cargo build --manifest-path experiments/libmpv-poc/Cargo.toml --release --features native-window --bin wust-libmpv-native-window
```

Run:

```bash
export WUST_LIBMPV_PATH="C:/path/to/libmpv-2.dll"
export PATH="$(dirname "$WUST_LIBMPV_PATH"):$PATH"

cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release --features native-window --bin wust-libmpv-native-window -- \
  "C:/path/to/sample.mp4" --runtime-seconds 60
```

The window should display the video. Audio is muted and playback loops. Close the window or wait for the runtime limit. This implementation is a presentation-path experiment, not an eframe integration or desktop wallpaper host. It must be visually tested on Windows; compile success alone does not establish that `wid` works with the selected runtime/driver.

## Recorded Phase B visible-playback result

Maintainer-run Windows x64 test:

- The native-window target compiled successfully with `--features native-window`.
- The standalone Win32 window visibly played the local H.264 MP4 sample through libmpv's `wid` / `vo=gpu` path.
- Runtime limit: 60 seconds; playback was reported as smooth.
- Runtime package: mpv v0.42.0 x86_64 **GPL** build. This is a functional presentation test, not LGPL distribution verification.
- DLL and media SHA-256 values were not captured.
- Resize behavior, explicit close-before-timeout, repeated playback cycles, and clean-machine DLL resolution have not yet been separately verified.

This confirms visible standalone presentation in the maintainer's environment. It does not mean Wust's production application supports animated wallpapers; the PoC remains outside the production workspace.

## Next gates

1. Repeat runtime tests with the official LGPL x64 package and record archive/DLL hashes, API version, and license notices.
2. Test GIF presentation, malformed/unsupported media, and repeated process/playback runs.
3. Verify resize, explicit close, and clean libmpv shutdown under repeated cycles.
4. Compare native embedding with the libmpv render API after checking the actual eframe renderer feature graph.
5. Begin the separate WorkerW/Progman desktop-hosting PoC; standalone visible H.264 presentation has now been demonstrated.

No DLL, import library, or test media is included in this repository.


## Phase C: experimental WorkerW desktop host

The native-window binary now accepts `--desktop`. In this mode it:

1. Locates the shell's `Progman` window.
2. Sends Explorer's commonly used but **undocumented** `0x052C` message with a bounded timeout.
3. Enumerates top-level windows, finds the one containing `SHELLDLL_DefView`, then locates the following `WorkerW`.
4. Creates a visible Win32 child window under that WorkerW and sizes it to the primary display.
5. Passes the child HWND to libmpv through `wid`, retaining the existing `vo=gpu`, muted audio, and looping configuration.

Build and run from Git Bash on Windows x64:

```bash
export WUST_LIBMPV_PATH="C:/path/to/libmpv-2.dll"
export PATH="$(dirname "$WUST_LIBMPV_PATH"):$PATH"

cargo check --manifest-path experiments/libmpv-poc/Cargo.toml --features native-window --bin wust-libmpv-native-window

cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release --features native-window --bin wust-libmpv-native-window -- \
  "C:/path/to/sample.mp4" --desktop --runtime-seconds 120
```

In desktop mode the video is intended to appear on the desktop layer behind the icons. Let the runtime limit expire for the normal shutdown path. The process prints whether the WorkerW host was activated; inspect the desktop visually while it runs.

**Important limitations and safety notes:**

- This is an experiment, not a supported Windows API integration. The `0x052C` message and WorkerW sibling layout are undocumented Explorer behavior and may change between Windows builds or shell configurations.
- The first implementation covers only the primary display. Multi-monitor geometry, DPI changes, Explorer restart/recovery, lock/unlock, and sleep/resume are not implemented.
- Do not run this as an elevated process unless necessary; keep it in the same interactive user session as Explorer.
- The maintainer has confirmed that desktop host mode visibly renders looping H.264 behind desktop icons on the primary virtual desktop and exits cleanly at the configured runtime limit. This is only an initial visual smoke test, not full acceptance.
- Switching to another Windows virtual desktop makes the wallpaper presentation disappear. Cross-virtual-desktop behavior is not implemented; separately verify whether the PoC process and libmpv playback continue while the host is hidden.
- Multi-monitor geometry, DPI changes, Explorer restart/recovery, lock/unlock, sleep/resume, and virtual-desktop switching remain open validation items.
- The previous standalone top-level window test does not count as WorkerW validation.
- Do not assume the documented `IVirtualDesktopManager` APIs can pin a WorkerW child window to all virtual desktops: `MoveWindowToDesktop` is documented for top-level windows. Avoid undocumented internal virtual-desktop interfaces until their necessity and compatibility risk are reviewed.
