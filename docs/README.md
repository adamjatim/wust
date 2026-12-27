# Wust documentation

This index separates current technical guidance, the maintained feature roadmap, milestone history, and research evidence.

## Current documentation

These documents describe the current source tree and must be updated when implementation behavior changes.

| Document | Purpose |
|---|---|
| [Roadmap and implementation status](roadmap.md) | Single source of truth for delivered, partial, pending, and planned product features |
| [Architecture](architecture.md) | Workspace responsibilities, dependency direction, and runtime flows |
| [Development](development.md) | Toolchain, .env configuration, build, test, and profiling commands |
| [Testing](testing.md) | Automated checks and manual acceptance scenarios |
| [Multimedia engine](multimedia-engine.md) | libmpv worker, commands/events, and integration boundaries |
| [Virtual-desktop contract](virtual-desktop-architecture.md) | Global/Per-desktop semantics, native host behavior, and constraints |
| [Live-wallpaper validation](live-video-virtual-desktop-testing.md) | Windows runtime acceptance procedure |
| [Runtime lifecycle decisions](rendering-runtime-lifecycle-v0.4.md) | Rendering, lifecycle, and multimedia redistribution decision record |

## Version update reports

Each milestone folder contains one canonical `UPDATE.md`. Reports summarize what changed, implementation status, and outstanding acceptance gates. They are historical snapshots, not substitutes for current technical contracts or the maintained roadmap.

- [v0.4 — Animated wallpaper integration](versions/v0.4/UPDATE.md)
- [v0.3 — Local wallpaper library](versions/v0.3/UPDATE.md)
- [v0.2 — UI refinement](versions/v0.2/UPDATE.md)
- [v0.1 — Initial foundation](versions/v0.1/UPDATE.md)

The previous root-level roadmap/specification filenames are retained as short compatibility pointers. Use [roadmap.md](roadmap.md) for current planned scope and the technical documents above for current implementation behavior.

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
2. Planned capability state belongs in `roadmap.md`; do not create parallel overlapping feature roadmaps.
3. Each milestone has exactly one `versions/v0.x/UPDATE.md` summary.
4. Research, experiments, and measurements must be labelled as such.
5. Do not duplicate current architecture or test instructions in version reports.
6. Distinguish implemented, compiled, runtime-tested, profiled, planned, and release-ready. These states are not interchangeable.
7. A CI pass does not prove Windows desktop visibility or multimedia redistribution compliance.
