# Faceta architecture

## Workspace boundaries

| Crate | Responsibility | Allowed local runtime dependencies |
| --- | --- | --- |
| `faceta` | Public exports and opt-in features | Core, style, and layout, plus optional desktop, terminal, headless, and inspect |
| `faceta-core` | Views and reconciliation contracts, retained node tree, stable identity, transactions, semantic actions, and presentation patches | Style and layout |
| `faceta-style` | Component-agnostic style vocabulary: direction, alignment, lengths, boxes, colors, borders, and resolved visual style | None |
| `faceta-layout` | Layout intent (flex, grid, absolute placement), measurement contract, and a portable solver | Style |
| `faceta-render` | GPU render plans, Vello rasterization, wgpu textures, caches, and damage composition | Core |
| `faceta-desktop` | winit window host, Parley text and IME, accessibility adapter, and surface lifecycle | Core, style, layout, and render |
| `faceta-terminal` | Cell layout, keyboard navigation, terminal input and output, and cell-buffer captures | Core, style, and layout |
| `faceta-headless` | Virtual clock, deterministic test inputs, and headless host | Core, style, and layout |
| `faceta-inspect` | In-process client, queries, subscriptions, capture routing, and optional local JSON-RPC | Core |
| `faceta-components` | Optional component library (buttons, fields, menus, dialogs, lists, display, feedback) composed from nodes | Core, style, and layout |

All runtime crates live under `crates/`. `tools/xtask` is private development tooling. The root manifest shares lints, MSRV and workspace dependencies. `cargo xtask verify` enforces the allowed dependency directions. The scaffold declares dependencies the facade already uses. Implementation crates add their edges when they start consuming the shared contracts.

Shared contracts are defined once by their owning domain. Style owns the visual vocabulary and the geometry values every other crate shares. Layout owns spatial intent, measurement, and solving. Core owns identity, revisions, action contracts, node declarations, and presentation observations. Inspect owns the wire format and converts at its transport boundary when a separate representation is required. Presenters import the original types they consume. The facade re-exports those same types for applications. Core knows namespaced semantic role identifiers and action bindings, but no concrete role vocabulary: the framework imposes no widget catalog, and every application or library defines its own roles and composes its own pieces from nodes. An optional library such as `faceta-components` is one such composition, kept in its own crate.

The facade has no default presenter. Each opt-in feature re-exports its corresponding crate. The renderer has a separate crate boundary so offscreen GPU tests can use it without pulling in a window host when implemented. Core remains independent of every presenter, inspect transport, and platform library. Controls depend on core, so any presenter can render the same control intent without depending on another presenter. Extend the graph when a feature requires a new edge.

The facade is the intended application dependency. The implementation crates are private during development. Cargo needs registry versions for runtime dependencies of a crate published to crates.io, including optional backends, so registry publication remains gated on the [distribution decision](releasing.md). The workspace builds using ordinary Cargo path dependencies. [Cargo's publishing rules](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#local-paths-in-published-crates).

## Authority and data flow

The [runtime contracts](runtime-contracts.md) define explicit state machines, commit, ordering, failure, and observability guarantees. The [foundation plan](foundation-plan.md) defines their implementation sequence and proof.

Application code returns typed views from a state reference and handles interactions through typed actions with `&mut State`. The runtime reconciles views into a retained control tree. The tree owns generational node IDs, explicit semantic paths, properties, and available actions. A keyed reorder preserves compatible instances. Unmounting a node invalidates its ID and ends any interaction owned by that instance. A state callback with unrestricted access can invalidate evaluation of the root view. Comparing effective properties and memoized projections keeps stable branches from creating presentation work.

The runtime publishes an immutable logical revision and, when needed, a batch of presentation patches. The initial patch vocabulary should cover inserting, updating, moving, and removing controls. Include the base revision so presenters can detect a gap and recover from a snapshot. A presenter owns its native handles, viewport, geometry, caches, and effective platform focus. Its reports include a presentation ID, the logical revision observed, and the units of any geometry. Queries can return current logical state while presentation observations are pending or unavailable.

Use a single action dispatcher for physical input, accessibility requests, semantic agent actions, and the headless harness. `faceta-core` owns the portable input router (`Router`, `HitArea`, `hit_areas`): it tracks hover, press, and logical focus, resolves pointer presses against solved boxes, resolves Tab traversal and editing keys from the focused node's bound actions, and emits revision-guarded action requests. Hosts only normalize their native events and reexport the router; an application keeps its domain state and binds messages to actions. Revalidate the target ID, enabled state, focus scope, and operation preconditions at application time. Define effects such as platform focus and clipboard access through host capabilities. Feed completion back through the runtime instead of blocking during a transaction. Agents can wait separately for a committed logical revision and for output submitted by a presentation that supports that milestone.

## Presenters

| Host | Ownership | Partial work and result |
| --- | --- | --- |
| GPU desktop | winit window and input, Taffy layout, Parley text, Vello rasterization, wgpu textures and presentation | Layout constraints and intrinsic sizes determine cache validity. Record dirty fragments, reuse raster textures when valid, compose damaged regions, and report work per phase. |
| Terminal | Cell geometry, keyboard navigation, host input support, text width and a cell buffer | Reuse identity and actions. The presenter projects the parts of a visual style a cell grid can express: per-side borders drawn with box glyphs, inherited backgrounds, rich-text weight and color, and the scrolled viewport of clipping ancestors; shadows, rounded corners, gradients, and images degrade to their nearest flat form, and decorative glyphs fall back to ASCII when the terminal reports no Unicode. A terminal backend diffs the output buffer while measuring buffer construction separately. Expose bounds in cells and capture the resulting buffer. |
| Headless | Virtual time, deterministic inputs, fixtures, and optional GPU offscreen output | Test logical identity and revisions without a display. Add backend-specific measurements only when a presenter is attached. |

Desktop layout propagation follows size and constraint dependencies. A paint-only mutation should produce zero layout computations. Renderers distinguish retained drawing commands from retained GPU pixels. Vello scene fragments avoid recording work, while a texture cache and a compositor under Faceta's control are required to reuse rasterized pixels. Damage includes both old and new bounds. A compositor that skips revisions still covers every change since its last applied output.

Text shares an edit protocol and stable document revisions. Desktop composes IME text with its platform adapter and Parley. The terminal implements the editing operations its input path supports. The control API addresses edits and selection using explicit offset units and document preconditions. Keep password and other sensitive values out of default snapshots. Capture permissions and pixel redaction belong to the presenter and transport contract.

## Inspection and transport

Keep the local Rust control handle independent of IPC. The initial surface is tree, node and action queries, logical snapshots, and a revision stream. Follow with a versioned JSON-RPC transport over a platform-local socket. Use bounded command queues and a resumable or explicitly invalidating event cursor for slow readers. A full snapshot supports resynchronization. Redaction happens before data leaves the process. In-process and socket tests use the same commands and validate the same results.

Presenters expose optional bounds, traces, overlays, and captures. Keep logical mutations and presentation acknowledgements distinct. For example, an action may commit successfully while the native surface is minimized. Traces identify revisions and, where available, frame IDs. Headless tests should prefer these identifiers over timing sleeps.
