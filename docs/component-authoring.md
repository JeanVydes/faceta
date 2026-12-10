# Component authoring

A component is an ordinary Rust type or function that turns props into `Node`s. The framework ships no widget catalog; `faceta-components` is an optional library built exclusively from the public primitives.

## Primitives available to every component

| Primitive | Type | Owner |
| --- | --- | --- |
| Node descriptor | `view::Node` | `faceta-core` |
| Kind (component-defined) | `view::NodeKind` | `faceta-core` |
| Semantic role | `view::SemanticRole` | `faceta-core` |
| Actions | `view::Action`, `Semantics::bind` | `faceta-core` |
| Layout intent | `layout::LayoutStyle` | `faceta-layout` |
| Visual style | `style::Style` | `faceta-style` |
| Rich text | `view::RichText`, `view::TextSpan` | `faceta-core` |
| Scoped context | `component::Context` | `faceta-core` |

## Defining a control

```rust
use faceta::core::{
    identity::NodeKey,
    view::{Action, Node, NodeKind, SemanticRole, Semantics},
};

pub struct Button {
    pub key: NodeKey,
    pub label: String,
}

pub const BUTTON: SemanticRole = SemanticRole::new("example", "button");

impl Button {
    pub fn node<M>(&self, on_press: impl Fn() -> M + 'static) -> Node<M> {
        Node::new(self.key.clone())
            .kind(NodeKind::new("button"))
            .semantics(
                Semantics::new(BUTTON, self.label.clone())
                    .bind(Action::Activate, on_press),
            )
    }
}
```

Rules:

- Namespace your roles (`SemanticRole::new("mylib", "switch")`). Do not ask the core for a new enum variant.
- Advertise only actions you bind. The router and inspection only emit bound actions.
- Keep state in your component or application; nodes are declarations, not state storage.
- A component must work with the same public API an external crate would use. If it needs private core access, the primitive is wrong and should be fixed instead.

## Stateful components

Component state lives with the application or with a defined component owner. Identity comes from the node key and kind, so state keyed by those survives reorders. Do not key state by array position.

## Testing a component

Mount it in a headless host and drive the real dispatcher:

```rust
let mut host = Headless::new(app, state, Limits::default())?;
host.submit(Command::Action(ActionRequest::new(node, Action::Activate)))?;
host.step()?;
assert_eq!(/* observed snapshot */, /* expected */);
```

See [custom-presenters.md](custom-presenters.md) for drawing controls on another backend.
