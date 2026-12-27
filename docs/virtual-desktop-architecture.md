# Virtual desktop architecture and implementation contract

**Status:** Product behavior approved. Core policy types, independent atomic settings persistence, a Windows virtual-desktop discovery/event adapter, a primary-display WorkerW child-window host, and an event-driven host router are implemented. The app-level LiveWallpaperRuntime starts the router in Global mode and consumes route updates to recreate the libmpv player against the new host HWND. This is experimental integration: visible playback across desktops, Explorer recovery, and complete runtime behavior remain unverified.
**Scope:** Windows virtual desktops, live wallpaper hosting, media assignment, and the boundary between the UI, platform adapter, and future media engine.

This document is the implementation contract for coding agents. It deliberately distinguishes observed PoC behavior, public Windows APIs, internal Windows APIs, and production acceptance. Do not mark either mode implemented until its end-to-end Windows acceptance tests pass.

## Product behavior

Wust must offer two selectable modes:

1. **Global live wallpaper** — one selected media source is presented on every Windows Virtual Desktop. The media assignment is global. The initial policy should keep playback position continuous across desktop switches; if the hosting strategy requires a restart, document that as a temporary limitation rather than silently changing semantics.
2. **Per-desktop live wallpaper** — each Windows Virtual Desktop has its own media assignment. Switching desktops activates the assignment associated with the destination desktop. Each desktop's playback position policy must be explicit; the initial design is pause inactive sessions and resume the selected desktop's session, unless profiling demonstrates that keeping all sessions alive is safe.

The UI must let the user switch modes. Changing modes must not delete media or silently discard per-desktop assignments. When switching from Per-desktop to Global, retain the per-desktop map as dormant configuration. When switching back, restore it.

## Current implementation facts

### Production workspace

- `wust-app`: eframe/egui UI, navigation, worker orchestration, and persisted UI preferences.
- `wust-core`: platform-independent image validation, metadata, placement, focal point, static wallpaper rendering, and LiveWallpaperMode / VirtualDesktopSettings policy types.
- `wust-storage`: imported image library, manifest, thumbnails, favorites, placement metadata, and separate virtual-desktops.json settings persistence with atomic writes.
- `wust-platform-windows`: static wallpaper application plus a Windows-only winvd adapter for desktop enumeration, current desktop lookup, and typed desktop events.
- The production workspace contains wust-media, a worker-owned libmpv playback scaffold, and a LiveWallpaperRuntime in wust-app. The router owns the desktop event listener and WorkerW host, emits route snapshots (desktop GUID, mode, media ID, HWND, generation), and recreates the host after desktop switches. The app consumes those snapshots, stops/joins the previous player, releases retired hosts, and starts a new player against the new HWND. This does not prove that the new surface is visible on the destination desktop.
- The production app uses a shared Wallpaper workspace with contextual Apply/Pause/Resume/Stop controls for animated media. The runtime currently configures Global mode. Per-desktop assignment policy and persistence exist, but assignment editing is not exposed in the UI.

### Isolated experiment

`experiments/libmpv-poc` contains a standalone libmpv CLI/native-window experiment. Its `--desktop` mode discovers a WorkerW host and creates a child HWND. The maintainer confirmed visible looping H.264 playback behind desktop icons on the primary virtual desktop. On switching to another Windows virtual desktop, the wallpaper presentation disappears. This proves one WorkerW presentation path in one environment; it does not prove virtual desktop enumeration, pinning, event handling, recovery, or production lifecycle.

Do not describe the isolated experiment as production functionality. The production workspace already contains the wust-media crate; do not redistribute its locally supplied libmpv runtime until the exact binary, dependencies, source provenance, and license obligations have been audited.

## Windows API constraints

### Public API

Microsoft's documented `IVirtualDesktopManager` supports:

- `GetWindowDesktopId` for a top-level HWND.
- `IsWindowOnCurrentVirtualDesktop` for a top-level HWND.
- `MoveWindowToDesktop` to move a top-level HWND to a specified desktop.

This public interface does not provide a complete desktop enumeration/current-desktop notification API, and it is not a general-purpose pin-to-all-desktops interface. Do not call `MoveWindowToDesktop` on a WorkerW child HWND and assume that it will become visible on all desktops.

### Internal API candidate

The Rust crate winvd 0.0.49 (MIT) is now used by the Windows platform adapter for enumeration, current desktop lookup, and notifications. Its documentation states a minimum Windows 11 build of 26100.2605. These features rely on internal Windows virtual desktop interfaces; compatibility with the maintainer's 26H2 build 26300.10251 is not runtime-verified. Wust does not currently call its pinning or desktop-switch operations.

Before adopting it in production:

- Inspect and pin an exact crate version; audit its source, license, transitive dependencies, and supported Windows build assumptions.
- Hide it behind a narrow `wust-platform-windows` adapter. Do not let `winvd` types leak into `wust-core`, storage manifests, or UI state.
- Treat all internal COM calls as fallible. Validate HRESULTs, COM apartment/thread requirements, callback lifetime, and shutdown behavior.
- Record the Windows edition, build number, architecture, crate version, and test outcome.
- Fail gracefully when the internal API is unavailable. Static wallpaper and the rest of Wust must continue to work.
- Never switch desktops programmatically on the user's behalf.

## Intended production boundaries

```text
apps/wust-app
  - settings UI: Global | Per-desktop
  - media library selection and per-desktop assignment editor
  - sends commands; receives typed status/events
  |
  +-- wust-core
  |     - platform-independent mode and assignment policy
  |     - stable desktop identity representation
  |
  +-- wust-storage
  |     - persist selected mode
  |     - persist desktop GUID -> media/library entry assignment
  |     - schema migration and validation
  |
  +-- wust-platform-windows
  |     - WorkerW discovery and host lifecycle
  |     - virtual desktop adapter and event subscription
  |     - Global pin/re-host strategy
  |     - Per-desktop active-host routing
  |
  +-- future wust-media
        - worker-owned libmpv session(s)
        - typed commands/events
        - pause/resume/seek/mute/loop and deterministic teardown
```

Dependency direction remains one-way: core must not depend on Windows APIs, egui, storage, or libmpv. The platform crate owns HWNDs, Explorer/WorkerW interaction, virtual desktop COM, and monitor geometry. The media crate owns decoder/player lifecycle and must not know about WorkerW or desktop GUIDs. The UI coordinates policy but must not own raw decoder threads or HWND lifetimes.

## Mode semantics and host strategy

### Global mode

The target behavior is one media assignment visible on every virtual desktop. The implementation must decide and prove one of these strategies:

- Pin an eligible top-level host view to all desktops and integrate it with the desktop layer without covering icons or application windows; or
- Re-host the active presentation into the currently active desktop's WorkerW surface on every desktop-change notification.

Do not assume pinning a child WorkerW HWND works. A pinned top-level window that covers icons is not an acceptable wallpaper implementation. The chosen strategy must be visually verified behind icons, with normal windows remaining above it.

### Per-desktop mode

Use stable desktop GUIDs, never desktop indices, as persisted assignment keys. Desktop indices can change when the user reorders desktops. On desktop-created, desktop-destroyed, desktop-renamed, and desktop-changed events:

- Refresh the current desktop inventory.
- Add a default/unassigned entry for a newly created desktop.
- On destruction, remove the destroyed desktop's assignment only after applying a documented fallback/cleanup policy.
- On switch, resolve the destination desktop GUID and route the correct media assignment to the active WorkerW host.
- Avoid spawning an unbounded player/window per desktop. Define a bounded session policy and release resources deterministically.
- If the desktop event stream disconnects or COM initialization fails, report a recoverable status and keep static wallpaper behavior intact.

### Shared host and playback policy

Keep desktop routing separate from playback state. A desktop switch must not accidentally destroy the libmpv session simply because a host HWND became hidden. Define whether a session is shared, paused, or retained per desktop, and test it. Reparenting/recreating an HWND must be ordered safely relative to libmpv detach/reattach and session shutdown.

## Persistence contract

Persist a versioned configuration object, conceptually:

```json
{
  "schema_version": 1,
  "mode": "global",
  "global_media_id": "library-entry-id",
  "desktop_assignments": {
    "desktop-guid": {
      "media_id": "library-entry-id",
      "playback_position_ms": 0
    }
  }
}
```

This conceptual shape is represented by wust_core::VirtualDesktopSettings and persisted separately in virtual-desktops.json (schema version 1). The library manifest schema remains unchanged. Desktop GUIDs are opaque identifiers; do not persist display names or numeric indices as identity. Missing/deleted library entries must resolve to an unassigned state with a recoverable UI message, never crash or delete user media.

## Implementation sequence

1. **Platform adapter spike:** implemented in the root workspace using winvd 0.0.49 behind a private Windows-only adapter. Windows compile/runtime validation, event delivery, and orderly listener shutdown remain to be recorded.
2. **Host routing:** implemented as an initial production controller: subscribe to desktop events, re-query the active desktop, resolve the media assignment, and recreate the WorkerW child host on switches. Remaining: visually validate the root router on Windows, confirm the destination host is behind icons, and add Explorer/display recovery.
3. **Global mode:** prove pinning or active-host rehosting across at least two virtual desktops. Verify identical media and the agreed playback-position policy.
4. **Per-desktop mode:** persist GUID-keyed assignments, create/switch/destroy assignments, handle desktop reorder and deletion, and verify each desktop's media.
5. **Media lifecycle:** harden the existing worker-owned player with explicit state transitions, reliable position snapshots, repeated load/stop/shutdown tests, and Windows failure-path validation. Complete LGPL runtime verification before redistribution.
6. **UI and migration:** expose mode and assignment controls, migrate settings safely, and preserve old static wallpaper behavior.
7. **Hardening:** Explorer restart, monitor changes, DPI/resolution changes, lock/unlock, sleep/resume, app exit, media replacement, missing media, event-thread failure, and long-run resource tests.

## Acceptance criteria

### Global

- [ ] Same selected media appears behind icons on every virtual desktop.
- [ ] Normal application windows remain above wallpaper; desktop icons remain interactive.
- [ ] Switching desktops does not unexpectedly restart playback or reset position unless the documented policy says so.
- [ ] No duplicate player/session or orphan HWND is left after repeated switching.
- [ ] Explorer restart/recovery restores the host without requiring user relaunch.

### Per-desktop

- [ ] Each desktop can be assigned a different media source.
- [ ] Switching desktops shows the matching source and follows the documented pause/resume/position policy.
- [ ] Desktop creation, deletion, rename, and reorder do not corrupt assignments.
- [ ] Missing media and stale desktop GUIDs are handled safely.
- [ ] Player/window count and memory use remain bounded.

### Cross-cutting

- [ ] Unsupported Windows builds fail gracefully and preserve static wallpaper support.
- [ ] All HWND/COM/player lifetimes have deterministic cleanup.
- [ ] Multi-monitor geometry and per-monitor routing are tested independently.
- [ ] Windows CI compiles the production workspace; manual Windows tests cover behavior that CI cannot observe.
- [ ] GPL/LGPL runtime choice, notices, binary hashes, and packaging obligations are recorded before distribution.
- [ ] Documentation distinguishes implemented, runtime-tested, profiled, and planned behavior.

## References

- [Microsoft: IVirtualDesktopManager](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nn-shobjidl_core-ivirtualdesktopmanager)
- [Microsoft: MoveWindowToDesktop](https://learn.microsoft.com/windows/win32/api/shobjidl_core/nf-shobjidl_core-ivirtualdesktopmanager-movewindowtodesktop)
- [Raymond Chen: Virtual desktops are an end-user window management feature, not a programmatic one](https://devblogs.microsoft.com/oldnewthing/20201123-00/?p=104476)
- [winvd crate documentation](https://docs.rs/winvd/latest/winvd/)


## Implemented root-workspace contracts

- wust-core/src/virtual_desktop.rs: LiveWallpaperMode::{Global, PerDesktop}, stable-ID assignment map, optional global media ID, and last-known per-desktop playback position. Unit tests cover both resolution policies, mode switching without losing dormant assignments, blank IDs, and JSON round trips.
- wust-storage: LibraryStore::load_virtual_desktop_settings and save_virtual_desktop_settings. Settings are written to virtual-desktops.json independently from manifest.json; writes use a temporary sibling file and atomic replacement. Unknown schema versions are rejected.
- wust-platform-windows: enumerate_virtual_desktops, current_virtual_desktop, and listen_virtual_desktop_events. GUIDs are normalized to lowercase hyphenated strings. The listener owns and joins its native and mapping threads on drop.

These APIs are infrastructure used by the experimental app runtime, not a completed live-wallpaper feature. The UI starts the router indirectly through LiveWallpaperRuntime, and the runtime consumes route updates to recreate the libmpv player. The implementation still requires Windows visual acceptance; CI compilation and route snapshots do not prove cross-desktop visibility. The router also does not currently monitor HWND validity or reconnect its event listener after Explorer restarts.
