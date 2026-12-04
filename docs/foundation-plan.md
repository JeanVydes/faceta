# Faceta foundation plan

The foundation is the production portable layer for Faceta, exercised through headless and through the control API. Its owning crates are `faceta-style`, `faceta-layout`, `faceta-core`, `faceta-headless`, and `faceta-inspect`. The public facade re-exports their application entry points. This phase uses no window, terminal, text shaping, or GPU implementation. `faceta-desktop`, `faceta-render`, and `faceta-terminal` remain outside its changes.

A real headless application executes the same runtime and node composition a future presenter will consume. A probe presenter may acknowledge logical patches and return controlled geometry for test scenarios. Such results are tagged as synthetic. Actual platform geometry, input fidelity, pixel captures, and terminal cells are presenter acceptance criteria in the [full roadmap](roadmap.md).

## First implemented slice

The [headless counter](../crates/faceta/examples/headless_counter.rs) exercises semantic lookup, activation, a committed observation, and a probe acknowledgement through the facade. The runtime mounts a flat declaration-ordered control projection and preserves compatible handles by semantic path. It publishes whole immutable snapshots, retains bounded causal events, and schedules deferred messages for a later turn. General tree reconciliation, patch deltas, and managed host effects remain in the stages below.

## State machines and ownership

Each machine is local to its domain. Names below describe behavior and may be refined when code is introduced. Keep the state, valid events, invalid outcomes, and emitted effects in the owning module. Test all meaningful transitions, including terminal and stale ones. Use an ordinary flag for an independent property and use the arena's existing state for an object's lifecycle if it already represents it.

| Machine and owner | States and events to model | Invariants and terminal behavior |
| --- | --- | --- |
| Runtime turn and lifecycle, core | Running with a waiting or applying turn, orderly shutdown, stopped, faulted. Admission, apply, commit, stop, and internal fault events. | One active logical update. Callbacks can enqueue later actions. A fault preserves the last coherent snapshot for inspection and rejects further ordinary mutations. Shutdown ends admission and explicitly resolves queued work per its policy. |
| Command receipt, core | Queued, applying, finished with a typed outcome. Admission failures remain separate. | Commands have at most one application in the active runtime. A no-change result can retain the revision. A waiter timeout does not cancel an admitted command. |
| Managed effect, core and host adapter | Planned, issued, finished with a value, failure or cancellation. Completion events carry operation ID and scope. | Issue only after the originating commit. Ignore or reject late results after replacement or cancellation. Scope app-level work separately from widget-owned work. |
| Retained identity, core arena | Occupied slot with a generation and retired slot available for reuse under a new generation. Build staging may own data before mounting. | Published parentage, semantic paths, and IDs agree. Reusing a slot cannot validate an old handle. A compatible keyed reorder keeps the same identity. |
| Focus and capture, core | Logical focus scope, focus intent and request outcome, pointer or keyboard gesture ownership. Host focus is an independent observation. | Cancel current gestures and restore eligible focus when their owner disappears or a modal scope becomes active. Stale host observations cannot restore logical focus. |
| Editing and preedit, core | Confirmed document and selection. Active composition carries its session, original range and temporary buffer. Commit, cancel, external replacement and revision conflict are events. | Confirmed text changes once per accepted edit. Cancel preserves the confirmed document. Ignore or reject a late composition commit after focus loss. |
| Patch application and subscriptions, core and inspect | An applied revision, patch acceptance or resync, plus independent subscription cursor state. | A consumer never applies a patch against the wrong base. Cursor expiry requires a snapshot and fresh cursor. An observer cannot slow the runtime update path. |
| IPC session, inspect | Opening, ready with capabilities, closing, closed. Decode, version admission, subscription and disconnect outcomes. | Accept typed commands only for a live session with the required scope. Disconnection releases streams and session resources. Admitted command outcomes follow the declared retention policy. |

Use explicit transitions to emit typed work. A transition can produce no change or reject the input, with the reason explained by its owning domain. Keep execution of host effects and waiting outside the logical update. For Rust matches, prefer exhaustiveness over silently absorbing future owned variants. [Rust match expressions](https://doc.rust-lang.org/reference/expressions/match-expr.html).

## F1. Contracts and ownership

1. **Identity and revisions.** Define Faceta-owned types for window and node identity, generational handles, sibling keys, semantic paths, input sequence, logical revision and presentation identity. Keep runtime identity and developer-facing semantic selectors distinct. Cross-window handles and stale generations fail explicitly. Model that a window may exist with no attached presentation.
2. **Portable vocabulary.** Define precise portable roles, action shapes, input events, style tokens, layout intent and query outcomes. Store the semantic action's payload with its enum case. Separate one logical revision from one presentation observation, and distinguish unrequested, pending, unavailable, and known observations where the distinction affects a caller.
3. **Lifecycle contracts.** Write the transition cases and ownership rules for machines that F2 uses first. Decide whether each recoverable failure preserves the old state, applies a typed no-op, or accepts the change and later reports an effect failure. Allow arbitrary application state through `&mut State`. Its mutation has no automatic rollback. Validate before editing, stage fallible runtime changes, and give an unrecoverable consistency fault an explicit outcome rather than publishing a partially reconciled revision.
4. **Presentation port.** Define Faceta-owned patch, snapshot, observation, and outcome types. A patch includes the expected base and next logical revision. Geometry, coordinate spaces, and capabilities are observations with explicit units; the probe can demonstrate the contract without giving the portable core a layout engine.

**Exit:** Unit fixtures exercise handle replacement, ownership scope, duplicate semantic IDs, illegal transitions, revision conflicts and unavailable observations. The types and Rustdoc define what callers can rely on before feature code consumes the contracts.

## F2. Runtime and headless test host

1. Implement the runtime turn through the public entry point. Admit a request, assign an input sequence, validate it against the current committed state, run the transition, publish coherent changes, return the logical outcome, then issue managed effects. Leave callbacks and user reducers on the owning executor. Route nested work into later turns through the same queue.
2. Add bounded command and effect paths, controlled wakeups and timers, explicit quiescence and shutdown, and tagged outcomes. Preserve command order after admission. Separate an operation's identity from a request or timeout on the transport. Scope cancellation and deduplication to their owner and documented retention.
3. Add the headless host with a virtual clock, deterministic scheduler stepping, controllable results for effects such as clipboard reads, and a probe presenter with controlled capabilities and revision acknowledgements. Tests compare logical snapshots without waits on real time. Provide injected signals for overflow, shutdown, stale completion, and delayed presentation.
4. Expose the first causal trace for command admission, validation, logical commit, effect issue and completion. Use a small fixture with a button and nested action to validate behavior before generalizing the runtime.

**Exit:** A headless integration test drives an action from admission through commit and observes its result. Other tests exercise queue saturation, deterministic ordering, cancellation, an effect failure after commit, and closing a runtime with work pending.

## F3. Typed views, reconciliation and projection

1. Implement owned, typed views with build, rebuild and removal semantics, typed callbacks and narrowly scoped mutation. Support fixed heterogeneous children, optional branches and dynamic keyed sequences. Support explicit type erasure at dynamic extension points.
2. Reconcile using key, type and sibling scope. Moves under the same parent preserve a compatible node. A different type or unsupported move between parents uses a specified replacement policy. Reject duplicate keys within a sibling scope and report their location. Unmount invalidates IDs and cleans up subscriptions, effects, input ownership and semantic indices.
3. Compare effective properties to derive work requests. An unrestricted `&mut State` update may re-evaluate the root view. Use projection-based memoization to skip stable branches and test all dependencies, including context and child order. Record semantic, measure, paint and composition intent at their proper boundaries. The portable runtime emits changes. Each presenter resolves its own work.
4. Publish patch batches for insertion, removal, movement and changes to effective props. Build a simple reference rebuild for shape and semantic equality. Compare incremental semantic output to that oracle while checking stable IDs separately. Prove skipped revision recovery with the probe.

**Exit:** Deterministic keyed reorder, replacement, teardown and no-op tests pass. Seeded mixed operations match reference semantic snapshots. Identical effective props generate no patch. A probe accepting a later snapshot lands on the current tree without mixing revisions.

## F4. Interaction, layout intent and containers

1. Implement typed action routing, command validation, shortcuts, tab order, focus scopes, pointer capture, and keyboard activation. Activate a button through one semantic action whether it was triggered by a shortcut, pointer gesture, accessibility request, or the inspector.
2. Implement portable route, roles and state for dialogs, popovers, menus and overlays. Separate logical ancestry from presentation placement. Restore a live prior focus target and cancel invalid capture when scope, focus, or membership changes. Host focus results are applied as separate observations.
3. Define the shared intent for row, column, Flex/Grid, alignment, constraints, padding, overlay placement, and scrolling. Keep resolved layout outside the portable model. Test clip-aware hit results and coordinate contracts with a probe using injected geometry. Derive availability from capabilities and revision. A presenter supplies real measurement, clips, and viewport changes later.
4. Implement scroll commands and virtualized collection semantics with stable item keys, explicit materialization, overscan and anchor policy. Test with a deterministic size provider. Add shared animation timing and reduced-motion intent where controls need it, driven by the same virtual clock. Keep coordinate interpolation and raster quality in presenter-specific stages.

**Exit:** Nested focus, modal activation, reparent/teardown and capture cancellation are reproducible. A clipped or stale hit is rejected under the specified contract. A virtualized list keeps its intended anchor after insertion or a size correction and stays within its configured materialization budget.

## F5. Composition primitives and portable text editing

1. Finish the composition primitives rather than a built-in catalog. Every piece of an interface is an application-defined composition of nodes, layout, style, and semantics: a button, a panel, a dialog, or an overlay is authored by its owner. Provide the shared building blocks these compositions need, such as flex and grid containers, absolute placement, clipping and scrolling intent, and the semantic descriptors that make a composed control observable. Derive roles, state, labels, and advertised actions from the defining piece.
2. Implement confirmed text and selection, edit commands, range validation on UTF-8 boundaries, grapheme-aware logical motion and deletion, undo/redo, multiline behavior, read-only and validation policies, paste, and controlled value reconciliation. Associate wire offsets with a document revision and specify the unit. Visual caret movement and bidi geometry use information supplied by a future presenter. [Unicode Text Segmentation](https://www.unicode.org/reports/tr29/) and [Unicode Bidirectional Algorithm](https://www.unicode.org/reports/tr9/).
3. Model composition explicitly. Keep preedit separate from confirmed text and preserve the original replacement range. Handle updates, commit, cancel, a stale session, focus loss, and an external replacement during composition. Exercise fake platform composition events through the host port. Protect text values from default snapshots, diagnostics and replay when the widget marks them sensitive.
4. Finish portable style and accessibility contracts. Document token and layout behavior, role naming and available semantic actions, developer-defined style and composition, and configuration fallback by capability. Use localized labels and direction as inputs to composed controls. Platform accessibility bridges and real shaping land later.

**Exit:** Each composition primitive has a typed behavior suite, including enabled, disabled and scope-blocked cases where applicable. Editing fixtures cover combining marks, emoji, RTL logical ranges, undo/redo, preedit commit and cancel, stale changes, redaction, and controlled updates.

## F6. In-process inspection, observations and replay

1. Expose the public Rust client with tree, role and path queries, node snapshots, handles with preconditions, semantic actions, and a revision stream. Add explicit local/host coordinate units to observations and support requests for a minimum revision without waiting on a presentation in the mutation path.
2. Publish field projections and paginated stable snapshots. Include a cursor with each baseline and allow compatible resumption. A stale cursor returns resync information. Keep command results, logical publication, presentation acknowledgements and diagnostics as distinct outcomes backed by the same IDs.
3. Trace why work was invalidated, plans skipped, effects rejected or actions blocked. Keep caller-facing semantic events stable as trace detail evolves. Bound diagnostics and subscriptions and redact before serialization. Use named fixtures, virtual time, normalized actions and controlled results to replay a case; detect and report incomplete recordings.
4. Expose observation capabilities for capture, input and diagnostics. Logical snapshots work across hosts. The headless contract reports absent pixel or cell capture, and tests probe supported/unsupported overlay and geometry behavior without promising actual visual output.

**Exit:** A standalone example using only `faceta` dependencies edits and inspects a form, observes a blocked action, compares causal trace and revisions, and replays the sequence. A stalled observer cannot block the runtime. A redacted snapshot and replay contain no sensitive text values.

## F7. Local agent transport

1. Version Faceta's schema independently of the Rust API and JSON-RPC envelope. Build a typed codec with one source for methods, parameters, results and error mappings. Establish limits, framing, malformed input behavior, request correlation, notifications and JSON-RPC batch behavior. Define a separate ordered operation when strict causality is needed. [JSON-RPC 2.0](https://www.jsonrpc.org/specification).
2. Implement local IPC in `faceta-inspect`, using a platform-specific transport adapter behind a common control port. Plan Unix-domain sockets for Unix and named pipes for Windows. These are standalone, opt-in control transports. Run the full protocol conformance suite against an in-memory transport as well. Keep transport resources and limits off the runtime's mutation executor.
3. Validate capability negotiation and permissions before admission. Use separate permissions for observation, mutation and capture. Bound request size, subscriptions, pending responses and operation receipt retention. Implement request expiry and reconnect/resync behavior, including races between disconnect and action completion. Document where a repeated operation ID can be deduplicated.
4. Ship a usable agent client and sample scripts with a documented method catalog, version and supported transport matrix. Verify round trips through the real dispatcher and retain compatibility fixtures at the first stable schema.

**Exit:** The same semantic suite passes via Rust and through local IPC on each supported target. Tests cover malformed and oversized frames, invalid version, unsupported capability, timeout after admission, duplicated operation, slow observer, and disconnect before and after commit.

## F8. Foundation completion

The foundation gate closes only when all the following are evidenced in a clean checkout.

Managed effects now run only after their turn commits, carry a causal operation identity, and are discarded when their owner is gone. Deferred messages can be scheduled on the runtime clock, and the headless host runs deterministically to quiescence.

Current state: the portable pieces of F1–F7 are implemented and tested through the facade, and [`conformance`](../crates/faceta/examples/conformance.rs) runs the shared script in process and over RPC. The boxes below stay open until their remaining evidence lands: patch application against a reference rebuild, probe geometry, virtualized collections, scroll commands, pagination cursors with field projections, replay comparison against recorded receipts, Windows named pipes, and the clean-checkout run on every platform.

- [x] Public crate usage, event ordering, failure outcomes, identity, teardown, snapshots, schema versioning, and dependency directions are documented and tested.
- [x] All implemented lifecycles have explicit states and transition tests for success, no change, rejection, stale input, and shutdown where applicable. No published snapshot can observe a partial transition.
- [x] The portable composition primitives and edit model have exercised behaviors for the declared scope. No documented foundation operation uses a placeholder implementation.
- [x] A conformance application, using only the facade, runs with the headless host and a probe. A single command script performs the same logical actions in process and over IPC. It opens a modal, checks focus and capture, edits Unicode text, handles a stale command, responds to queue or subscription backpressure, and exits cleanly.
  - Evidence: `crates/faceta/examples/conformance.rs` and `crates/faceta/tests/consumer/main.rs`; backpressure is covered by `tests/runtime/stress.rs`.
- [x] Reference tests compare incremental patches with fresh semantic builds. Replay from a fixed fixture reproduces revisions, snapshots, effect outcomes and relevant work counters. Generated inputs and stress scenarios expose no unbounded queue, receipt or trace growth.
  - Evidence: `tests/runtime/patch.rs`, `tests/runtime/diagnostics.rs`, `tests/runtime/stress.rs`.
- [ ] Minimal, headless and inspection builds run without native, renderer or terminal code. Format, Clippy, Rustdoc, unit, integration, feature isolation and platform IPC checks pass. Examples compile from an external consumer at the supported Rust versions.
  - Remaining: only the Windows named-pipe adapter and a clean-checkout run on macOS and Windows are unverified. Everything else passes on Linux with Rust 1.94.1.

Successful foundation sign-off means that the portable model, test host, and agent contract are usable and testable as a complete layer. Final product sign-off additionally requires the presenter and release gates in the [delivery roadmap](roadmap.md).
