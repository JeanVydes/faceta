# Performance methodology

Performance is an implementation requirement, not a marketing claim. This page defines how Faceta measures, records and reviews it.

## Recording a run

Every published number names:

| Field | Where |
| --- | --- |
| Exact commit | `docs/benchmarks/<name>/environment.md` |
| Binary digest | Same file, from the built bench executables |
| Build profile | `bench` unless stated |
| Toolchain | `rustc --version` |
| Feature selection | Per crate, stated |
| Operating system, CPU | `uname`, `/proc/cpuinfo` |
| GPU and driver | Required for GPU numbers; absent means not measured |
| Terminal emulator | Required for terminal numbers |
| Workload configuration | The bench source that defines sizes |
| Warm-up, sample count | Stated per harness |
| Raw observations | `raw.txt` next to the environment |

## Harnesses

```sh
cargo bench -p faceta-core --bench turn        # runtime turns, 16 and 256 rows
cargo bench -p faceta-desktop --bench layout   # full vs cached layout, composition
cargo bench -p faceta-desktop --bench shape    # text shaping
```

They are dependency-free: each prints the mean cost per operation, so a change is a diff of the printed numbers under the same environment.

## What each stage means

| Stage | Counted by | Not proof of |
| --- | --- | --- |
| Component evaluation | `ViewWork::evaluated` (body executions) | layout or paint savings |
| Reconciliation | `Reconciled` counts from `Registry::reconcile` | that later stages skipped work |
| Layout | Solver work from the layout owner (`SolveWork`) | that measurement was avoided |
| Text measurement | Measurement closure calls | shaping cost |
| Paint recording | `FrameWork::visited/invalidated` | raster reuse |
| Rasterization | Actual raster group updates | presentation cost |
| Composition | Damage regions applied | GPU execution time |
| Submission | `FrameTiming::cpu`, `FrameTiming::gpu` when available | end-to-end latency |

A dirty node is not a skipped node, and a skipped node is not a skipped GPU pixel. A claim names the counter that saw the work avoided.

## Correctness oracles

Every optimization keeps a reference path:

- Full tree rebuild against incremental reconciliation.
- Full layout solve against the persistent solver.
- Full scene render against damage-limited composition.
- Full cell-buffer reconstruction against the terminal diff.
- Deterministic replay against a recorded interaction.

A benchmark that is faster while disagreeing with its oracle is a regression, not an improvement.

## Current state

Baseline numbers are in [docs/benchmarks/baseline](benchmarks/baseline/environment.md). GPU execution timing requires the `gpu-timing` feature and an adapter that reports timer queries; when it does not, `FrameTiming::gpu` is `None` rather than zero.
