# Faceta architecture

## 1. Purpose

Faceta is a portable semantic application runtime with native presentation backends and first-class programmatic inspection and control.

Application behavior is defined independently of a particular renderer. Presentation backends own their platform-specific geometry, resources and output. The framework is designed for applications operated by humans, assistive technologies and automated agents.

## 2. Fundamental invariant

The application runtime is the authority for logical state.

Presenters are projections of that state.

Inspection observes published state and submits semantic actions.

Accessibility projects permitted semantic information and submits actions through the same dispatcher.

No presenter, inspection adapter or accessibility adapter independently owns application behavior.

## 3. Architectural layers

### Semantic application runtime

Owns application state, components, state dependencies, retained nodes, identity, actions, command ordering, managed effects, logical revisions, snapshots and patches.

### Presentation primitives

Own the portable visual vocabulary, spatial intent, geometry, layout solving, measurement contracts and resource descriptions.

### Presentation implementations

Own backend-specific measurement, platform event normalization, native resources, rendering caches, presentation geometry, output scheduling, composition and capture.

### Inspection and control

Own queries, observation projections, subscriptions, the versioned control protocol, authorization, operation receipts and replay.

### Component libraries

Compose reusable controls from portable public primitives. They do not own fundamental runtime or renderer semantics.

## 4. Workspace boundaries

| Crate | Responsibility |
| --- | --- |
| `faceta` | Public facade and feature selection |
| `faceta-core` | Portable application runtime and semantic authority |
| `faceta-style` | Component-independent visual vocabulary |
| `faceta-layout` | Spatial intent, geometry and layout solving |
| `faceta-render` | Native graphical paint, raster and composition |
| `faceta-desktop` | Native desktop platform adapter |
| `faceta-terminal` | Terminal platform adapter and cell presentation |
| `faceta-headless` | Deterministic host and verification |
| `faceta-inspect` | Programmatic observation and control |
| `faceta-components` | Optional reusable component library |
| `faceta-icon` | Icon representations and resources |
| `faceta-svg` | SVG ingestion and representation |
| `xtask` | Development and architecture verification |

The dependency allowlist reflects the actual justified domain relationships and is audited against resolved Cargo metadata by `cargo xtask verify`. The normative ownership and dependency rules are in [architecture/ownership.md](architecture/ownership.md).

No presenter may be a dependency of the portable core. Desktop and terminal remain mutually independent. Inspection does not depend on a particular presentation backend. Optional component libraries depend on the portable framework primitives, not backend implementations.

## 5. Application model

Applications declare portable views and handle typed messages. Components have stable semantic identities and explicit lifecycle ownership.

The runtime evaluates affected components, reconciles retained nodes and publishes a coherent logical revision. Component evaluation is read-only with respect to authoritative application state. State changes occur through admitted commands. External effects execute through managed capabilities and return their outcomes through typed runtime events.

See [architecture/runtime.md](architecture/runtime.md) and [architecture/components.md](architecture/components.md).

## 6. State and effects

There is one logical mutation owner. An admitted command is distinct from an applied command, and an applied command is distinct from a completed external effect. An operation's outcome must reflect its actual execution state.

Effects carry causal identity and applicable lifetime information. An effect belonging to a removed or replaced instance cannot silently mutate its successor.

## 7. Identity

Runtime identity, node instance identity, semantic path and collection item identity are distinct concepts. A semantic path locates a logical control. A node identity identifies a particular retained instance. Generations distinguish reused storage slots.

Actions revalidate their target and applicable preconditions before mutation. Reconciliation preserves compatible identities and invalidates incompatible instances. See [architecture/identity.md](architecture/identity.md).

## 8. Reactivity

One dependency mechanism determines which components require evaluation. Reconciliation determines which effective properties changed. Presentation invalidation determines which backend work is necessary. These are separate phases.

A local state mutation must avoid unrelated component evaluation when dependencies permit. A change that affects global layout or presentation may legitimately require broader work. See [architecture/reactivity.md](architecture/reactivity.md).

## 9. Presentation contract

A logical snapshot describes authoritative application state. A presentation consumes a snapshot or revision-bound patch.

Each presentation owns its identity, geometry, viewport, applied revision, resource environment, platform capabilities, rendering cache and submission lifecycle. Presentation observations identify their units and applicable logical revision. A presenter can recover from missed patches by consuming an appropriate snapshot.

See [architecture/presentation.md](architecture/presentation.md).

## 10. Layout

Spatial intent is portable. Measurement depends on the presentation environment. Desktop and terminal reuse shared layout semantics while supplying appropriate measurement functions and units.

Persistent layout state must track its actual dependencies. Intrinsic content changes participate in invalidation. Incremental solving must produce results equivalent to the reference solver. See [architecture/layout.md](architecture/layout.md).

## 11. Rendering

Rendering is incremental where dependencies permit. The pipeline distinguishes component evaluation, reconciliation, layout, text measurement, paint recording, rasterization, composition and platform submission.

Each stage owns its cache and invalidation semantics. An optimization claim must identify the actual avoided work. Damage is calculated against the last presented state. Static interfaces do not continuously redraw.

See [architecture/rendering.md](architecture/rendering.md) and [architecture/performance.md](architecture/performance.md).

## 12. Backend convergence

Desktop, terminal and headless share semantic behavior. They do not need identical visual output. Backend capabilities may justify different visual representations. The same semantic actions must remain available where supported. Unsupported capabilities are explicit.

Do not implement a common-denominator renderer that eliminates native desktop capabilities or efficient terminal behavior.

## 13. Inspection

The inspection API consumes committed observations and submits authorized semantic actions. It must not expose unrestricted application mutation.

Queries are bounded and revision-aware. Subscriptions have explicit retention and resynchronization semantics. Operation receipts preserve known outcomes within a defined retention boundary. Inspection does not require a graphical display.

See [architecture/inspection.md](architecture/inspection.md).

## 14. Accessibility

Accessibility and agent inspection consume a common semantic foundation. Their projections may differ for platform requirements, compatibility and privacy. Native accessibility actions enter the canonical action dispatcher. Sensitive information is not automatically exposed merely because it exists in application state.

See [architecture/accessibility.md](architecture/accessibility.md).

## 15. Performance

Performance is verified through actual work counts and reproducible measurements. Full-reference execution is retained where needed as a correctness oracle. Incremental evaluation, layout, rendering and output must preserve observable correctness.

The framework must remain efficient under streaming, large collections, continuous interaction and long-running sessions.

## 16. Security

Authorization is enforced at shared admission boundaries. Untrusted inputs are validated and bounded. Resources and operations have explicit lifetimes. No alternate input path may bypass the canonical mutation authority. Public inspection requires deliberate host authorization.

See [architecture/security.md](architecture/security.md).

## 17. Extensibility

The core exposes primitives, not mandatory application policies. New controls, styles, semantic roles, actions and presenters should use existing extension contracts. A genuinely new fundamental semantic may require an extension of its owning domain.

Do not introduce a parallel architecture merely to support one new backend or control.

## 18. Evolution

Desktop, terminal and headless are the current implementation targets. Web and mobile remain future presentation targets. Preserve portability without introducing speculative backend implementations.

Architectural changes are recorded in the relevant normative document and decision record. The `architecture/` directory defines subsystem-specific invariants.
