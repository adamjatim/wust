# Application logs

Wust creates one session log for each application run.

## Location

Run the application from source:

```powershell
cargo run -p wust-app
```

By default, development logs are written under:

```text
logs/dev/wust-<unix-timestamp>-<process-id>-<milliseconds>.log
```

Release builds use `WUST_DATA_DIR/logs/` by default. Set `WUST_LOG_DIR` to choose a different directory, or set `WUST_LOG_FILE` to append all application and live-wallpaper diagnostics to one explicit file.

The default development log directory is resolved from the `wust-app` crate manifest, so it does not depend on the shell's current working directory. A custom relative `WUST_LOG_DIR` or `WUST_LOG_FILE` is resolved from the process working directory.

## What's recorded

- Application startup, build version, and normal/error exit.
- Existing live-wallpaper diagnostics, including desktop-route changes and playback lifecycle details, in the same session file.
- Timestamps are UTC epoch timestamps with millisecond precision.

## Git hygiene

Generated `.log` files are intentionally ignored by Git (the repository-wide `*.log` rule). Keep this README tracked, but do not commit raw runtime logs unless a sanitized diagnostic sample is intentionally prepared for an issue or test fixture.

## Configuration

See [the development guide](../docs/development.md#supported-settings) and `.env.example` for `WUST_LOG_DIR` and `WUST_LOG_FILE`. Process/OS environment variables take precedence over the project `.env`.
