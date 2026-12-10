# Implementation progress

Tracked ledger for the architecture completion initiative. Each entry names the actual source location, the invariant it violates, the expected behavior, its implementation owner, how it is verified and its current status.

Status values: **open**, **in progress**, **resolved**.

| # | Location | Violated invariant | Expected behavior | Owner | Verification | Status |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | `crates/faceta-inspect/src/server.rs` notification path | Every mutation requires `Capability::Mutate` (ADR-0011) | A notification is admitted and authorized exactly like a request | faceta-inspect | `runtime/authorization.rs::notifications_cannot_bypass_mutation_authority`, `notifications_share_the_request_admission_path` | resolved |
| 2 | `crates/faceta-inspect/src/server.rs` receipts | An operation id names one operation only with its canonical request identity | Conflicting reuse is rejected; duplicates replay the retained outcome | faceta-inspect | `runtime/authorization.rs::conflicting_reuse_of_an_operation_id_is_rejected` | resolved |
| 3 | `crates/faceta-inspect/src/server.rs` receipts | Retention is bounded, including at zero capacity | Zero capacity retains nothing and never grows | faceta-inspect | `zero_receipt_capacity_retains_nothing_and_stays_bounded`, `receipts_are_evicted_in_admission_order` | resolved |
| 4 | `crates/faceta-inspect/src/server.rs` deadline | An expired deadline must not allow an effect before reporting expiration | `Expired` is returned before the operation runs | faceta-inspect | `an_expired_deadline_is_rejected_before_any_effect` | resolved |
| 5 | `crates/faceta-inspect/src/codec.rs` parser | Untrusted input is bounded in actual work | Deeply nested frames are rejected without exhausting the stack | faceta-inspect | `compat::rejects_pathologically_nested_frames_without_overflowing_the_stack` | resolved |
| 6 | `crates/faceta-core` action admission | Stale handles and foreign revisions are rejected | Removed controls and foreign revisions produce a typed rejection | faceta-core | `a_node_bound_action_from_a_removed_control_is_rejected`, `a_foreign_runtime_revision_is_rejected` | resolved |
| 7 | `crates/faceta-core` component evaluation | A local change must not reevaluate unrelated component bodies | Memoized component scopes skip unrelated bodies, counted honestly | faceta-core | `crates/faceta-core/tests/evaluation/` | in progress |
| 8 | `crates/faceta-desktop/src/invalidation.rs` | A paint-only change performs zero layout calculations, and counters must not claim reuse the solver did not provide | Layout is retained across revisions and only invalidated inputs are re-solved | faceta-layout / faceta-desktop | `faceta-desktop/tests/layout/` incremental vs reference | open |
| 9 | `crates/faceta-desktop/src/layout.rs` scroll and clipping | Shared spatial intent lives in its owner | Scroll translation and clipping live in `faceta-layout`, reused by presenters | faceta-layout | Shared fixture across desktop and terminal | open |
| 10 | `crates/faceta-render` raster path | `rasterized` counts only actual rasterization | Raster groups are reused on a valid key, or the counter stops claiming rasterization | faceta-render | `faceta-render/tests/render/incremental.rs` | open |
| 11 | `crates/faceta-render/src/cache.rs` | Caches are bounded by actual cost | GPU caches are bounded by bytes, not entry count | faceta-render | Capacity test with varying entry sizes | open |
| 12 | `crates/faceta-layout` measure contract | One measurement contract per domain | Image aspect ratio is honored for both backends | faceta-layout | Layout test with an aspect-ratio box | open |
| 13 | `tools/xtask` | Architecture constraints are executable (ADR-0020) | Feature isolation, source ratchet and dependency graph are checked | xtask | `cargo xtask verify` | in progress |
| 14 | `crates/faceta/examples/reference/main.rs` | One shared application definition for every backend | Desktop, terminal and headless consume the same app | faceta (examples) | Cross-backend scenario | open |
