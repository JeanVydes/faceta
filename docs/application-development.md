# Application development

An application is a Rust type implementing `faceta::core::runtime::Application`. The runtime owns your state; your type describes views and handles messages.

```rust
pub trait Application {
    type State;
    type Message;
    type Effect;

    fn view(&self, state: &Self::State) -> Vec<Node<Self::Message>>;
    fn update(&self, state: &mut Self::State, message: Self::Message, context: &mut Update<'_, Self::Message, Self::Effect>);
    fn effect_completed(&self, state: &mut Self::State, operation: OperationId, completion: Completion<Self::Effect>, context: &mut Update<'_, Self::Message, Self::Effect>) {}
}
```

## Rules the runtime relies on

- `view` is read-only with respect to state. It returns the declared root nodes in order.
- Sibling keys must be unique under one parent. Identity is `(parent, key, kind)`: a keyed reorder keeps instances, a kind change replaces them.
- `update` is the only place state changes. It has no implicit rollback: validate before mutating, or keep enough information to restore the old value yourself.
- Effects are planned with `context.plan(Pending::node(owner, request))` and are issued only after the turn commits. Their completions arrive later as commands, never reentering the current turn.
- Deferred work uses `context.defer(message)` or `context.schedule(after, message)`. Both reserve queue space now, so the queue stays bounded.

## Mounting a host

| Host | Type | Use |
| --- | --- | --- |
| Headless | `faceta::headless::Headless` | Deterministic tests with virtual time |
| Terminal | `faceta::terminal` presenter | Cell-based presentation |
| Desktop | `faceta::desktop` presenter | Native window with GPU rendering |

```rust
let mut host = faceta::headless::Headless::new(app, state, Limits::default())?;
host.submit(Command::Action(ActionRequest::new(node, Action::Activate)))?;
let step = host.step()?;
```

## Actions

Nodes advertise the actions they bind. Input, accessibility, agents and tests all dispatch `ActionRequest`s through the same queue, and the runtime revalidates the target handle, its generation and any revision precondition before your `update` runs.

See [component-authoring.md](component-authoring.md) for composing controls.
