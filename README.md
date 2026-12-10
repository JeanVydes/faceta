# Faceta

Faceta is a native Rust interface framework designed for portable application semantics, incremental presentation and first-class programmatic inspection and control.

Applications define their behavior using portable components, semantic actions and visual primitives. Native desktop, terminal and headless hosts consume the same logical application model. Faceta is intended for applications operated by humans, assistive technologies and automated agents.

## Design

- Renderer-independent application semantics.
- Retained semantic identity.
- Revisioned state and observations.
- Typed actions and managed effects.
- Native desktop presentation.
- Terminal presentation.
- Headless execution.
- Programmatic inspection and control.
- Optional reusable component libraries.
- Incremental execution where supported and verified.

## Architecture

The portable runtime owns application state. Presentation backends own platform resources and output. Inspection observes committed state and submits authorized actions. Faceta does not impose a mandatory widget catalog.

The workspace is documented in [ARCHITECTURE.md](ARCHITECTURE.md) and the normative subsystem contracts under [`architecture/`](architecture/).

## Project status

Facade features: `desktop`, `terminal`, `headless`, `inspect`, `components`, none enabled by default.

| Area | State |
| --- | --- |
| Portable runtime, identity, reconciliation, patches | Implemented and tested headless |
| Text editing, focus, capture, modal scopes | Implemented and tested headless |
| Inspection queries, cursors, subscriptions, JSON-RPC codec | Implemented and tested headless |
| Local Unix-socket IPC | Implemented; Windows named pipes are unavailable |
| Desktop host (winit, Parley, Taffy, Vello/wgpu) | Implemented; verified on Linux Wayland/X11 only |
| Terminal presenter | Implemented and tested with cell snapshots |
| Optional component library | Implemented as an external consumer of the public API |
| Incremental GPU raster reuse | Not implemented; see [docs/performance.md](docs/performance.md) |
| macOS and Windows native behavior | Not certified |

See the [supported platform matrix](docs/platform-support.md) and the [implementation roadmap](docs/implementation/roadmap.md) for verified capabilities and remaining limitations.

Do not interpret architectural targets as completed features.

## Development

Install [rustup](https://rustup.rs/). The workspace pins Rust 1.94.1 with the 2024 edition.

```sh
cargo check --locked
cargo xtask verify
cargo test --locked --workspace --all-features
cargo run --locked -p faceta --features headless,inspect --example headless_counter
```

Read [AGENTS.md](AGENTS.md), [ARCHITECTURE.md](ARCHITECTURE.md) and [CONTRIBUTING.md](CONTRIBUTING.md) before contributing.

The [`faceta` crate](crates/faceta/README.md) is the Rust facade. Each implementation has its own Cargo package, and `faceta-render` owns GPU rendering, reached through the desktop crate. Implementation crates are private workspace packages, so the source build is the supported distribution during development; [docs/releasing.md](docs/releasing.md) records the registry decision.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE), at your option.
