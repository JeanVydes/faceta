# Inspection and control

Inspection observes committed snapshots.

Mutations are submitted through authorized semantic actions.

Query results are bounded and revision-aware.

A cursor identifies its observation scope.

Stale or incompatible cursors require explicit resynchronization.

Operation IDs have a documented retention and deduplication scope. Conflicting operation reuse is rejected.

Requests and notifications use the same authorization semantics: there is one admission path, and a notification cannot mutate state that a request could not.

Subscriptions report gaps rather than silently losing coherence.

The transport does not own application state.
