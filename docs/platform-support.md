# Supported platforms

This matrix records what has actually been verified for Faceta 1.0. A row is only marked supported when CI or a maintainer ran the checks on that target. Anything else is explicitly unverified rather than assumed.

## Verification matrix

| Target | Build | Tests | Window | Local IPC | Status |
| --- | --- | --- | --- | --- | --- |
| Linux (x86_64), Rust 1.94.1 | Verified | Verified | Verified on Wayland/Xwayland | Unix socket | **Supported** |
| Linux (x86_64), current stable | Verified | Verified | Not run | Unix socket | Supported for the library |
| macOS | CI only | CI only | Not run | Unix socket | **Unverified** |
| Windows | CI only | CI only | Not run | Unavailable | **Unverified** |

"CI only" means the workflow is configured for the target but this checkout has not seen its result. Named-pipe support on Windows is declared as unavailable until an adapter exists: `faceta_inspect::NAMED_PIPE` is `false` on every target, and `faceta_inspect::LOCAL_IPC` is `true` only on Unix.

## What each host provides

| Capability | Desktop | Terminal | Headless |
| --- | --- | --- | --- |
| Window and surface lifecycle | Yes (winit) | Not applicable | No |
| Normalized input | Yes | Yes | Injected |
| Native layout | Yes (Taffy) | Cell grid | Reference solver |
| Text shaping | Parley with registered fonts | Cell widths | None |
| GPU rasterization | Vello | Not applicable | Offscreen Vello |
| Accessibility | Projection + AccessKit adapter | Not applicable | Projection |
| IME | Composition state | Composition state | Simulated |
| Capture | Pixels | Cells | Pixels |

## How to verify a target

Run the same commands CI runs:

```sh
cargo fmt --all -- --check
cargo xtask verify
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo test -p faceta --no-default-features
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps
```

For a window check on a Linux desktop, point the host at a display and run the probe:

```sh
cargo run -p faceta-desktop --example window_probe
```

For the terminal presenter, run the conformance example under a terminal and compare its semantic output with the headless run.
