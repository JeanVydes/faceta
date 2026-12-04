# Performance notes

These are measured baselines, not targets. They were recorded on the development machine (Linux x86_64, AMD, Rust 1.94.1, release profile) and exist so a regression is visible. Re-run them on your own hardware before comparing.

## Commands

```sh
cargo bench -p faceta-core --bench turn
cargo bench -p faceta-desktop --bench layout
```

## Runtime turns

`cargo bench -p faceta-core --bench turn`, 200 turns after a warm-up:

| Projection | Cost per turn |
| --- | --- |
| 16 rows (~33 nodes) | ~36 µs |
| 256 rows (~513 nodes) | ~910 µs |

The turn cost is dominated by full projection and reconciliation. It grows with the node count, which is expected for the reference implementation.

## Layout and composition

`cargo bench -p faceta-desktop --bench layout`:

| Projection | Full layout | Reuse after a state change | Compose |
| --- | --- | --- | --- |
| 32 rows | ~8.9 ms | 0 recomputed, 33 reused | ~3.3 µs |
| 256 rows | ~243 ms | 0 recomputed, 257 reused | ~52 µs |

Two observations:

- A state change that only alters text reuses every cached box, so layout does no work. That is the dependency-aware reuse working as intended.
- A full solve is the expensive part and scales worse than linearly with the node count. It is the first place to optimize: the reference layout re-runs the whole Taffy tree on every cache miss.

## What is not measured yet

- GPU rasterization time per frame and per phase.
- Memory per revision, per patch, and per cache entry.
- Terminal output volume under realistic diffs.
