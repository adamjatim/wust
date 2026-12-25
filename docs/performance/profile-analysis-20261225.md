# Windows profiling analysis — 2026-12-25

**Source:** [windows-profile-20261225-071054.csv](windows-profile-20261225-071054.csv)  
**Metadata:** [windows-profile-20261225-071054.meta.txt](windows-profile-20261225-071054.meta.txt)  
**Status:** preliminary baseline; workload was not annotated during capture.

## Environment

- CPU: AMD Ryzen 5 7535HS
- Logical processors: 12
- RAM detected by Windows: 13.7 GB
- OS: Windows 10.0.26300.0
- Rust: 1.100.1
- Process: wust-app, PID 25744
- Requested duration: 90 seconds
- Sampling interval: 1 second
- Samples present in CSV: 89

## Results

| Metric | First sample | Observed maximum | Last sample |
|---|---:|---:|---:|
| CPU utilization (normalized across 12 logical processors) | 0.00% | 9.77% | 0.00% |
| Working Set | 110.39 MiB | 146.12 MiB | 112.63 MiB |
| Private Bytes | 96.00 MiB | 132.86 MiB | 96.35 MiB |
| Threads | 6 | 13 | 12 |
| Handles | 313 | 339 | 339 |

Across all 89 samples, the arithmetic mean of the recorded normalized CPU percentage is approximately 1.27%. There are 25 samples with zero CPU-time delta. In the final portion of the capture, CPU time remains unchanged for approximately 19 seconds, indicating an idle process during that interval.

## Interpretation

### CPU

The measured process spent much of the capture at low CPU utilization, with brief peaks below 10% normalized across the 12 logical processors. This is encouraging for an idle/low-activity baseline.

The capture does not record which UI actions occurred at each timestamp. It therefore cannot attribute CPU peaks to thumbnail decoding, scrolling, image selection, or any other specific workload.

### Memory

Working Set rose temporarily to 146.12 MiB and Private Bytes to 132.86 MiB, then settled near 112.63 MiB and 96.35 MiB respectively by the last sample. This pattern does not show monotonic growth over this short capture.

Working Set can change when Windows trims resident pages. Private Bytes is not a direct measurement of live heap allocations. These counters alone cannot prove that the application is leak-free.

### Threads and handles

Thread count increased from 6 to 12 and handle count from 313 to 339. Both remained stable near the end of the capture. This may reflect initialized workers or persistent runtime resources, but the current capture cannot identify ownership. A repeated workload/recovery test is needed before interpreting this as a leak or expected steady state.

## Conclusion

The capture is a promising preliminary idle/interaction baseline:

- CPU usage is generally low.
- Memory returns close to its initial level.
- Thread and handle counts stabilize rather than continuing to rise during the final idle interval.

It is not a release-performance acceptance result and does not prove responsiveness under load or absence of memory leaks.

## Next measurement

Repeat the capture with a timestamped activity protocol:

1. 30 seconds idle after startup.
2. 30 seconds scrolling a known library size.
3. 30 seconds repeatedly selecting images and changing placement.
4. 30 seconds applying wallpaper.
5. 60 seconds idle recovery.
6. Repeat the full sequence at least three times.

Record library item count, image dimensions, build profile, power mode, display resolution, and activity timestamps. Compare Private Bytes, thread count, and handle count before and after each recovery interval. Keep the original CSV unchanged.
