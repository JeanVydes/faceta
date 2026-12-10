# Faceta

Faceta is a native Rust GUI framework designed for inspection and semantic control. The goal is to define an interface once, run it on GPU desktop or in a terminal, and drive it through the same control API in a desktop session or a headless test.

Faceta's first portable runtime slice runs in a headless host. The sample exercises semantic control lookup, bounded command dispatch, and immutable observations through the public facade. The desktop and terminal presenters and local IPC are planned work.

## Design

- Typed declarative views reconcile into a retained tree of controls with stable semantic paths and generational IDs.
- Desktop is the primary target. Its presenter will use winit, wgpu, Vello, Taffy, and Parley and track incremental layout, paint, rasterization, and composition.
- Terminal and headless hosts exercise the same model, semantic actions, and state transitions. Each presentation reports geometry and captures in its own units and formats.
- The control API will support in-process queries and actions first, then a versioned local JSON-RPC transport.

See the [architecture](docs/architecture.md) for boundaries, the [foundation plan](docs/foundation-plan.md) for the current work, and the [delivery roadmap](docs/roadmap.md) for the 1.0 acceptance criteria.

## Development

Install [rustup](https://rustup.rs/) and run these commands from the repository root. The workspace pins Rust 1.94.1 with the 2024 edition.

```sh
cargo check --locked
cargo xtask verify
cargo test --locked --workspace --all-features
cargo run --locked -p faceta --features headless,inspect --example headless_counter
```

The [`faceta` crate](crates/faceta/README.md) is the Rust facade. It re-exports the portable API from `faceta-core`, `faceta-style` and `faceta-layout`, with opt-in `desktop`, `terminal`, `headless`, `inspect`, and `components` features. Each implementation has its own Cargo package. `faceta-render` owns GPU rendering and is reached through the desktop crate. Faceta imposes no widget catalog: `faceta-style` owns visual values, `faceta-layout` owns spatial intent and solving, and applications compose their own controls from nodes. An optional `faceta-components` library offers ready-made controls without being required.

The implementation crates are private workspace packages, so the source build is the supported distribution during development. The [release guide](docs/releasing.md) records the registry decision required before the facade can ship to crates.io.

See [contributing](CONTRIBUTING.md) for Git practices, validation, and packaging.

## License

Licensed under either [MIT](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE), at your option.
