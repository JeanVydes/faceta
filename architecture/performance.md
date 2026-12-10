# Performance contracts

Measure actual work independently at each execution stage.

Distinguish work counts from elapsed time.

Establish reproducible workloads and reference implementations.

Record baseline, environment, binary identity and raw samples.

Do not optimize using unverified assumptions.

Do not claim a speedup without comparable measurements.

Static applications should not continuously redraw.

Incremental work must preserve observable correctness.

Long-running workloads must verify memory and queue bounds.

Performance regressions require investigation and an explicit disposition.

## Executable gates

`cargo xtask verify` enforces the objective parts of this contract:

- **Source ratchet.** Every Rust file above 300 physical lines must be listed in [`source-budget.toml`](source-budget.toml) with a ceiling. Growth past a recorded ceiling fails; shrinking a file means lowering its number in the same change. The threshold is a review prompt, not permission to split cohesive code into forwarding modules.
- **Feature isolation.** Each facade feature selection is expanded from the facade's declared feature table and checked for the optional crates it enables and the unrelated presenters it must not enable. A successful all-features build proves nothing about isolation, so CI also compiles each feature separately.
- **Dependency direction.** The resolved workspace graph is checked against the allowlist in [ownership.md](ownership.md).
