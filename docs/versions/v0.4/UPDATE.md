# v0.4 — Animated wallpaper integration

**Milestone:** Experimental animated wallpapers and virtual-desktop hosting  
**Record type:** Implementation and acceptance status report  
**Status:** Integrated experimentally; not release-ready

## Delivered implementation

- Added the `wust-media` crate, which dynamically loads libmpv and owns player state, commands, event polling, and teardown on a dedicated worker thread.
- Added typed playback commands and events, including explicit position-query correlation and shutdown completion.
- Added a Windows WorkerW child-window host with its own message-pump thread.
- Added the Windows virtual-desktop event adapter and `VirtualDesktopHostRouter`.
- Connected the router and media worker through the app-level `LiveWallpaperRuntime`.
- Unified still images, GIFs, and video imports under the managed Library and Wallpaper workspace.
- Added Global-mode desktop route handoff, player recreation, and playback-position/state restoration.
- Added local session logging and Windows live-wallpaper diagnostics.

## Known limitations and open acceptance gates

- The app currently configures Global mode; Per-desktop assignment editing is not exposed in the UI.
- WorkerW relies on undocumented Explorer behavior and does not guarantee that a surface remains visible across virtual desktops.
- Destination visibility, repeated switching, Explorer recovery, multi-monitor/display changes, lock/unlock, suspend/resume, and long-run stability require manual Windows acceptance.
- GIF frame extraction/transparency/timing and broader codec error handling require validation.
- Clean-machine packaging has not been accepted.
- The exact libmpv binary, transitive dependencies, source provenance, build options, hashes, and LGPL obligations must be audited before redistribution. Developer-supplied runtimes must not be treated as approved redistributables.

## Current references

- [Multimedia engine](../../multimedia-engine.md)
- [Virtual-desktop architecture contract](../../virtual-desktop-architecture.md)
- [Windows live-wallpaper validation](../../live-video-virtual-desktop-testing.md)
- [Runtime lifecycle and redistribution gates](../../rendering-runtime-lifecycle-v0.4.md)
- [Isolated libmpv PoC](../../multimedia-poc.md)

This report summarizes implementation facts; it is not a v0.4 release announcement or a claim that all acceptance gates have passed.
