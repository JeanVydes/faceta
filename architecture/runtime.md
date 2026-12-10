# Runtime transactions and lifecycle

The runtime sequences admitted commands under a single mutation authority.

Lifecycle transitions are explicit. Command admission, logical mutation, effect completion and presentation completion are distinct events.

Publish coherent logical revisions only after the applicable state transition and reconciliation succeed.

Arbitrary application callbacks do not receive implicit transactional rollback. `Application::update` receives `&mut State` and is documented as having no rollback: an application validates before mutating.

Managed effects carry identity, causality and owner lifetime. Stale completions are rejected or discarded according to their documented contract.

Queue ordering, capacity and overflow behavior are explicit: admission is rejected before work is accepted, and a mutation command is never silently dropped after admission.

Observers do not control runtime progress.

## Lifecycles owned here

| Lifecycle | States | Owner |
| --- | --- | --- |
| Runtime execution | `Ready`, `Applying`, `Stopping`, `Stopped`, `Faulted` | `runtime::Status` |
| Command | admitted, dispatched, resolved | `runtime::Outcome` |
| Effect | planned, issued, completed, stale | `runtime::Pending`, `Lifetime` |
| Publication | base revision, new revision, patch | `runtime::Commit` |

## Failure semantics

A fault during projection stops publication, retains the last coherent snapshot and cancels queued commands with a typed reason. A turn that mutates application state and then faults cannot roll the state back; the documentation of `Application::update` is the contract for that case.
