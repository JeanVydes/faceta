# Reactive dependencies

Maintain one authoritative dependency model.

Dependency tracking identifies affected computations. Component evaluation produces view intent. Reconciliation compares effective properties. Presentation invalidation determines downstream work. Do not conflate these phases.

Dependency registrations have the lifecycle of their owning computation. Dynamic dependency changes remove obsolete registrations. Removed components release subscriptions. Batch related mutations coherently. Prevent uncontrolled reentrancy and unbounded dependency cycles.

Memoized evaluation must agree with reference evaluation.

Count actual component evaluations independently of dirty nodes.

## Choosing a mechanism

The mechanism must integrate with the existing single-writer command and commit model. Candidate approaches were evaluated before implementation:

- **Fine-grained signal runtime.** Powerful, but introduces a second mutation path besides admitted commands and requires owning reentrancy rules across the whole framework.
- **Keyed component instances with explicit invalidation.** Every component instance has a stable identity and declares the state projections it reads. A projection carries a version; mutating it marks exactly the instances that read it.
- **Versioned state projections.** The read side of the previous option: state is exposed through typed projections that record readers instead of exposing the root state to every body.

The selected mechanism and its concrete representation are recorded in a follow-up decision record once the implementation is verified.
