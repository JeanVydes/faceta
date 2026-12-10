# Identity and revisions

Runtime identity, node instance identity, semantic path, logical item identity and presentation identity have distinct meanings.

- A **semantic path** is an address derived from ancestry and sibling keys (`SemanticPath`).
- A **node identity** identifies a retained instance (`NodeId`).
- **Generations** prevent stale references from addressing replaced instances; the arena retires a slot's generation on removal and retires the slot permanently on generation exhaustion.
- A **logical revision** identifies coherent committed state (`Revision`, scoped to one `RuntimeId`).
- A **presentation revision** identifies applied presentation state.

Reconciliation preserves compatible identities across property changes, keyed reordering and compatible parent transitions. Removal invalidates the removed instance and its owned operations.

Never use a revision from another runtime as a valid local precondition. Validate future, stale and foreign references explicitly: a revision precondition compares the full `(runtime, sequence)` pair, and a node handle checks runtime, slot and generation.

A semantic path is an address, not permanent authorization or proof that the original instance still exists.
