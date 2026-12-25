# Performance profiling

## Current implementation

- Full wallpaper image decoding and preview downscaling run in a background worker.
- Preview texture dimensions are capped at 1280 px on the longest edge.
- Library thumbnail decoding/downscaling runs in background workers with a maximum of two concurrent decoders.
- UI textures are created from bounded 240 x 140 thumbnail images.
- Only visible gallery tiles are queued for decode.
- The texture cache is capped at 256 entries; older entries are evicted and can be reloaded when they become visible again.
- Apply rendering and Windows wallpaper update run in a background worker.
- Import is still synchronous and is a known profiling target.

These are implementation facts, not proof that the application meets a performance budget. Record actual measurements on Windows before calling the path optimized.

## Thumbnail benchmark

Run from the repository root on Windows:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1

For a release-profile comparison, use:

    powershell -ExecutionPolicy Bypass -File scripts/benchmark-thumbnails.ps1 -Release

The script records the selected build profile in each appended entry. Keep test-profile and release-profile results separate; compare runs only when the machine, power mode, and scenario are equivalent.

The ignored benchmark measures two scenarios: 32 synthetic 480 x 270 JPEGs representing Wust's maximum-size stored gallery thumbnails, and 8 synthetic 1600 x 900 JPEGs as an oversized-input stress case. Both are decoded/downscaled to at most 240 x 140, checked for output bounds, and reported with source bytes, output pixels, and elapsed time. Results append to docs/performance/thumbnail-benchmark.log.

This is a repeatable regression baseline for the thumbnail decode/downscale stage. It is not a complete UI benchmark and does not measure texture upload, scrolling latency, cold disk cache, or end-to-end gallery time. Compare results on the same machine, power mode, build profile, and storage device.

## CPU and memory capture

1. Build and run Wust in the same build profile used for comparison.
2. Load a representative library (record item count and source dimensions).
3. Exercise startup, library scrolling, image selection, placement changes, and repeated Apply.
4. Run:

    powershell -ExecutionPolicy Bypass -File scripts/profile-windows.ps1 -DurationSeconds 120

The script samples process CPU time, CPU-time delta, normalized CPU percentage, Working Set, Private Bytes, thread count, and handle count once per second. It writes a timestamped CSV and a companion metadata file (CPU model, logical processor count, RAM, Windows version, Rust version, process ID, and sampling settings) under docs/performance/.

For deeper investigations, capture a Windows Performance Recorder trace and inspect it in Windows Performance Analyzer. Use CPU Usage (Sampled), CPU Usage (Precise), File I/O, and heap/virtual allocation views as appropriate. Keep the trace and CSV with the scenario notes; do not infer a leak from Working Set alone.

## Acceptance and regression criteria

- No thumbnail image decode or resize occurs on the egui update thread.
- At most two thumbnail decoder workers are active concurrently.
- A failed thumbnail is cached as unavailable so the same file is not decoded every frame.
- UI texture uploads are bounded by 240 x 140 pixels per thumbnail.
- Library scrolling remains responsive while background decoding proceeds.
- After repeated selection and Apply, Private Bytes should settle rather than grow monotonically.
- Record cold-start and warm-cache results separately.
- Record machine CPU, RAM, Windows version, Rust version, build profile, library item count, and image dimensions with every comparison.

No performance baseline has been accepted yet. Measurements must be added before setting numeric budgets.
