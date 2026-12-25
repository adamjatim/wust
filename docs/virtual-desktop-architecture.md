# Virtual desktop architecture and implementation contract

**Status:** Approved product behavior; implementation is not yet present in the production workspace.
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
- `wust-core`: platform-independent image validation, metadata, placement, focal point, and static wallpaper rendering.
- `wust-storage`: imported image library, manifest, thumbnails, favorites, and placement metadata.
- `wust-platform-windows`: currently static wallpaper application through the Windows wallpaper API.
- There is no production `wust-media` crate, no live playback manager, and no production WorkerW host manager.
- The production app does not currently expose a live-wallpaper mode selector or persistent virtual-desktop media assignments.

### Isolated experiment

`experiments/libmpv-poc` contains a standalone libmpv CLI/native-window experiment. Its `--desktop` mode discovers a WorkerW host and creates a child HWND. The maintainer confirmed visible looping H.264 playback behind desktop icons on the primary virtual desktop. On switching to another Windows virtual desktop, the wallpaper presentation disappears. This proves one WorkerW presentation path in one environment; it does not prove virtual desktop enumeration, pinning, event handling, recovery, or production lifecycle.

Do not describe the experiment as production functionality. Keep libmpv out of the production dependency graph until the media-engine and licensing decisions are explicitly completed.

## Windows API constraints

### Public API

Microsoft's documented `IVirtualDesktopManager` supports:

- `GetWindowDesktopId` for a top-level HWND.
- `IsWindowOnCurrentVirtualDesktop` for a top-level HWND.
- `MoveWindowToDesktop` to move a top-level HWND to a specified desktop.

This public interface does not provide a complete desktop enumeration/current-desktop notification API, and it is not a general-purpose pin-to-all-desktops interface. Do not call `MoveWindowToDesktop` on a WorkerW child HWND and assume that it will become visible on all desktops.

### Internal API candidate

The Rust crate `winvd` (MIT, currently documented as 0.0.49) exposes desktop enumeration, current desktop lookup, desktop-change notifications, and window pinning. These features rely on reverse-engineered/internal Windows virtual desktop interfaces. The dependency is a candidate adapter, not a compatibility guarantee.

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

This is a conceptual schema, not a committed manifest format. Use the existing storage migration conventions before adding fields. Desktop GUIDs are opaque identifiers; do not persist display names or numeric indices as identity. Missing/deleted library entries must resolve to an unassigned state with a recoverable UI message, never crash or delete user media.

## Implementation sequence

1. **Platform adapter spike:** evaluate `winvd` behind a private Windows-only adapter; enumerate desktops, get current GUID, subscribe to desktop-change events, and verify orderly listener shutdown.
2. **Host routing:** on desktop change, rediscover/validate the active WorkerW host and safely reparent or recreate the host HWND. Confirm desktop icons remain interactive and application windows remain above wallpaper.
3. **Global mode:** prove pinning or active-host rehosting across at least two virtual desktops. Verify identical media and the agreed playback-position policy.
4. **Per-desktop mode:** persist GUID-keyed assignments, create/switch/destroy assignments, handle desktop reorder and deletion, and verify each desktop's media.
5. **Media lifecycle:** integrate a worker-owned player only after LGPL runtime verification, rendering-path decision, deterministic shutdown, and resource profiling.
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
