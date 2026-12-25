# Testing guide

> **Scope note:** The checklist below is the historical/manual acceptance suite for the static v0.2 UI and wallpaper workflow. It is not a complete test plan for the current v0.3 library or experimental v0.4 live runtime. Use [live-video-virtual-desktop-testing.md](live-video-virtual-desktop-testing.md) for animated playback and desktop-switch validation, and the versioned roadmaps for remaining acceptance gates.

This document defines the manual acceptance checks originally prepared for Wust v0.2. Automated CI is necessary, but it does not replace testing the application on a real Windows desktop.

## Test environment

Record before testing:

- Wust commit:
- Windows edition and version:
- Architecture:
- Rust toolchain:
- Test date:
- Tester:

From the repository root, run:

    cargo test --workspace
    cargo run -p wust-app

Applying a wallpaper is Windows-only. Perform the application checks on Windows 10 or later.

## v0.2 acceptance checklist

Mark each item only after observing the result. Add notes and reproduction steps for failures.

### A. Startup and layout

- [ ] Application starts without panic.
- [ ] Header identifies Wust and the current UI milestone.
- [ ] Control sidebar, preview area, and status area are visible.
- [ ] Sidebar remains usable when the window is relatively short.
- [ ] Resizing the window does not cause a panic or make essential controls inaccessible.
- [ ] Empty state is understandable before an image is selected.

### B. Image selection and validation

Test each supported format with a valid image:

- [ ] PNG
- [ ] JPEG (.jpg)
- [ ] JPEG (.jpeg)
- [ ] WebP
- [ ] BMP

Also test:

- [ ] Cancelling the file picker leaves the current selection unchanged.
- [ ] Selecting a corrupt image reports an understandable error.
- [ ] Selecting an unsupported file reports an understandable error.
- [ ] Selecting a directory or invalid path does not crash the application.
- [ ] When a valid image is already selected, a subsequent failed selection preserves the previous preview and metadata.
- [ ] Large images can be loaded without an application crash; note load time and memory behavior.

### C. Preview modes

Use landscape and portrait images.

- [ ] Fit displays the complete image without cropping.
- [ ] Fill covers the preview viewport and crops the excess dimension.
- [ ] Actual size displays the image at native pixel dimensions, centered in the viewport.
- [ ] Switching modes does not alter the source file.
- [ ] Switching modes does not clear the selection or metadata.

### D. Image details and status

- [ ] Filename matches the selected file.
- [ ] Width and height match the source image dimensions.
- [ ] Format is reported correctly.
- [ ] File size is plausible and uses readable units.
- [ ] Status text reflects successful selection.
- [ ] Error status is visible and does not hide the previously selected image.

### E. Applying a wallpaper (Windows only)

Use a disposable test image and record the current desktop wallpaper before testing.

- [ ] Apply wallpaper is disabled before an image is selected.
- [ ] Applying a valid selected image changes the Windows desktop wallpaper.
- [ ] The application reports success and the generated cache path.
- [ ] The cached BMP exists under %LOCALAPPDATA%/Wust/wallpaper.bmp.
- [ ] The wallpaper remains applied after closing Wust.
- [ ] Applying a second image updates the desktop wallpaper as expected.
- [ ] A failed apply operation reports an error rather than success.
- [ ] The original source image remains unchanged.

Restore the previous desktop wallpaper after testing if required.

### F. Regression and robustness

- [ ] Closing and reopening the application works.
- [ ] Repeatedly selecting supported images does not crash the application.
- [ ] The application remains responsive while the file picker is opened and dismissed.
- [ ] No unexpected files are created outside the documented Wust cache location.
- [ ] No source image is modified or deleted by the v0.2 workflow.

## Result record

| Area | Result (Pass / Fail / Not tested) | Notes |
|---|---|---|
| Startup and layout | | |
| Image selection and validation | | |
| Preview modes | | |
| Image details and status | | |
| Applying wallpaper | | |
| Regression and robustness | | |

## Exit criteria

Manual acceptance is complete when all applicable checks pass on a supported Windows environment, failures have been resolved or explicitly accepted, and the result record identifies the tested commit and environment.

A skipped or untested item must remain visible as such; do not report it as passed.


## v0.3 library and wallpaper placement checks

These checks supplement the v0.2 UI checks. Run automated tests with `cargo test --workspace` and perform the Windows-only checks on a real desktop.

### Local library

- [ ] Import one PNG, JPEG, WebP, and BMP image.
- [ ] Import several files in one operation.
- [ ] Importing copies the files into `%LOCALAPPDATA%/Wust/library/`; source files remain byte-for-byte unchanged.
- [ ] Re-importing identical content under another filename is reported as a duplicate.
- [ ] Corrupt and unsupported files report per-file failures without cancelling valid imports.
- [ ] The gallery survives closing and reopening Wust.
- [ ] Thumbnails are JPEG files no larger than 480 px on either dimension.
- [ ] Removing a library entry requires confirmation and deletes only the Wust-managed copy and thumbnail.
- [ ] The original imported file remains present and unchanged after removal.
- [ ] A missing or damaged managed file produces a visible error and does not crash Wust.

### Wallpaper placement

Use both a landscape image and a portrait image, ideally with an obvious subject near one edge.

- [ ] Fill covers the preview monitor and crops the excess area.
- [ ] Fit shows the entire image with black margins where necessary.
- [ ] Stretch fills the monitor but may visibly distort the image.
- [ ] Center preserves the source pixel dimensions and centers the image.
- [ ] Fill focal point can be changed using horizontal and vertical sliders.
- [ ] Dragging inside the dashed crop viewport repositions the selected region; the focal sliders provide fine adjustment.
- [ ] The preview monitor aspect ratio matches the primary Windows display.
- [ ] The applied wallpaper matches the preview placement and focal point.
- [ ] Placement and focal point are restored when the same library image is selected after restarting Wust.
- [ ] The rendered BMP has the primary display dimensions.
- [ ] The original source and library image remain unchanged after applying.

### Current limitations to record

- The initial placement renderer targets the primary display; independent per-monitor placement is not implemented.
- Fit and Center use a black background for unused desktop area.
- Placement/focal settings are saved per library entry when the user saves placement or applies that wallpaper.
- Automated CI does not replace real Windows acceptance testing.


## v0.3 crop viewport and responsiveness checks

Use landscape and portrait images with recognizable subjects near different edges.

- [ ] The Fill crop viewport uses the primary display aspect ratio.
- [ ] The area outside the dashed crop frame is visibly dimmed.
- [ ] Dragging the crop frame changes its position rather than moving only a point marker.
- [ ] At crop zoom above 1.0, the frame can be moved horizontally and vertically while remaining inside the image.
- [ ] Increasing crop zoom makes the selected region smaller without changing its aspect ratio.
- [ ] Returning crop zoom to 1.0 restores the maximum Fill crop region.
- [ ] Saving/applying a library wallpaper persists focal position and crop zoom.
- [ ] The final desktop wallpaper shows the same selected region as the preview.
- [ ] Selecting a different library item restores that item's own crop zoom and focal position.

## Performance capture

Do not mark performance optimized based only on code inspection. Record actual Windows measurements.

- [ ] Run scripts/benchmark-thumbnails.ps1 and retain the appended log.
- [ ] Confirm the benchmark reports all 32 fixtures and bounded output dimensions.
- [ ] Open a large library and verify thumbnail decoding does not freeze navigation or scrolling.
- [ ] Capture a 120-second CPU/memory CSV with scripts/profile-windows.ps1.
- [ ] Record machine CPU/RAM, Windows version, Rust version, build profile, library item count, and image dimensions.
- [ ] Repeat selection and Apply enough times to check that Private Bytes stabilizes.
- [ ] Compare cold-start and warm-cache runs separately.
- [ ] Note any visible stalls during import; import remains synchronous until separately optimized.


## Virtual desktop adapter (Windows 11)

The root production workspace now contains a Windows-only adapter for virtual desktop enumeration/notifications and a primary-display WorkerW child-window host. This is infrastructure testing, not live-wallpaper acceptance.

- [ ] Record exact Windows edition, display version, OS build, architecture, and Rust toolchain.
- [ ] Enumerate all current virtual desktops and confirm each has a unique stable GUID string.
- [ ] Query the current desktop and confirm it matches the shell's active desktop.
- [ ] Subscribe to desktop events and receive a switch event after manually switching desktops.
- [ ] Create and remove a virtual desktop; confirm corresponding events arrive.
- [ ] Rename and reorder desktops; confirm GUID identity remains unchanged while indices/names may change.
- [ ] Drop the listener and confirm the application exits without a stuck notification thread.
- [ ] Confirm API failures on unsupported Windows builds are reported without affecting static wallpaper features.

Maintainer test target: Windows 11 26H2, OS build 26300.10251. This build is above the minimum build documented by winvd 0.0.49, but runtime compatibility has not yet been confirmed.

## Live wallpaper virtual desktop acceptance (not yet implemented)

These checks must remain unchecked until production WorkerW hosting and a production media backend exist.

### Global mode

- [ ] One selected media source is visible behind desktop icons on every virtual desktop.
- [ ] Desktop icons remain interactive and normal application windows remain above the wallpaper.
- [ ] Switching desktops does not reset playback position unexpectedly.
- [ ] Repeated switching does not create duplicate players or orphan HWNDs.

### Per-desktop mode

- [ ] Each desktop can be assigned a different media source.
- [ ] Switching desktops displays the media assigned to the destination desktop.
- [ ] Desktop creation, deletion, rename, and reorder preserve correct GUID-keyed assignments.
- [ ] Playback position follows the documented per-desktop pause/resume policy.

### Recovery and resource lifecycle

- [ ] Explorer restart restores desktop hosting.
- [ ] Lock/unlock, sleep/resume, resolution changes, and multi-monitor changes recover correctly.
- [ ] App shutdown joins all desktop-event, host, and media workers.
- [ ] Player/window/handle/memory use remains bounded during multi-hour playback.


## Production WorkerW host smoke test (not yet runtime-verified)

- [ ] Start WorkerWHost::spawn_primary_display on Windows 11 and confirm startup returns a valid HWND.
- [ ] Confirm the child surface is behind desktop icons and does not block icon interaction.
- [ ] Change primary display resolution and confirm the host resizes.
- [ ] Drop WorkerWHost and confirm its window/message thread exits without hanging.
- [ ] Restart Explorer and confirm the host reports invalidity rather than dereferencing a stale HWND; automatic recovery is a later acceptance gate.

The isolated PoC demonstrated the visual WorkerW placement. The new root-workspace WorkerWHost has not yet been manually validated on the maintainer's Windows 11 26H2 build 26300.10251. Run the production smoke example from the repository root with `cargo run -p wust-platform-windows --example workerw-host-smoke`; press Enter to close the host.


## Production virtual desktop host router (Windows only; runtime validation pending)

Run the production smoke harness from the repository root:

    cargo run -p wust-platform-windows --example virtual-desktop-router-smoke

The harness starts the router with a placeholder Global media ID, prints the initial desktop/host route, polls desktop events for 60 seconds, prints route changes, and then shuts down. It does not start a media player or render visible wallpaper frames.

- [ ] Start the router with Global mode and a valid global media ID; confirm the initial route includes the active desktop GUID, media ID, generation, and a valid HWND.
- [ ] Switch virtual desktops manually; confirm poll() emits exactly one route update for the destination GUID and advances the generation.
- [ ] In Global mode, confirm the media ID remains identical across desktop switches while the host HWND is refreshed.
- [ ] In Per-desktop mode, assign distinct media IDs to two desktop GUIDs; confirm the route update resolves the destination's media ID.
- [ ] Switch to an unassigned desktop; confirm the route has no media ID and no host HWND.
- [ ] Update settings while running; confirm media/mode changes emit a SettingsChanged update and unchanged settings do not.
- [ ] Force WorkerW discovery failure; confirm the old route/host remains owned and an error is returned for retry.
- [ ] Drop the router; confirm the event listener and active host threads terminate.
- [ ] Confirm icons remain interactive and normal application windows remain above the host on every tested desktop.
- [ ] Repeat switching and record orphan HWNDs, process/thread/handle counts, and host recreation failures.

The router smoke harness intentionally tests routing only and does not start a player. Separately, the app-level LiveWallpaperRuntime currently consumes Global-mode route updates, stops/joins the previous libmpv session, and starts a new one against the destination HWND while restoring the last observed position and paused state. This is experimental and still requires visible Windows acceptance. Per-desktop playback selection, pause/resume policy, and position restoration are not wired into the app UI/runtime.
