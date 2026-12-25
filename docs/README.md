# Wust documentation index

This page is the canonical map for contributors and coding agents. Read it after the repository README and before making architectural changes. The production workspace now includes a primary-display WorkerW host surface in addition to virtual-desktop policy, persistence, and desktop-event discovery.

## Current source of truth

1. Code and automated tests define what is actually implemented.
2. AGENTS.md is the short operational handoff for agents: current status, crate boundaries, commands, and coding constraints.
3. architecture.md describes the current production workspace and runtime flows.
4. virtual-desktop-architecture.md is the authoritative contract for Global and Per-desktop live wallpaper.
5. Versioned roadmaps define milestone scope and acceptance gates.

If two documents disagree, prefer current code/tests, then this index and the current architecture/feature contract. Treat milestone audit documents and the initial technical specification as historical snapshots.

## Product and milestone documents

| Document | Purpose | Status |
|---|---|---|
| roadmap-v0.3.md | Static wallpaper library, import, placement, and management | Implementation baseline delivered; acceptance follow-up remains |
| roadmap-v0.4.md | GIF/video playback, desktop hosting, lifecycle, packaging, and profiling | In progress; production animated wallpaper is not available |
| release-readiness-v0.2.md | Historical v0.2 release audit | Historical snapshot; not current CI status |

## Architecture and technical design

| Document | Purpose | Status |
|---|---|---|
| architecture.md | Current crates, dependency direction, static wallpaper flow, storage, and worker policy | Current |
| virtual-desktop-architecture.md | Global/Per-desktop semantics, stable IDs, adapter, persistence, host strategy, acceptance | Current authoritative feature contract |
| multimedia-engine.md | wust-media worker/session design and libmpv integration gates | Initial worker scaffold and Live page controls exist; Windows runtime validation pending |
| rendering-runtime-lifecycle-v0.4.md | eframe/libmpv presentation decision, LGPL packaging audit, worker lifecycle, and first live-wallpaper slice | Decision record + worker, smoke harness, and UI integration; Windows validation open |
| technical-spec.md | Original MVP 0.1 goals and constraints | Historical snapshot |
| reverse-engineering.md | Evidence and hypotheses from static inspection of DesktopHut | Research notes; not implementation source |

## Development and verification

| Document | Purpose |
|---|---|
| development.md | Requirements, workspace commands, and current development workflow |
| testing.md | Automated and manual acceptance checklists |
| ../CONTRIBUTING.md | Contribution rules |
| ../AGENTS.md | Required first read for coding agents |

## Multimedia experiments

| Document | Purpose | Status |
|---|---|---|
| multimedia-poc.md | Isolated runtime/presentation experiments and evidence | Experiment plan |
| ../experiments/libmpv-poc/README.md | Exact build/run commands and observed Phase A/B/C results | Historical reproduction reference; excluded from root CI |
| ../scripts/test-libmpv-poc.sh | PoC test automation | Experiment utility |
| ../scripts/test-libmpv-poc.ps1 | PoC test automation |
| ../scripts/setup-libmpv.ps1 | Validate a locally supplied Windows x86_64 libmpv runtime | Experiment utility |

## Performance evidence

- performance/profiling.md — repeatable benchmark and CPU/memory capture instructions.
- performance/profile-analysis-20261225.md — preliminary capture interpretation; not a release performance claim.
- performance/thumbnail-benchmark.log — append-only benchmark output.
- Raw CSV and metadata files under performance/ are evidence artifacts. Preserve originals; add new timestamped captures rather than rewriting old measurements.

## Documentation maintenance rules

- Update this index when adding, renaming, or retiring a document.
- Keep status labels explicit: implemented, compiled, runtime-tested, profiled, planned, or historical. These are not interchangeable.
- Never report a Windows-only behavior as validated from Linux CI alone.
- Do not describe the isolated experiments/ PoC as production functionality. The PoC is retained for historical/manual reproduction and is no longer a root CI gate; CI validates the production workspace.
- Keep user-facing capability claims in the root README synchronized with the code and acceptance evidence.
