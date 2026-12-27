# Wust documentation index

This page is the canonical map for contributors and coding agents. Read it after the repository README and before making architectural changes.

## Source of truth

1. Current source code and automated tests define implemented behavior.
2. `AGENTS.md` is the concise operational handoff for coding agents.
3. `architecture.md` describes the current workspace, ownership boundaries, and runtime flows.
4. `virtual-desktop-architecture.md` defines the intended Global/Per-desktop behavior and platform constraints.
5. Versioned roadmaps and decision records define milestone scope and acceptance gates.

When documents disagree, prefer source/tests for implementation facts. Do not treat an implementation fact as proof of Windows runtime acceptance. Historical audit/specification documents must remain clearly labelled as snapshots.

## Product and milestone documents

| Document | Purpose | Status |
|---|---|---|
| [roadmap-v0.3.md](roadmap-v0.3.md) | Static wallpaper library, import, placement, and management | Implementation baseline delivered; Windows acceptance follow-up remains |
| [roadmap-v0.4.md](roadmap-v0.4.md) | GIF/video playback, desktop hosting, lifecycle, packaging, and profiling | Experimental implementation integrated; Windows and legal acceptance remain open |
| [release-readiness-v0.2.md](release-readiness-v0.2.md) | Historical v0.2 release audit | Historical snapshot; not current CI status |
| [technical-spec.md](technical-spec.md) | Original MVP 0.1 requirements | Historical snapshot |

## Architecture and technical design

| Document | Purpose | Status |
|---|---|---|
| [architecture.md](architecture.md) | Current crates, dependencies, static workflow, live runtime, and limitations | Current |
| [linux-static-wallpaper.md](linux-static-wallpaper.md) | Linux multi-session static wallpaper design, `--restore` flow, installer, and release roadmap | Implemented on branch; Hyprland (`uwsm`) and KDE Plasma 6 Wayland live-tested; other sessions/Windows pending |
| [virtual-desktop-architecture.md](virtual-desktop-architecture.md) | Global/Per-desktop semantics, stable IDs, adapter, persistence, host strategy, acceptance | Current feature contract; end-to-end validation pending |
| [multimedia-engine.md](multimedia-engine.md) | libmpv worker, commands/events, runtime discovery, and integration boundaries | Worker and app integration exist; runtime/packaging acceptance pending |
| [rendering-runtime-lifecycle-v0.4.md](rendering-runtime-lifecycle-v0.4.md) | eframe/libmpv presentation decision, lifecycle, LGPL audit, and first live slice | Decision record; Windows acceptance open |
| [reverse-engineering.md](reverse-engineering.md) | Evidence and hypotheses from static inspection of DesktopHut | Research notes; not implementation source |

## Development and verification

| Document | Purpose |
|---|---|
| [development.md](development.md) | Requirements, environment configuration, workspace commands, smoke tests |
| [testing.md](testing.md) | Automated and manual acceptance checklists |
| [live-video-virtual-desktop-testing.md](live-video-virtual-desktop-testing.md) | Windows manual validation of live playback and desktop switching |
| [../CONTRIBUTING.md](../CONTRIBUTING.md) | Contribution rules |
| [../AGENTS.md](../AGENTS.md) | Required first read for coding agents |

## Multimedia experiments

| Document | Purpose | Status |
|---|---|---|
| [multimedia-poc.md](multimedia-poc.md) | Isolated runtime/presentation experiments and evidence | Experiment plan and historical evidence |
| [../experiments/libmpv-poc/README.md](../experiments/libmpv-poc/README.md) | Exact build/run commands and observed Phase A/B/C results | Isolated PoC; excluded from root workspace |
| [../scripts/setup-libmpv.ps1](../scripts/setup-libmpv.ps1) | Validate a locally supplied Windows x86_64 libmpv runtime | Development utility |
| [../scripts/test-libmpv-poc.ps1](../scripts/test-libmpv-poc.ps1) | PowerShell PoC runner | Experiment utility |
| [../scripts/test-libmpv-poc.sh](../scripts/test-libmpv-poc.sh) | Git Bash PoC runner | Experiment utility |

## Performance evidence

- [performance/profiling.md](performance/profiling.md) — repeatable benchmark and CPU/memory capture instructions.
- [performance/profile-analysis-20261225.md](performance/profile-analysis-20261225.md) — preliminary capture interpretation; not a release performance claim.
- [performance/thumbnail-benchmark.log](performance/thumbnail-benchmark.log) — append-only benchmark output.
- Raw CSV and metadata files under `performance/` are evidence artifacts. Preserve originals; add new timestamped captures rather than rewriting old measurements.

## Documentation maintenance rules

- Update this index when adding, renaming, or retiring a document.
- Use explicit status words: implemented, compiled, runtime-tested, profiled, planned, or historical. These states are not interchangeable.
- Never report Windows-only behavior as validated from Linux CI alone.
- Do not describe the isolated PoC as production functionality; the production workspace now has its own media worker and app integration.
- Keep user-facing capability claims in the root README synchronized with the current code and acceptance evidence.
