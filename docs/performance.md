# Performance

This page records measured baselines and the targets Faceta commits to. A target is only marked met when a benchmark on identified hardware meets it.

## Reference hardware

Linux x86_64, AMD CPU, software or discrete Vulkan adapter, Rust 1.94.1, release profile (`cargo bench`).

## Commands

```sh
cargo bench -p faceta-core --bench turn
cargo bench -p faceta-desktop --bench shape
cargo bench -p faceta-desktop --bench layout
```

## Targets

| Area | Target | Measured | Status |
| --- | --- | --- | --- |
| Paint-only change | 0 layout recomputations | 0 | Met |
| Cached solve, 32 rows | under 50 µs | ~2.9 µs | Met |
| Cached solve, 256 rows | under 100 µs | ~31 µs | Met |
| Full layout, 32 rows | under 1 ms | ~354 µs | Met |
| Full layout, 256 rows | under 10 ms | ~3.0 ms | Met |
| Shaping, 10 characters | under 20 µs | ~7 µs | Met |
| Composition, 32 rows | under 10 µs | ~2.3 µs | Met |
| Composition, 256 rows | under 100 µs | ~36 µs | Met |
| Runtime turn, 16 rows | under 100 µs | ~36 µs | Met |
| Runtime turn, 256 rows | under 2 ms | ~910 µs | Met |

Targets are deliberately conservative: they are set at roughly twice the measured value so ordinary hardware variation does not fail them, while a real regression does.

## What changed and why

Two measurements drove the current numbers.

- **Shaping was 150 µs per 10 characters** because every call recreated Parley's font and layout contexts, re-reading font files from disk. Caching them per thread brought it to ~7 µs, a 21× improvement.
- **Layout re-ran the whole solve** even when nothing was invalid. A dependency-aware cache now skips the engine entirely when no node is dirty: a paint-only change costs microseconds instead of a full solve.

The remaining cost in a full solve is Taffy itself, which scales worse than linearly with the node count. Further work would need incremental solving inside Taffy rather than around it.

## GPU timing

`GpuRenderer::last_timing` reports the wall-clock cost of the last presented frame. With the `gpu-timing` feature, Vello's own profiler scopes are summed into a GPU duration as well. The GPU figure depends on the adapter: a software adapter may report no timer queries at all, in which case `gpu` stays `None` rather than zero.

## Not measured yet

- Per-phase GPU breakdown (layout, paint recording, rasterization, composition).
- Memory per revision, per patch, and per cache entry.
- Terminal output volume under realistic diffs.
