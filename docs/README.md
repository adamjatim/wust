# Wust documentation

This index separates current technical guidance from milestone history and research evidence.

## Current documentation

These documents describe the current source tree and must be updated when implementation behavior changes.

| Document | Purpose |
|---|---|
| [Architecture](architecture.md) | Workspace responsibilities, dependency direction, and runtime flows |
| [Linux static wallpaper](linux-static-wallpaper.md) | Linux multi-session static wallpaper design, `--restore` flow, installer, and experimental status |
| [Development](development.md) | Toolchain, environment, build, test, and profiling commands |
| [Testing](testing.md) | Automated checks and manual acceptance scenarios |
| [Multimedia engine](multimedia-engine.md) | libmpv worker, commands/events, and integration boundaries |
| [Virtual-desktop contract](virtual-desktop-architecture.md) | Global/Per-desktop semantics, native host behavior, and constraints |
| [Live-wallpaper validation](live-video-virtual-desktop-testing.md) | Windows runtime acceptance procedure |
| [Runtime lifecycle decisions](rendering-runtime-lifecycle-v0.4.md) | Rendering, lifecycle, and multimedia redistribution decision record |

## Version update reports

Each milestone folder contains one canonical `UPDATE.md`. Reports summarize what changed, implementation status, and outstanding acceptance gates. They are historical snapshots, not substitutes for current technical contracts or formal release notes.

- [v0.4 — Animated wallpaper integration](versions/v0.4/UPDATE.md)
- [v0.3 — Local wallpaper library](versions/v0.3/UPDATE.md)
- [v0.2 — UI refinement](versions/v0.2/UPDATE.md)
- [v0.1 — Initial foundation](versions/v0.1/UPDATE.md)

The previous root-level roadmap/specification filenames are retained as short pointers to the corresponding update report so existing links do not silently break. The detailed runtime lifecycle decision record remains a current technical reference.

## Research and profiling

- [libmpv proof of concept](multimedia-poc.md) — isolated experiments and observed results; not production acceptance.
- [DesktopHut reverse-engineering notes](reverse-engineering.md) — static observations and hypotheses, not implementation source.
- [Performance profiling](performance/profiling.md) — repeatable instructions and raw measurement evidence.

## Repository-level guidance

- [Contributing](../CONTRIBUTING.md)
- [Security policy](../SECURITY.md)
- [Agent handoff](../AGENTS.md)
- [Development logs](../logs/README.md)

## Documentation rules

1. Current implementation facts belong in the current technical documents at the root of `docs/`.
2. Each milestone has exactly one `versions/v0.x/UPDATE.md` summary.
3. Research, experiments, and measurements must be labelled as such.
4. Do not duplicate current architecture or test instructions in version reports.
5. Distinguish implemented, compiled, runtime-tested, profiled, planned, and release-ready. These states are not interchangeable.
6. A CI pass does not prove Windows desktop visibility or multimedia redistribution compliance.
