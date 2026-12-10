# Baseline environment

Recorded before the convergence changes so later results are comparable.

| Field | Value |
| --- | --- |
| Commit | `02f62feb7331c9d7d888a8ad9b57f4bc7796a6ff` |
| Branch | `main` |
| Toolchain | `rustc 1.94.1 (e408947bf 2026-03-25)` |
| Host | `Linux 7.3.6-1-liquorix-amd64 x86_64` |
| CPU | `11th Gen Intel(R) Core(TM) i5-11400 @ 2.60GHz` |
| Logical CPUs | `12` |
| Memory | `MemTotal:       15951236 kB` |
| GPU / driver | Not recorded: the benchmarks below are CPU-only. `cargo run -p faceta-desktop --example window_probe` reports the adapter on a host with a display. |
| Display server | Not applicable for these runs |
| Build profile | `bench` (release codegen, `debug = 0`, inherited from `[profile.dev]` overrides only where declared) |
| Features | per crate defaults: `faceta-core` none, `faceta-desktop` default, `faceta-render` none for composition |
| Warm-up | The harnesses run their workload once before timing; `faceta-core` additionally runs 10 turns |
| Samples | One timed batch per case, reported as mean per operation (the harnesses are dependency-free) |
| Raw observations | `docs/benchmarks/baseline/raw.txt` |
