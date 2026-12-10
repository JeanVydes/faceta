# Custom presenters

A presenter is the backend that turns coherent runtime observations into something a human or machine can see. Desktop, terminal and headless are presenters; you can write another one without changing the portable runtime.

## What a presenter owns

| Responsibility | Owner |
| --- | --- |
| Application state, actions, messages | portable runtime (`faceta-core`) |
| Platform events, window/surface, cells, GPU | the presenter |
| Its viewport, applied revision, caches | the presenter |
| Geometry in its own unit | the presenter |

A presenter never keeps an authoritative copy of application state. It consumes a `Snapshot` or a base-matched `Patch`, and it submits `ActionRequest`s back through the runtime.

## Minimum contract

1. **Consume observations.** Start from `Runtime::snapshot()` or apply `Commit::patch()` with `Patched::apply`. If a patch's base does not match your applied revision, discard it and resynchronize from a snapshot.
2. **Track your applied revision.** Report it with any geometry or capture you produce.
3. **Normalize input.** Map native events onto `faceta::core::input::InputEvent` and route them with `Router::route_snapshot` against solved hit areas. Do not implement control-specific behavior in the adapter.
4. **Submit actions.** Convert emitted actions into `Command::Action` and let the runtime revalidate the target, generation and revision.
5. **Measure in your unit.** Terminal cells, logical desktop units and physical pixels are distinct. Never equate them silently.
6. **Recover explicitly.** A skipped revision is not an error, but it must be handled: apply only contiguous patches, otherwise take a snapshot.

## Rendering

The `faceta-render` crate provides paint lists (`paint_boxes`), damage (`damage`, `compose_with_origin`) and, with the `gpu` feature, an offscreen Vello renderer. Text shaping is backend-specific: the desktop presenter uses Parley, the terminal presenter uses cell widths.

If your backend cannot represent an effect (shadows, gradients, rounded clips), degrade deliberately and document the degradation through capabilities.

## Testing a presenter

- Assert logical outcomes against the headless host for the same scenario.
- Assert your backend's own geometry/cells with backend-specific fixtures.
- Exercise resize, skipped revisions, teardown and error paths.
- Keep the presenter's tests in its own crate under `tests/<domain>/`.
