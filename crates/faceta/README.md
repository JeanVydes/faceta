# Faceta

Faceta is a native Rust GUI framework designed for inspection and semantic control. The project aims to share one declaration of an interface between GPU desktop, terminal, and headless hosts, with the same actions and control API.

This is the public facade crate. It re-exports the portable UI from the core and widgets crates. The `desktop`, `terminal`, `headless`, and `inspect` features opt into separate implementation crates. Faceta is at the repository foundation stage and builds from the workspace.

For development, see the [repository](https://github.com/JeanVydes/faceta), [architecture](https://github.com/JeanVydes/faceta/blob/main/docs/architecture.md), and [roadmap](https://github.com/JeanVydes/faceta/blob/main/docs/roadmap.md).

Licensed under either [MIT](LICENSE-MIT) or [Apache License 2.0](LICENSE-APACHE), at your option.
