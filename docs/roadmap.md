# Wust roadmap and implementation status

This is the single source of truth for planned product capabilities and their current implementation state. Current technical behavior remains documented in the architecture, development, testing, and multimedia references. Milestone folders are historical summaries, not parallel roadmaps.

## Status vocabulary

- **Implemented:** present in the repository and covered by relevant automated tests where practical.
- **Integrated — acceptance pending:** code is integrated, but required real-platform/runtime validation is incomplete.
- **Partial:** only the underlying model, persistence, or a limited first slice exists; the complete user-facing behavior is not available.
- **Proposed PR:** exists on an open pull request and is not part of the integration branch until merged.
- **Planned:** not implemented in the production workspace.
- **Not committed:** no implementation or accepted design exists yet.

Compilation, unit tests, a manual smoke test, platform runtime acceptance, and release readiness are separate evidence levels. Never promote a feature to "Implemented" or "Release-ready" based only on a successful build.

## Current product baseline

### Static wallpaper and media library

| Capability | Status | Notes |
|---|---|---|
| Static PNG/JPEG/WebP/BMP selection, validation, preview, and apply | Implemented on Windows | Applies to the primary display. |
| Fill/Fit/Stretch/Center placement | Implemented | Includes focal point, non-destructive crop viewport, and zoom. |
| Managed local media library | Implemented | Copies source media; does not move or overwrite originals. |
| SHA-256 duplicate detection | Implemented | Content-based rather than filename-based. |
| Metadata, search, favorites, rescan, safe removal | Implemented | Stored in the versioned JSON manifest. |
| Background preview and thumbnail decoding | Implemented | Bounded workers and caches; profiling remains ongoing. |
| Video poster and library thumbnail extraction | Partial | FFmpeg/FFprobe path is configurable; extraction is best-effort. |
| GIF frame thumbnail extraction | Planned | GIF currently receives a neutral placeholder thumbnail. |
| Application runtime configuration | Implemented | Local paths, storage/cache/log directories, window sizing, playback defaults, and selected UI/performance limits are configurable via `.env`. |

### Animated wallpaper and virtual desktops

| Capability | Status | Notes |
|---|---|---|
| Worker-owned libmpv integration | Integrated — acceptance pending | Dynamic loading, typed commands/events, and deterministic worker join exist. |
| Windows WorkerW presentation host | Integrated — acceptance pending | Uses undocumented Explorer behavior; visible playback must be tested on supported machines. |
| Global virtual-desktop routing | Integrated — acceptance pending | Runtime recreates the player/host during desktop transitions and restores observed position/state. |
| Explorer host recreation | Integrated — acceptance pending | Router checks invalid host handles and retries recreation; event-listener reconnection is not complete. |
| GIF/video playback in the shared Wallpaper workspace | Integrated — acceptance pending | GIF timing/transparency, codec coverage, and long-run behavior still need acceptance. |
| Per-desktop assignment policy and persistence | Partial | Core/storage/router foundations exist; assignment editing and complete UI/runtime semantics are not exposed. |
| Startup poster surface inside WorkerW | Planned | A full-resolution video poster is stored, but it is not yet displayed during player startup. |
| Audio and user-facing playback preferences | Partial | Initial mute/loop defaults are configurable; a complete audio settings UI is not implemented. |

### Desktop management

The two concepts below are independent and must not be conflated:

- **Virtual desktops** are separate workspaces in the operating system. Global/Per-desktop describes which media assignment is active when the user changes virtual desktop.
- **Monitors** are physical displays. Multi-monitor support describes independent display discovery, layout, resolution, DPI, and wallpaper assignment per display.

| Feature | Status | Next work |
|---|---|---|
| Primary-monitor static wallpaper | Implemented | Keep existing behavior regression-tested. |
| Independent wallpaper per monitor | Planned | Add display discovery, stable display identity, per-monitor placement, and hotplug handling. |
| Global/Per-desktop policy types and persistence | Partial | Existing model must be connected to user-facing settings and validated end-to-end. |
| Per-desktop assignment editor | Planned | Select a library entry for each stable desktop GUID; handle deleted/renamed desktops. |
| Playlist | Planned | Define ordered entries, shuffle, duration, transitions, persistence, and manual override behavior. |
| Automatic pause/resume | Planned | Design explicit triggers and user controls (for example, fullscreen apps, battery saver, lock/suspend). Do not silently pause on ambiguous events. |
| Performance profiles | Planned | Define measurable presets (Quality/Balanced/Performance) only after CPU/GPU/memory baselines exist. |

## Visual effects

No visual-effect pipeline is currently implemented in the production workspace. These effects should share a renderer/effect abstraction rather than becoming unrelated one-off branches in the UI.

| Effect | Status | Implementation direction |
|---|---|---|
| Pixelation | Planned | First CPU/GPU effect; define resolution and block-size controls. |
| ASCII conversion | Planned | Start with still-image conversion, then evaluate animated frame throughput. |
| Matrix rain | Planned | Time-based overlay with bounded particle/state updates. |
| GPU shader effects | Planned | Introduce a backend-aware shader pipeline only after renderer selection and resource ownership are explicit. |

Before implementing effects, define a common pipeline contract: source media, effect parameters, render target, frame timing, resize behavior, resource lifetime, and performance limits. Avoid tying effect code directly to egui widgets or libmpv internals.

## Cross-platform support

| Platform | Static wallpaper | Animated wallpaper | Status |
|---|---|---|---|
| Windows | Implemented for primary display | Integrated experimentally through WorkerW/libmpv | Current product platform; live runtime acceptance remains open. |
| Linux X11 | Proposed PR | Not implemented | PR #12 proposes X11 backend; target-specific tests and packaging remain incomplete. |
| Linux Wayland | Proposed PR | Not implemented | PR #12 proposes several desktop/session backends; only part of its claimed matrix has runtime evidence. |
| macOS | Not committed | Not committed | Requires a platform backend design and independent acceptance plan. |

Linux support proposed in PR #12 is not part of the project baseline until the PR is reviewed, CI is successful, unsupported desktop environments fail clearly, and Windows regressions are excluded.

## Release and distribution

| Deliverable | Status | Notes |
|---|---|---|
| User and developer documentation | Implemented | Keep current docs aligned with behavior and retain milestone summaries separately. |
| Windows installer | Planned | No accepted installer in the integration branch yet. |
| Portable build | Planned | Define portable data-path behavior and clean-machine prerequisites. |
| GitHub Releases workflow | Planned | Build and publish only artifacts that passed platform validation. |
| Checksums and release provenance | Planned | Publish hashes, toolchain/build metadata, and third-party notices. |
| Linux installer/release workflow | Proposed PR | PR #12 contains an installer/release proposal; not yet accepted. |
| macOS packaging | Not committed | Depends on macOS backend and runtime decisions. |
| Multimedia runtime redistribution | Blocked on compliance audit | Do not bundle libmpv/FFmpeg components until exact binaries, dependencies, source provenance, notices, and license obligations are established. |

## Delivery sequence

1. **Repository and configuration consistency** — maintain `main` as protected stable/release, `dev` as reviewed integration, centralize runtime configuration, and keep CI/documentation synchronized.
2. **Cross-platform static baseline** — review and validate the Linux proposal, add missing session tests, and prevent regressions to Windows static behavior.
3. **Windows animated-runtime acceptance** — verify WorkerW visibility, desktop switching, Explorer recovery, GIF/video correctness, multi-hour operation, shutdown, and clean runtime loading.
4. **Desktop management** — complete Per-desktop UI and semantics, then multi-monitor discovery/assignment/hotplug behavior; define playlist, pause policy, and performance profiles against measurements.
5. **Rendering/effect foundation** — design a reusable renderer/effect pipeline, then implement Pixelation, ASCII, Matrix rain, and GPU shaders in small independently validated slices.
6. **Distribution and release** — installer, portable layout, release automation, checksums, notices, and clean-machine testing for each supported platform.
7. **macOS** — implement only after the platform boundary and release/acceptance contracts are established by the supported platforms.

This sequence can be adjusted when a dependency or contributor effort changes, but status labels and evidence must remain accurate.

## Branch and contribution policy

- `dev` is the integration/experimentation branch and the normal base for contributor pull requests.
- `main` is the protected stable/release branch. Maintainers promote validated `dev` changes through a reviewed pull request.
- A hotfix may target `main`, but must be brought back to `dev`.
- CI runs for pushes and pull requests targeting both long-lived branches.

## Related technical references

- [Architecture](architecture.md)
- [Development and environment configuration](development.md)
- [Testing and acceptance guide](testing.md)
- [Multimedia engine](multimedia-engine.md)
- [Virtual desktop architecture](virtual-desktop-architecture.md)
- [Live wallpaper validation](live-video-virtual-desktop-testing.md)
- [Performance profiling](performance/profiling.md)
