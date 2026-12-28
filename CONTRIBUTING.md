# Contributing to Wust

Thanks for considering a contribution. Wust is an open-source project in active pre-release development. Keep changes focused and make their verification status clear.

## Before opening a pull request

1. Search existing issues and pull requests to avoid duplicating work.
2. For substantial changes, open an issue first so the design can be discussed before implementation.
3. Read [the architecture guide](docs/architecture.md), [development guide](docs/development.md), and any relevant feature contract under `docs/`.
4. Do not submit proprietary code, assets, reverse-engineered source, or branding from another product. Research notes must remain factual and must not reproduce proprietary implementation.

## Branch and pull-request workflow

- `main` is the only canonical integration branch.
- Create a short-lived branch from the latest `main`.
- Use a descriptive prefix: `feat/<name>`, `fix/<name>`, `docs/<name>`, or `chore/<name>`.
- Open pull requests against `main`. Do not target a long-lived `dev` branch.
- Keep each pull request focused on one concern. Split unrelated refactors or documentation changes.
- Do not force-push shared branches. Update your own pull-request branch when requested.
- Maintainers may squash-merge or rebase-merge after review and required checks pass.
- Delete the contribution branch after its pull request is merged.

## Code expectations

- Keep OS-specific APIs inside the appropriate platform crate.
- Keep `wust-core` independent from UI, storage, and operating-system APIs.
- Keep libmpv handles and function pointers inside the `wust-media` worker.
- Keep unsafe blocks small and document their safety invariants.
- Avoid blocking I/O, decoding, or expensive rendering in the egui update loop.
- Bound concurrency, queues, and decoded image dimensions.
- Preserve static wallpaper behavior when modifying animated playback.
- Add tests for domain behavior, serialization/migration, lifecycle, and regression fixes where practical.
- Update current documentation when behavior or architecture changes. Put milestone history in the corresponding `docs/versions/v0.x/UPDATE.md`; do not duplicate current technical explanations there.

## Local verification

Run these commands from the repository root before requesting review:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```

Windows-specific changes must also pass the Windows CI job. Include manual Windows results for changes involving HWNDs, WorkerW, virtual desktops, playback, or desktop shell lifecycle. State clearly which checks were not run.

## Documentation and evidence

- Keep `README.md` concise and user-facing.
- Keep current technical documentation in `docs/`.
- Keep exactly one concise `UPDATE.md` in each version folder.
- Preserve raw profiling captures; add new timestamped evidence rather than rewriting old results.
- Never present compilation or a CI pass as proof of visible Windows runtime behavior.
- Do not commit `.env`, runtime DLLs, private media, unredacted logs, or machine-specific paths.

## License of contributions

By submitting a contribution, you agree that your contribution is offered to the project under the repository's dual-license terms, MIT OR Apache-2.0, unless you and the maintainers agree otherwise in writing. You retain copyright in your contribution. Ensure that you have the right to submit the code and any included assets.
