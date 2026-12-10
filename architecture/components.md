# Component composition

Components are portable compositions of state projections, semantic nodes, visual properties and actions.

The framework does not impose a widget catalog. Component libraries use ordinary public primitives.

Components expose typed properties and actions. Component identity and lifecycle remain stable across compatible updates.

Application-specific policy remains outside the core. Custom roles do not require modifications to a central catalog: `SemanticRole` carries an open `(namespace, name)` pair and `NodeKind` is an open component-defined name.

Component syntax must not introduce another execution mechanism.

## Granular evaluation

A component's body is evaluated when its declared dependencies change, not merely because the root application view was re-projected. The dependency model is owned by the runtime and documented in [reactivity.md](reactivity.md).

Work counters report component bodies actually evaluated, components skipped, and nodes reconciled. A node that is logically reusable but still processed by a solver is not reported as computationally skipped.
