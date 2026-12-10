# Getting started

Faceta is a Cargo workspace. Build and test it from the repository root with the pinned toolchain.

```sh
cargo test --locked --workspace --all-features
cargo run --locked -p faceta --features headless,inspect --example headless_counter
cargo run --locked -p faceta --features components,headless,inspect --example reference_app
```

## Minimal application

An application implements `faceta::core::runtime::Application`:

```rust
use faceta::core::{
    identity::NodeKey,
    runtime::{Application, Update},
    view::{Action, Node, Semantics, SemanticRole},
};

struct Counter(u32);

impl Application for Counter {
    type State = u32;
    type Message = ();
    type Effect = ();

    fn view(&self, state: &u32) -> Vec<Node<()>> {
        let key: NodeKey = "increment".parse().unwrap_or_else(|_| NodeKey::from_static("increment"));
        vec![Node::new(key).kind(faceta::core::view::NodeKind::new("button")).semantics(
            Semantics::new(SemanticRole::new("example", "button"), format!("Count: {state}"))
                .bind(Action::Activate, || ()),
        )]
    }

    fn update(&self, state: &mut u32, (): (), _: &mut Update<'_, ()>) {
        *state += 1;
    }
}
```

Mount it in a host: `faceta::headless::Headless::new(app, state, Limits::default())`, submit `Command::Action`, and step. The same application runs in the terminal and desktop hosts.

Read [application-development.md](application-development.md) next.
