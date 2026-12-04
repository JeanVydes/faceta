# Changelog

## Unreleased

- Establish the Cargo workspace with a thin Faceta facade and separate core, style, layout, GPU renderer, desktop, terminal, headless, and inspection crates.
- Extract the component-agnostic style vocabulary into `faceta-style` and keep `faceta-layout` focused on spatial intent. `Axis` and `Align` now live in style because text and overlays share them. `Node` now carries layout and appearance separately, and `LayoutStyle` adds self alignment and absolute placement. Remove the built-in widget catalog in favor of composition from nodes.
- Document the portable control model, GPU desktop priority, and headless and terminal milestones.
- Add CI for crate boundaries and opt-in facade features and a separate release workflow with a registry packaging gate.
- Add the first portable runtime slice with retained handles, typed commands, semantic lookup, and a deterministic headless host.
- Retain nodes by `(parent, key, kind)` so keyed reorders keep their handles, and report per-phase dirty flags for semantics, layout, style, and movement.
- Add portable focus scopes, modal restriction with focus restoration, exclusive pointer and keyboard capture, and tab traversal.
- Add portable text editing: UTF-8-validated documents and selections, edit commands, bounded undo and redo, and preedit composition separate from confirmed text.
- Add in-process inspection with resumable cursors, bounded subscriptions that report gaps, grouped tree queries, and replay recordings.
- Add a versioned JSON-RPC codec, a capability-gated session with retained operation receipts, an in-memory transport, and a Unix local IPC adapter.
- Add the foundation conformance example, which runs the same logical script in process and over RPC.
- Add a winit desktop host with normalized input, an explicit surface lifecycle, and reference layout that measures leaves through the text shaper.
- Add GPU rendering contracts (paint lists, damage, captures) and an offscreen Vello renderer behind the `gpu` feature.
- Add incremental composition with bounded raster caches, damage between the displayed and applied revisions, and per-phase work counters.
- Add one action dispatcher for input, accessibility, agent, and test sources, keyboard intents, tab traversal, IME composition, and an accessible tree projection.
- Add the terminal presenter: cell layout with wide and combining graphemes, capability-based style degradation, input decoding, measurable output diffs, and a snapshot projection.
- Move the portable input vocabulary into core so desktop and terminal share it.
- Record the platform matrix, add RPC compatibility fixtures, and add a baseline turn benchmark.
- Shape text with Parley using explicitly registered fonts, and project the accessible tree into an AccessKit update wired into the winit host.
- Add dependency-aware layout reuse, which reports zero recomputation for a paint-only change, and the interactive terminal host with ANSI output proportional to its diff.
- Present the Vello scene to a real window surface, queue accessibility actions back to the runtime owner, and record layout and composition baselines.
- Add adversarial recovery tests, a shared application exercised on desktop, terminal, and headless, and document that no named-pipe adapter exists.
- Reuse font and layout contexts per thread, cutting shaping of a short string from ~150 µs to ~7 µs, and skip the layout engine entirely when the dependency cache has nothing invalid.
- Add real IME geometry: caret and preedit rectangles computed from shaped text, preedit events forwarded by the host, and published performance targets.
- Record frame timing for every presented frame, with optional GPU timer queries behind the `gpu-timing` feature.
- Grow the action vocabulary to the full interaction set, allow several bindings per node, and add typed action payloads with `ActionWithMessage` dispatch.
- Route pointer and keyboard input to those actions with an explicit interaction state: hover/leave, press/release, activation only on release over the pressed node, focus/blur, and cancellation on window blur.
- Add author components with scoped context and a declarative `view!` macro, keeping the framework free of a built-in component catalog.
- Add semantic theme tokens with resolved interaction states, and deterministic animation with easing and reduced motion that advances on the host clock.
- Add a complete text field policy: placeholder, masking of sensitive values, length and multiline validation with rollback, clipboard commands, and controlled updates.
- Add overlay routing: modal dialogs that trap and restore focus, popovers and menus dismissed by an outside press, tooltips that never take focus, and nested overlays closed innermost first.
- Add managed effects: an update can plan host work, the runtime issues it only after the turn resolves coherently, and its completion returns as a later command with the operation identity. Stale completions are discarded.
- Add deferred scheduling on the runtime clock, quiescence queries, and a headless host that performs effects from queued results and runs to quiescence without real time.
