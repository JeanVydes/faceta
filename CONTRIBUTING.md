# Contributing to Faceta

## Branches and reviews

Use trunk-based development. Keep `main` releasable and branch from its latest commit. Use short-lived branches such as `feat/semantic-actions`, `fix/focus-restoration`, or `codex/presentation-contract`. Open a draft PR for work that spans multiple review sessions, and use stacked PRs only when a later change genuinely depends on an earlier reviewable slice.

Squash-merge reviewed PRs with clear commit subjects. Each PR should explain the user-facing behavior, affected boundaries, and validation. For runtime changes, include a headless reproduction when practical. For performance changes, include work counts or a trace from the same scenario before and after the change. Use the [runtime contract checks](docs/runtime-contracts.md#correctness-and-cost-gates) to choose the evidence for changes to the runtime or presenters. Rebase only your own topic branch, using `--force-with-lease` if a push is necessary. Keep published release tags immutable.

Once the first commit is reviewed and pushed and CI has run, configure the GitHub ruleset for `main` to require pull requests and the `Required` check, block force-pushes and deletion, and enable squash merging. Require an approving review when a second maintainer is available. Protect release tags from updates and deletion. GitHub repository rules are managed separately from the files in this checkout.

## Local validation

```sh
cargo fmt --all -- --check
cargo xtask verify
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked -p faceta --no-default-features
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --all-features --no-deps
cargo check --locked -p faceta --no-default-features --features desktop
cargo check --locked -p faceta --no-default-features --features terminal
cargo check --locked -p faceta --no-default-features --features headless
cargo check --locked -p faceta --no-default-features --features inspect
```

Run the feature checks independently so that one backend cannot satisfy another backend's missing feature wiring. Keep the facade's license copies identical to the repository copies. Commit the workspace lockfile when dependency resolution changes. CI checks the pinned toolchain and current Rust stable, and runs portable tests on Linux, macOS, and Windows.

Record user-facing changes under Unreleased in the [changelog](CHANGELOG.md). Release steps and ownership are in the [release guide](docs/releasing.md).
