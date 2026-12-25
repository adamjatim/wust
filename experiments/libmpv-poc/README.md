# Wust libmpv runtime PoC

This experiment is intentionally outside the production workspace. It dynamically loads the native libmpv shared library and does not add libmpv to the Wust application or link it at build time.

## What it proves

The current harness is **Phase A: runtime/decode smoke test only**. It checks that the selected library can be loaded, creates and initializes an mpv instance, loads a local media file, receives the `file-loaded` event, and shuts down through RAII.

For a safe, deterministic smoke test it sets:

- `config=no` and `terminal=no`;
- `vo=null` and `ao=null` (no visible output);
- `mute=yes`;
- `loop-file=inf`.

This validates libmpv initialization and media loading, not visible rendering, codec completeness, WorkerW hosting, or production playback quality. It deliberately does not claim that GIF/video wallpaper playback is implemented.

## Requirements

- Rust 1.81 or newer (edition 2021).
- Windows x64 for the initial runtime experiment.
- The official mpv **v0.42.0 Windows x86_64 LGPL** package is the initial test target: `libmpv-v0.42.0-x86_64-w64-mingw32-lgpl.zip`. It contains `libmpv-2.dll` plus the import library and headers. Confirm the archive contents and hash when downloading.
- Extract the complete archive outside the repository; keep the DLL and any runtime dependencies together. Do not commit third-party binaries.

The official release page distinguishes GPLv3 and LGPLv3 Windows builds. Use the LGPL x64 asset for this experiment, retain its license notices, and verify the complete dependency stack before redistribution. Dynamic loading does not remove third-party license obligations.

## Build

From the repository root:

```powershell
cargo check --manifest-path experiments/libmpv-poc/Cargo.toml
cargo build --manifest-path experiments/libmpv-poc/Cargo.toml --release
```

## Run

Use the helper script to run one or more local files and record SHA-256 hashes for the selected DLL and each sample:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/test-libmpv-poc.ps1 `
  -LibraryPath "C:\path\to\libmpv-2.dll" `
  -MediaPath "C:\path\to\sample.gif","C:\path\to\sample.mp4" `
  -RuntimeSeconds 15
```

The equivalent direct invocation is:

```powershell
$env:WUST_LIBMPV_PATH = "C:\path\to\libmpv-2.dll"
cargo run --manifest-path experiments/libmpv-poc/Cargo.toml --release -- "C:\path\to\sample.mp4" --runtime-seconds 15
```

Or place the DLL beside the executable. The harness also searches the platform library name through the normal loader search path. Do not put untrusted DLLs in a directory searched by the application.

A successful run prints `PASS` after receiving `file-loaded`. Try both a small GIF and an H.264 MP4. Use media that you are permitted to test and redistribute; do not commit media files unless their license allows it.

## Next gates

1. Record the exact mpv release/tag, selected LGPL asset, SHA-256, API version, and license notices.
2. Run the harness on a clean Windows x64 machine with GIF and H.264 samples.
3. Exercise malformed/unsupported media and repeated process runs.
4. Add a visible-window presentation experiment (native HWND and render API comparison).
5. Only after presentation is validated, begin the separate WorkerW/Progman desktop-hosting PoC.

No DLL, import library, or test media is included in this repository.
