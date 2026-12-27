# Contributing to Wust

Thanks for considering a contribution. Wust is an open-source project in active pre-release development. Keep changes focused and make their verification status clear.

## Before opening a pull request

1. Search existing issues and pull requests to avoid duplicating work.
2. For substantial changes, open an issue first so the design can be discussed before implementation.
3. Read the [architecture guide](docs/architecture.md), [development guide](docs/development.md), and relevant feature contracts under `docs/`.
4. Do not submit proprietary code, assets, reverse-engineered source, or branding from another product. Research notes must remain factual and must not reproduce proprietary implementation.

## Branch and pull-request workflow

Wust uses two long-lived branches with separate responsibilities:

- `main` is the protected stable/release line. Direct pushes are not allowed; changes require a pull request, required CI checks, and maintainer approval.
- `dev` is the integration and experimentation line. Contributors submit pull requests here. Keep it buildable and testable; do not use it as an unreviewed dumping ground.

Contributor workflow:

1. Fork the repository or create a short-lived branch from the latest `dev`.
2. Use a descriptive prefix: `feat/<name>`, `fix/<name>`, `docs/<name>`, `test/<name>`, or `chore/<name>`.
3. Open the pull request with **base `dev`**. Do not target `main` for ordinary feature contributions.
4. Keep the pull request focused on one concern. Split unrelated refactors or documentation changes.
5. Do not force-push shared branches. Update your own pull-request branch when requested.
6. Delete the short-lived contribution branch after the pull request is merged.

Maintainer promotion workflow:

- Promote reviewed and validated changes from `dev` to `main` through a dedicated pull request.
- The promotion pull request must pass the required CI checks and receive the required approval under `main` branch protection.
- For an urgent `main` hotfix, open a pull request to `main` and bring the resulting fix back into `dev` promptly.

## Code expectations

- Keep OS-specific APIs inside the appropriate platform crate.
- Keep `wust-core` independent from UI, storage, and operating-system APIs.
- Keep libmpv handles and function pointers inside the `wust-media` worker.
- Keep unsafe blocks small and document their safety invariants.
- Avoid blocking I/O, decoding, or expensive rendering in the egui update loop.
- Bound concurrency, queues, and decoded image dimensions.
- Preserve static wallpaper behavior when modifying animated playback.
- Add tests for domain behavior, serialization/migration, lifecycle, and regression fixes where practical.
- Update current documentation when behavior or architecture changes. Keep the implementation roadmap in [docs/roadmap.md](docs/roadmap.md) and milestone history in the corresponding `docs/versions/v0.x/UPDATE.md`.

## Local verification

Run these commands from the repository root before requesting review:

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace --all-targets
```

Windows-specific changes must also pass the Windows CI job. Include manual Windows results for changes involving HWNDs, WorkerW, virtual desktops, playback, or desktop shell lifecycle. State clearly which checks were not run.

## Configuration and data safety

- Copy `.env.example` to `.env` for local configuration. Do not commit `.env`, machine-specific absolute paths, credentials, or private data.
- Add new supported configuration keys and safe defaults to `.env.example` and document them in [docs/development.md](docs/development.md).
- Do not commit runtime DLLs/executables, private media, or unredacted logs.
- Import copies source media; it must never move, rewrite, or delete originals. Removal must only delete Wust-managed copies.

## Documentation and evidence

- Keep `README.md` concise and user-facing.
- Keep current technical documentation in `docs/`.
- Keep exactly one concise `UPDATE.md` in each version folder.
- Preserve raw profiling captures; add new timestamped evidence rather than rewriting old results.
- Never present compilation or a CI pass as proof of visible Windows runtime behavior.

## License of contributions

By submitting a contribution, you agree that your contribution is offered to the project under the repository's dual-license terms, MIT OR Apache-2.0, unless you and the maintainers agree otherwise in writing. You retain copyright in your contribution. Ensure that you have the right to submit the code and any included assets.
