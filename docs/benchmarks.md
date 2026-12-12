# Benchmarks

`cargo bench -p karhutla-events --bench track` on an Apple M5 (4 performance + 6
efficiency cores, 16 GB), 2026-12-12. Synthetic clusters of 50 detections over
90 days across an Indonesia-sized box; default linker (1 km, 5 days). Median of
10 samples. Real hotspot data is denser in places, so treat these as a baseline.

| Detections | 1 thread | 4 threads | 10 threads |
|---|---|---|---|
| 10,000 | 10.4 ms | 4.2 ms | 5.6 ms |
| 100,000 | 169 ms | 69 ms | 48 ms |
| 1,000,000 | 2.45 s | 0.98 s | 0.65 s |

No target was set; no optimisation has been done yet.
