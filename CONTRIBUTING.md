# Contributing to Faceta

## 1. Development principles

Read `AGENTS.md` and the applicable architecture specifications under `architecture/`.

Make cohesive changes. Reuse existing domain owners. Do not introduce new mechanisms merely to simplify a local implementation. Changes must preserve portable semantics and supported backend behavior.

## 2. Integration workflow

`main` is the sole permanent integration branch.

Create one temporary branch for a coherent objective. Inspect existing active workstreams before creating another. Subagents may use local worktrees; the orchestrator integrates their accepted contributions.

Do not publish redundant remote branches or pull requests. Preserve coherent remote checkpoints.

## 3. Architectural changes

Significant changes require an ADR under `architecture/decisions/`.

Update the corresponding normative specification. Provide migration and verification where public contracts change.

Do not modify architecture documents merely to legitimize an accidental dependency or ownership violation.

## 4. Code contributions

A code contribution must provide a correct implementation, relevant regression coverage, public API documentation, applicable verification results, clear ownership and explicit limitations.

Remove obsolete internal implementation paths after successful migration. Do not retain temporary compatibility layers indefinitely.

## 5. Performance contributions

A performance contribution must identify the workload, the baseline, the relevant execution stage, the measured change, the correctness oracle, the environment and the raw observations or a reproducible procedure.

Do not claim a speedup without comparable measurements. A microbenchmark must not be presented as universal application performance.

## 6. Platform contributions

A platform contribution must preserve portable semantics. Record actual platform verification: cross-compilation does not constitute native behavioral certification. Do not introduce dependencies into unrelated presenter builds.

## 7. Security contributions

Security-sensitive changes require explicit review. Do not publish secrets or sensitive application captures. Follow `SECURITY.md` for vulnerability reporting. Authorization fixes must include regression coverage across relevant entry points.

## 8. Verification

Use the existing `cargo xtask` verification entry point.

```sh
cargo fmt --all -- --check
cargo xtask verify
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked --workspace --doc --all-features
cargo test --locked -p faceta --no-default-features
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --all-features --no-deps
cargo check --locked -p faceta --no-default-features
cargo check --locked -p faceta --no-default-features --features desktop
cargo check --locked -p faceta --no-default-features --features terminal
cargo check --locked -p faceta --no-default-features --features headless
cargo check --locked -p faceta --no-default-features --features inspect
cargo check --locked -p faceta --no-default-features --features components
```

Run the feature checks independently so one backend cannot satisfy another backend's missing feature wiring.

Execute native or GPU-specific checks where available and report unavailable environments explicitly.

Do not weaken checks to complete a contribution.

## 9. Review and merge

Review semantic behavior, ownership and lifecycle, not only textual diffs.

Confirm the final integration candidate passes required checks. Merging requires the applicable maintainer authorization.

Do not force-push protected branches. Do not delete work without verifying its preservation.

## 10. Release

Release only verified committed revisions.

Document supported features, platforms and experimental capabilities.

Preserve applicable protocol compatibility.

Do not claim production support for unverified backends. See [docs/releasing.md](docs/releasing.md).
