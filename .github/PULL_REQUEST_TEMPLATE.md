## Pull request target

- [ ] This is a contributor change targeting `dev`.
- [ ] This is a maintainer promotion/hotfix targeting `main`.

## Summary

Describe the user-visible or architectural reason for this change.

## Changes

- 

## Validation

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo test --workspace`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo check --workspace --all-targets` (especially for platform-specific changes)
- [ ] Manual Windows validation completed where native desktop behavior is affected.

## Documentation

- [ ] Current documentation updated where behavior or architecture changed.
- [ ] `docs/roadmap.md` updated if feature status or planned scope changed.
- [ ] Relevant `docs/versions/v0.x/UPDATE.md` updated when milestone scope changed.
- [ ] New dependencies and third-party assets have license/provenance notes.
- [ ] New environment variables have safe defaults in `.env.example` and documentation.

## Risk and compatibility

- User-visible behavior affected:
- Platform(s) tested:
- Known limitations / follow-up work:
- Logs or screenshots (redacted):
