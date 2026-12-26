# Development logs

Wust automatically creates one log file for each development run.

## Location

Run the application with the default Cargo development profile:

```powershell
cargo run -p wust-app
```

The log is written to:

```text
logs/dev/wust-<unix-timestamp>-<process-id>-<milliseconds>.log
```

The path is resolved from the `wust-app` crate manifest, so it does not depend on the shell's current working directory. The application also prints the created path to the terminal as `Wust development log: ...`.

## What's recorded

- Application startup and normal/error exit.
- Existing live-wallpaper diagnostics, including desktop-route changes and playback lifecycle details, in the same session file.
- Timestamps are UTC epoch timestamps with millisecond precision.

## Git hygiene

Generated `.log` files are intentionally ignored by Git (the repository-wide `*.log` rule). Keep this README tracked, but do not commit raw runtime logs unless a sanitized diagnostic sample is intentionally prepared for an issue or test fixture.

## Release builds

Automatic repository-local session logging is enabled only when Rust debug assertions are enabled (the normal `cargo run` development profile). Release builds do not create these development logs.
