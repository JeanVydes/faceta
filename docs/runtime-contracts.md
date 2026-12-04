# Runtime contracts

Use these contracts as acceptance criteria when their runtime phase lands. The foundation already checks crate boundaries, feature builds, lints, and Rustdoc. Runtime tests start with the headless host and extend to the presenters as they become available.

## Explicit state machines

A lifecycle has an owner, named states, accepted events, and a defined transition outcome. Fields that are valid only in one phase belong to that state's payload. Membership in a queue, a missing value, or the combination of several flags must not be the only record of a lifecycle. If an existing typed representation already owns the lifecycle, derive observations from it rather than maintaining a mirror.

- Define and test state/event pairs that change state, leave it unchanged, or reject the event. Use an exhaustive match over each owned state and event enum. A catch-all arm should not silently absorb future states or events.
- A transition validates its preconditions and produces any work as typed effects. Keep IO and awaiting outside the transition and return their results as events. An external completion carries the generation, revision, or operation ID needed to decide whether it still applies.
- Keep orthogonal state machines separate. The focused node, pending platform focus request, and effective focus observation have different owners and may advance independently. Their relationship is explicit at the action boundary. A boolean that represents an independent property stays a boolean.
- Store terminal outcomes for the documented retention period where clients need to query them. Teardown is an explicit transition with cleanup. Late events have a specified rejection or no-change result and cannot revive a terminated operation.

Document each new machine with its owner, transition table, terminal states, effects, and representative invalid sequences. The [foundation plan](foundation-plan.md#state-machines-and-ownership) describes the first machines Faceta needs.

## State, events, and revisions

Keep one mutation owner for each piece of state. The UI runtime sequences application updates and retained control mutations. A presenter owns its native handles, observed focus, and render caches. Workers return typed results. Inspect reads committed snapshots and sends commands through the runtime.

| Boundary | Contract | First proof |
| --- | --- | --- |
| Command admission | Assign an input sequence at the runtime boundary. Revalidate stale targets, focus scope, and expected revisions before mutation. Keep acceptance into a queue distinct from application of a command. | A stale command produces a typed rejection, leaves the logical revision unchanged, and schedules no effects. |
| Logical update | A successful update publishes its model projection, patch and logical revision together. Publish only after the update is coherent. Run runtime-managed effects after commit, and route their results through later commands. | A reentrant action queued by a handler observes the previous update only after it commits. A reader sees a coherent snapshot while a presenter is delayed. |
| Failure during an update | Reject recoverable preconditions before granting mutable state access. If work can fail after mutation begins and rejection must preserve the old value, stage that work or keep explicit undo data. A callback that already mutated arbitrary `&mut State` has no implicit rollback. Document the outcome for each fallible update. | A rejected edit preserves the old text and selection. A failed post-commit effect records its own result with the originating revision. |
| Effect lifetime | Give an asynchronous request a causal ID and the lifetime of its owner, such as a node generation, document revision, or window. Cancel it or discard stale results after replacement or teardown. | A task started by a removed node cannot apply a result to a new node that reuses its slot. |
| Presentation | A patch identifies its base and resulting revision. The presenter advances its own applied revision only when it can consume the patch. Resynchronize from a snapshot on a gap. Identify geometry and hits with a presentation and the revision they observe. | If a presentation skips a revision, its next valid update reconstructs the same projection as a clean rebuild. |

Keep view evaluation read-only with respect to application state, and make layout and painting consume explicit inputs. A platform callback enqueues an action when it needs to change logical state. Process it on the next eligible turn. This gives focus, editor, scroll, and modal interactions one ordering model across IPC, human input, and tests.

### Queue behavior

Define queue limits in their owner and choose the behavior according to the meaning of the message.

- **Mutation commands.** Reject overload before admitting a command. Report acceptance, rejection, or a known outcome to the caller. Preserve ordering for edits and actions that have been admitted. Treat a caller timeout as uncertainty once the command is admitted. Scope any deduplication promise to the lifetime and retention of its operation IDs.
- **Presentation work.** Coalescing may skip intermediate targets. Preserve the net change relative to the last applied revision, including removed content and damage at both old and new bounds. Rebuild the affected presentation if its cached base is invalid.
- **Observers.** A slow consumer gets an explicit gap and a way to obtain a snapshot with a fresh cursor. Its speed does not control UI or frame scheduling. A command result and a presentation acknowledgement are separate events.
- **Background effects.** Track cancellation and terminal outcomes. Choose a retry policy only when the effect contract can tell whether retrying is safe.

## Diagnose through the same runtime

The first headless slice should produce a trace that answers four questions. What arrived, which logical revision changed, which work followed, and why did that work run? Use the original command sequence, logical revision, node ID, and presentation or frame ID where available. Structured diagnostic events can accompany the control protocol. Protocol clients should use typed results and observations for correctness, so changing log detail leaves automation stable.

- Record invalidation causes and distinguish invalidated, visited, recomputed, rasterized, and presented work. Include the first causal change and the relevant dependency when work crosses a subtree boundary. Expose per-phase counts before adding wall-clock budgets.
- Keep traces and history bounded. Enable detailed node tracing on demand. When it is disabled, keep formatting, tree traversal, and snapshots off the frame path. Treat diagnostics as fallible output with their own backpressure policy.
- Produce deterministic reproductions from a named application fixture, terminal or viewport metrics, a virtual clock, input sequences, and host-effect results. Record seeds and controlled resources where used. Replay through the existing command dispatcher and compare resulting logical snapshots or work counts. This permits replay without serializing arbitrary application state.
- Redact sensitive values before publishing diagnostics or snapshots. A redacted recording that cannot reproduce an operation should say it is incomplete. Pixel captures have their own access and redaction contract.

## Correctness and cost gates

Keep the verification closest to the contract being changed.

| Change | Evidence |
| --- | --- |
| Logic or lifecycle | Deterministic tests for the normal path, rejection, stale work, and teardown when applicable. Use the fixed event sequence in a regression test where bugs depend on ordering. |
| Reconciliation or invalidation | Compare incremental output with a simple rebuild oracle using the same inputs. Generate seeded sequences once the reconciler exists. Check identity and dirty-work counts separately from final output. |
| Renderer or cache | State the inputs and revisions that make a cache entry valid. Test expiry, eviction, and recovery. Compare warm-cache and cold-cache output. Record touched nodes or tiles, and benchmark latency or memory on identified hardware when a change affects the hot path. |
| New presenter or control | Run the same semantic action scenario across hosts. Verify native geometry, terminal cells, focus, or accessibility in presenter-specific tests. |
| Feature flag or crate edge | Check the resolved feature graph as well as compilation. Keep the minimal build independent of presenters. A terminal or headless profile should only pull in GPU dependencies when a separate capability explicitly opts in. |
| Public API or wire change | Identify supported callers and compatibility assumptions. Keep one decoder or patch application path. Add compatibility fixtures when the schema is versioned. Record any deliberate migration in the changelog. |

Use stable counter assertions for CI. A paint-only mutation with unchanged metrics should trigger zero layout work. A no-op on a settled runtime should produce no new presentation work. A resident raster layer with a valid cache key should be reused. Absolute frame deadlines depend on the adapter and hardware, so measure those in a repeatable benchmark or platform run.

## Review decisions and slices

Keep durable decisions close to the contract they change. For a change to dependency direction, versioning, ownership, scheduling, or failure semantics, record the decision, its consequence, and how it will be verified. Update an existing architecture section when it is the natural source of truth. Use a focused decision note only when the context would otherwise get lost.

Build each slice through its normal entry point. Start with one observable behavior and its fixture, then add the minimal implementation and diagnostics needed to explain a failure. Introduce a new trait, macro, crate, or service when a concrete repeated contract or boundary requires it. A PR should make its behavior and verification easy to find, including any public API commitment or added recurring work.
