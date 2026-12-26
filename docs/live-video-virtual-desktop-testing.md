# Live video wallpaper: virtual desktop validation

This guide validates the Windows video presentation lifecycle after connecting
`LiveWallpaperRuntime` to `VirtualDesktopHostRouter`.

## Current implementation scope

- The Wallpaper workspace selects an animated entry from the shared Library and routes it in **Global** mode.
- Each active virtual desktop receives a fresh WorkerW child HWND.
- The runtime captures the old libmpv playback position and starts a new libmpv
  session against the destination HWND while retaining the old player/host. Once
  the destination reports `PlaybackRestarted`, it stops the retired worker and
  releases its HWND owner.
- Once the new session reports `FileLoaded`, the runtime restores the playback
  position and paused/playing state.
- Per-desktop media selection is not yet exposed by the app UI. The core settings
  and router support per-desktop assignments, but this runtime path currently
  configures Global mode.

## Automated checks

Run from the repository root:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

The Windows CI job additionally runs `cargo check --workspace --all-targets` and
`cargo test --workspace` on a Windows runner.

## Manual Windows 11 validation

Use a local MP4 with a visible moving subject and a duration long enough to
observe playback continuity. Ensure the configured libmpv runtime and all of
its dependent DLLs are available.

1. Start Wust, import an MP4 into Library, select it, and apply live wallpaper from the shared Wallpaper workspace.
2. Confirm the video is visible and moving on the first virtual desktop.
3. Switch to a second virtual desktop. Confirm the video reappears and continues
   near the previous playback position.
4. Switch back to the first desktop and repeat the observation.
5. Pause playback, switch desktops, and confirm the video remains paused at the
   restored position. Resume and confirm motion continues.
6. Change Fill/Fit/Stretch/Center, crop zoom, and focal X/Y; apply again and
   verify the video framing follows the shared placement settings. Record source
   aspect ratio and any clipping/letterboxing behavior.
7. Restart Windows Explorer from Task Manager while playback is active. Confirm
   Wust detects the invalidated WorkerW host, creates a replacement, and resumes
   the same media without requiring the user to press Apply.
8. Repeat several rapid desktop switches. Confirm there are no stale surfaces,
   frozen frames, crashes, or accumulating Wust WorkerW windows. Record any brief
   reveal of the native Windows wallpaper; this remains a known limitation until
   an in-host poster surface is implemented.
9. Replace the selected video while playback is active, then switch desktops.
   Confirm the newly selected file is retained.
10. Stop playback and close Wust. Confirm the worker exits and no Wust-owned
    WorkerW child remains. Stop terminates the live runtime; use Apply to start
    playback again. Resume is available only while a runtime is active.

## Transition timing and playback-position handoff regression

After a desktop switch, the Wallpaper page reports teardown, player-spawn, and
first-frame timings. The local log also records the route reason, desktop GUID,
generation, and destination HWND. Record these values for repeated switches; they
help locate whether the delay is dominated by player shutdown, libmpv startup, or
media readiness. They are diagnostic measurements, not a performance pass/fail
budget.



The runtime uses request-correlated position snapshots when moving between desktop hosts. During manual switching, verify that the destination session resumes near the position observed immediately before the switch, rather than an older queued notification. Repeat switches while playback is active and while paused.

## Simulating libmpv initialization failure

To verify that a missing runtime DLL is reported without replacing the native
Windows wallpaper, launch Wust from PowerShell with a deliberately invalid
`WUST_LIBMPV_PATH`:

```powershell
$env:WUST_LIBMPV_PATH = Join-Path $env:TEMP "wust-test-missing\libmpv-2.dll"
cargo run -p wust-app
```

Import/select a video and press Apply. Expected behavior: the live status reports
a libmpv initialization error, the runtime shuts down cleanly, and the existing
Windows wallpaper remains unchanged. Close Wust and clear the temporary override:

```powershell
Remove-Item Env:WUST_LIBMPV_PATH
```

This tests a missing DLL. A separate packaging test is still needed for a present
libmpv DLL with a missing transitive dependency.

## Evidence to record

For each run, record:

- Windows build and display configuration.
- Video container, codec, resolution, and duration.
- Whether the video was Playing or Paused before each switch.
- Approximate playback position before and after switching.
- Any libmpv error shown in the Wust status area.
- Whether repeated switching leaves orphan windows or worker processes.

A passing CI run proves compilation, formatting, and automated tests only. The
visual presentation and Explorer/WorkerW behavior still require this manual
Windows validation; do not mark the feature fully validated until it passes.
