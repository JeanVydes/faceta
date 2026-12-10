# Working in Faceta

## 0. Mission

Faceta is a native, renderer-independent, agent-native interface framework.

Optimize for correctness, semantic consistency, architectural integrity, type safety, performance and minimal necessary complexity. Do not optimize for the amount of code produced.

The framework provides primitives. Applications and component libraries compose behavior from those primitives. Desktop, terminal and headless presentations consume the same portable application model. Programmatic inspection and control are first-class capabilities.

## 1. Required reading

Before changing a subsystem, read `ARCHITECTURE.md`, the applicable normative document under `architecture/`, relevant decisions under `architecture/decisions/`, `CONTRIBUTING.md`, existing public API documentation and the relevant implementation and regression tests.

Search the repository and applicable upstream dependencies before introducing a new type, trait, function, macro, constant, schema or abstraction. An implementation assignment does not authorize independent architectural redesign.

## 2. Architectural ownership

Every semantic concept has exactly one authoritative owner. Every mutable state has exactly one mutation authority. Every lifecycle has exactly one transition owner. Every shared invariant has one canonical implementation.

Do not duplicate a concept because importing its existing representation is inconvenient. Move a shared contract to its correct owner when necessary. Do not introduce dependency cycles to facilitate reuse, and do not create a generic shared crate merely because two modules need the same type.

A new crate requires a meaningful independent dependency, platform, lifecycle or distribution boundary.

## 3. Project boundaries

Faceta provides: application runtime, component composition, retained semantic views, identity and lifecycle, portable interaction, text primitives, layout and visual primitives, presentation backends, inspection and programmatic control, accessibility, and deterministic verification.

Faceta does not provide: a general-purpose AI agent runtime, an inference SDK, an application-specific state model, a mandatory widget hierarchy, a general-purpose distributed execution framework, a networking framework unrelated to interface control, or business logic for applications.

Do not move application policy into the framework to simplify one example.

## 4. Core independence

The portable core must not depend on GPU APIs, native window APIs, terminal APIs, platform accessibility implementations, IPC implementations, platform-specific font engines or concrete presentation backends.

Desktop and terminal remain independent of each other.

Headless must not require a GPU or display server unless an explicitly selected optional capture capability requires one.

Optional component libraries consume the same public primitives available to external applications.

## 5. Single source of truth

Before adding any definition, determine whether its semantic owner already exists. Reuse original definitions through direct imports; the facade may re-export existing definitions.

Do not create look-alike types with identical meaning, and do not maintain manually synchronized representations of node identities, semantic paths, actions, revisions, geometry units, input events, layout properties, style values, text ranges, resource generations, lifecycle states or error classifications.

A projection is permitted when representation, security, platform compatibility or versioning genuinely differs. A projection must not become an independently mutable authority.

## 6. Primitives over policies

Implement general mechanisms required by actual consumers. Do not hardcode application workflows into core. A menu, dialog, list, chat message, notification or specialized editor should be expressible through shared primitives and optional component libraries.

Core must not require modification merely because an external library introduces a new control role. Keep known portable behavior typed and genuinely extensible domains open. Do not introduce an extension registry for a concept that is finite and fully owned by the framework.

## 7. Type safety

Use concrete structs and enums for known domain semantics. Use newtypes when they enforce an invariant or prevent accidental mixing of domains: runtime identity, node identity, node generation, logical revision, presentation identity, resource generation, command identity, operation identity, text revision, coordinate units, text offset units.

Do not wrap every primitive solely for stylistic consistency. Use plain strings for free-form text and genuinely open names, `Option` for legitimate absence and `Result` for fallible operations. Do not encode distinct semantic states using undocumented strings or integer sentinel values. Prefer types that make invalid states unrepresentable.

## 8. Enums and state machines

Use closed enums for genuinely finite, framework-owned domains. Use exhaustive matches for locally owned lifecycle states and events; do not add catch-all branches that silently ignore newly introduced states. Use `#[non_exhaustive]` deliberately for public contracts that must permit future extension, not indiscriminately.

A boolean is appropriate for an independent binary property. Use an enum when several switches represent mutually exclusive modes or permit invalid combinations. Do not construct lifecycle state from several independent status flags; state-specific data belongs to the corresponding state's payload.

Use typestate when an actual API boundary benefits from compile-time sequencing, not for every local transition.

## 9. Constructors and validation

Use private fields when a type owns an invariant. Expose checked constructors or standard conversion traits, preferring `TryFrom`, `FromStr` and appropriate standard traits. Parse and validate external input once at its owning boundary; do not repeatedly parse already validated identifiers.

Deserialization must preserve constructor invariants. Do not expose public struct fields that permit arbitrary invalid construction when the type promises validation. Do not introduce builders for small types whose constructors already express their requirements clearly; use builders when optional configuration is substantial.

## 10. Function signatures

Express meaningful ownership and requirements. Prefer borrowed inputs when ownership is unnecessary and ownership transfer when the operation logically consumes a value.

Do not clone values merely to satisfy the borrow checker. Do not introduce lifetime complexity to avoid a demonstrably negligible copy. Avoid excessive positional arguments; group related parameters into a cohesive existing domain type. Four or five independent parameters are a prompt to inspect the contract, not an automatic requirement to introduce another struct.

Do not use boolean arguments to select unrelated execution behaviors; use explicit methods or typed modes. Avoid returning large tuples whose elements represent independently meaningful domain concepts.

## 11. Traits

Use standard traits before defining custom ones. Introduce a custom trait only when it represents a real substitution boundary, shared behavior across independent implementations, a meaningful platform adapter contract, an external effect boundary, an established extension point or an independently testable service contract.

Do not create a trait for every concrete struct, and do not create interfaces solely to make a dependency mockable. Prefer a concrete function when behavior has one implementation and no independent substitution requirement. Use static dispatch when the implementation is known at compile time and the abstraction stays understandable; use `dyn Trait` when runtime selection, heterogeneity or object-safe extension requires it.

Avoid pervasive generic parameters that propagate implementation details. Do not introduce broad host traits with dozens of unrelated methods; separate independent capabilities when callers should not possess all of them.

A trait must document ownership, input invariants, output guarantees, error semantics, threading requirements, lifetime expectations and cancellation or shutdown behavior where relevant. Do not use default methods to hide an unsupported operation behind a silent no-op.

## 12. Macros

Prefer ordinary Rust functions, methods and types. Use `macro_rules!` when it eliminates genuine repetitive definitions or guarantees related declarations stay synchronized. Do not build a macro-based framework inside an already functioning framework.

Macros must preserve type checking, evaluate caller expressions only as required, use hygienic names, produce understandable diagnostics, and avoid hidden allocation, expensive work, hidden mutation authority or undocumented control flow. Public macros require Rustdoc and executable examples.

Use existing derive macros before creating custom procedural macros. Introduce a procedural macro only when a concrete public API or code-generation requirement cannot be expressed cleanly otherwise. Do not create a proc-macro crate speculatively. A declarative UI macro is syntax over the canonical component model, not another component runtime.

## 13. Components and composition

Components compose portable primitives. Do not implement special renderer branches for every control type. Prefer shared node descriptors, actions, visual properties and spatial intent.

Component state belongs to a defined component or application owner. Component identity must not depend on memory addresses or transient rendering positions. Components may expose typed properties, messages and action bindings. Avoid universal component objects carrying arbitrary state, arbitrary methods and unrelated services. Do not require inheritance to create a custom component. The optional component library must not receive privileged access to core internals.

## 14. Reactivity

Use one authoritative reactive dependency mechanism. Do not introduce separate state systems for components, rendering, inspection and effects.

Dependency tracking must have explicit ownership and teardown. Do not permit stale subscriptions to retain removed components. Do not silently allow cycles or unbounded recomputation. Keep state mutation distinct from component evaluation. Component evaluation must not directly perform external side effects. Memoization must preserve the same semantics as uncached evaluation. Do not treat an unchanged value as proof that no computation occurred; measure actual component-body evaluations.

## 15. Serialization and schemas

Serialization is a boundary concern. Use Serde for persisted and externally exchanged representations, and Schemars for public machine-readable schemas where required by inspection requests and responses, semantic action parameters, custom action declarations, replay formats, public configuration or structured diagnostics.

Do not derive serialization or schema traits indiscriminately on internal runtime objects. Known structured data must not use arbitrary JSON values as its canonical internal representation; use `serde_json::Value` or `RawValue` only at genuinely open boundaries.

Every dynamic payload must have a named owner, a validation mechanism, a maximum supported size, defined compatibility semantics and explicit error behavior. Generate public schemas from their authoritative Rust representations; do not maintain competing handwritten schemas. Schemars generates schemas; it does not validate input against them. Use an established validator for genuinely dynamic schema-defined payloads and do not permit uncontrolled external schema reference retrieval. Do not duplicate domain types merely to obtain a derive implementation.

## 16. Public API design

Keep APIs private by default. Use `pub(crate)` and `pub(super)` where appropriate. Public visibility requires a deliberate external or cross-crate contract. Do not expose internal implementation details solely because another module currently accesses them. Do not export half-implemented abstractions as stable capabilities.

The facade must expose the intended portable application API. Implementation crates may expose deliberate adapter contracts. Do not leak platform-specific implementation types into portable public APIs. Public APIs must document observable guarantees, not implementation aspirations.

## 17. Error handling

Use typed errors at library boundaries. Reuse appropriate upstream errors where their semantics match. Preserve error sources when adding domain context. Use `thiserror` where it eliminates repetitive boilerplate. Use standard conversions and `?` appropriately.

Do not erase errors into strings. Do not use `Box<dyn Error>` as the default reusable library error; an executable composition boundary may aggregate errors when appropriate. Report an unrecovered failure once, at the boundary responsible for presenting it, and do not log the same error at every layer.

Recover only where the caller possesses enough context to choose a valid fallback. Do not silently swallow renderer initialization, layout, IPC, accessibility or effect failures.

## 18. Panic-free production code

Production code must not use `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `unreachable!`, unchecked indexing or panicking assertions for externally triggerable conditions. The workspace lints deny them.

Use checked access and arithmetic. Handle integer overflow, invalid offsets, stale generations, invalid UTF-8 boundaries, invalid dimensions and resource exhaustion explicitly. Use exhaustive pattern matching where possible. Do not claim an operation cannot fail merely to justify an unchecked conversion.

Test expectations may use assertion macros. Do not weaken lints to make implementation easier.

## 19. Unsafe code

Unsafe code is denied by default. Prefer safe upstream abstractions.

If an unavoidable platform boundary requires unsafe code, isolate it in the narrowest owning adapter, explain why safe alternatives are insufficient, document its complete safety invariant, expose a safe wrapper, test the relevant boundary and require explicit architectural review.

Never introduce unsafe code as an unmeasured performance optimization. Do not spread unsafe allowances across the workspace.

## 20. Concurrency and scheduling

Preserve one logical mutation authority. Use ownership transfer, bounded queues and narrow shared state. Avoid broad `Arc<Mutex<Service>>` structures and do not use locks to compensate for unclear ownership. Do not hold a lock across an asynchronous suspension.

Keep blocking IO, expensive serialization and GPU readback away from the interactive execution path.

Every spawned task must have an owner, lifetime, resource bounds, cancellation semantics, completion semantics and shutdown behavior. Do not create detached tasks whose failures cannot be observed. Do not introduce a global executor for local operations without a demonstrated requirement. Do not add Tokio to the portable runtime merely because a host uses asynchronous IO. Keep deterministic runtime scheduling independent of the platform executor.

## 21. Performance

Performance optimizations require a demonstrated workload or cost. Measure before optimizing. Distinguish algorithmic complexity, actual execution work, allocation cost, synchronization, cache behavior, CPU latency, GPU latency, presentation latency and external IO.

Do not claim an optimization because a new cache, dirty flag, counter or memoization type exists. Instrument the actual work boundary. Prefer efficient representations that also simplify ownership. Do not trade clear architecture for speculative micro-optimizations.

Avoid unnecessary full-tree traversals, deep cloning, repeated sorting, repeated string allocation and repeated serialization in hot paths. Do not introduce complex pooling or arena allocation without a measurable reason. Reuse the existing identity arena where its semantics apply.

## 22. Cache ownership

Every cache must document its authoritative source, complete validity conditions, relevant revisions, relevant resource generations, invalidation rules, eviction behavior, capacity, memory cost and recovery after invalidation.

A cache must never become an independent state authority. A missing cache entry must produce correct reference behavior. Do not use a cache key that omits semantically relevant inputs. Do not report cache reuse when computation still occurred. GPU resource caches must have meaningful memory bounds, not only entry counts.

## 23. Rendering correctness

Distinguish logical revisions from presentation revisions. A logical commit does not prove a frame was displayed. A redraw request does not prove successful rendering. A retained scene does not prove retained rasterized pixels. A terminal output diff does not prove incremental cell construction. A dirty node does not prove unrelated nodes were skipped.

Measure each stage independently. Incremental output must agree with the applicable full-reference path. Preserve old and new damage when geometry changes. Preserve correctness across skipped presentation revisions.

## 24. Platform agnosticism

Keep shared semantics portable while allowing backend-specific capabilities and implementation strategies. Do not force graphical interfaces to adopt terminal limitations. Do not emulate graphical semantics in the terminal when a deliberate equivalent presentation is more appropriate. Do not expose platform selection throughout ordinary application logic. Resolve capabilities at deliberate boundaries. Preserve explicit units; do not silently equate pixels, logical lengths, terminal cells or text offsets.

## 25. Resource lifecycle

Resources have explicit owners. Resource generations participate in cache validity where applicable. Audit destruction, cancellation and replacement. Do not retain removed components through observers, closures, effects or resource references. GPU resources must be invalidated when their device generation becomes incompatible. External effects must not revive expired component instances. Bound resources supplied by untrusted input.

## 26. Security

Treat inspection clients, IPC payloads, external resources, custom action parameters and imported documents as untrusted.

Enforce authorization at the canonical action-admission boundary; no alternative request path may bypass capability checks. Do not confuse semantic identity with authorization. Reject malformed, oversized and stale operations before avoidable external effects.

Protect sensitive values from ordinary snapshots, traces, logs, replay and captures. Do not expose credentials, private text or unrestricted application state. Do not automatically expose inspection endpoints publicly. Security-sensitive behavior requires explicit regression tests.

## 27. Dependencies

Add a dependency only when it provides meaningful correctness, functionality or complexity reduction. Before adding one, search existing dependencies, inspect relevant upstream capabilities, and review maintenance status, licensing, security advisories, MSRV, transitive dependencies, platform support and required features.

Prefer the standard library and already selected upstream libraries. Do not implement another layout engine, text shaper, GPU abstraction or general-purpose parser when an existing maintained library provides the required contract.

Disable unnecessary default features. Do not introduce dependency versions independently in several workspace members without justification. Use workspace dependency ownership where appropriate. Do not perform broad unrelated dependency upgrades.

## 28. Module organization

Organize by semantic domain and responsibility. Avoid catch-all modules such as `utils`, `helpers`, `misc`, `common`, generic services or global type collections.

A module must have a coherent reason to change. Prefer approximately 300 physical lines per Rust source file and approximately 40 lines per function as review thresholds. They are not permission to create arbitrary forwarding modules: do not split a cohesive algorithm solely to satisfy a line count. Document exceptional large modules and establish a non-increasing ratchet. Avoid large files containing multiple independent domains.

## 29. Naming

Names must describe domain meaning. Avoid suffixes and prefixes that merely restate implementation categories. Do not use `Manager`, `Handler`, `Engine`, `Service`, `Context` or `Provider` indiscriminately; use them only when they accurately express the responsibility.

Do not distinguish competing representations merely with names such as `New`, `Legacy`, `V2` or `Improved`. Temporary migrations must have an explicit removal point. Use Rust naming conventions and do not abbreviate meaningful domain concepts without a clear established convention.

## 30. Comments and documentation

Rustdoc is mandatory for public crates, modules, types, methods, functions, trait contracts and macros. Document semantics, ownership, invariants, units, revision scope, error conditions, platform limitations and lifecycle behavior. Use `# Errors` and `# Safety` sections where applicable. `missing_docs` is denied workspace-wide.

Comments should explain why a constraint exists or why an implementation is non-obvious. Do not narrate implementation history; history belongs in Git. Do not maintain obsolete implementation alternatives in comments. Do not add comments that restate the next line of code. Public examples must compile or be explicitly labeled conceptual.

## 31. Testing

Test behavior through the actual production boundary whenever practical. Prefer discriminating tests. Do not test trivial getters, derives or compiler-enforced properties without a meaningful regression requirement.

Keep test sources in `tests/<domain>/` with a `main.rs` declaring the domain's modules. Use integration tests for public behavior. Keep fixtures close to their owning domain and test bodies out of production files.

Use deterministic virtual time where appropriate, property-based tests for suitable invariants and fuzzing for externally supplied malformed input where justified. Compare incremental mechanisms against independent reference behavior; do not copy the implementation algorithm into the test oracle.

Distinguish unit tests, public API tests, integration tests, headless conformance, native platform tests, GPU tests, benchmarks and long-running stress tests. Do not claim native platform behavior from headless tests alone.

## 32. No legacy architecture

Correct incorrect internal APIs directly and migrate their callers. Do not preserve obsolete internal designs through permanent adapters, feature flags or compatibility aliases. Do not leave duplicate execution paths after migration. Do not retain dead code for hypothetical future use.

External versioned protocols and documented public compatibility contracts are legitimate boundaries. When changing those contracts, provide an explicit compatibility or migration policy. Do not confuse public compatibility with internal architectural stagnation.

## 33. Architectural decisions

Significant changes require an architectural decision record: changing crate boundaries, replacing the reactivity model, introducing new mutation authorities, changing identity semantics, changing public protocol formats, replacing layout or rendering foundations, introducing unsafe platform code, adding a new execution environment or introducing a new major dependency.

A decision must record alternatives, rationale, consequences and verification. Do not change architecture documentation merely to justify an implementation that violated it.

## 34. Verification gates

Use `cargo xtask` as the authoritative verification entry point. Required checks include formatting, compilation, Clippy, unit and integration tests, Rustdoc, feature isolation, dependency graph validation, MSRV, dependency advisories and licenses, generated schema freshness, source growth checks, conformance and performance regression checks where applicable.

Do not introduce independent verification scripts with conflicting definitions of success. Do not suppress failing checks. Do not claim a check passed if it was not executed.

## 35. Git discipline

`main` is the sole permanent integration branch. Use short-lived branches for coherent objectives. The orchestrator owns shared contracts, remote integration and pull requests. Do not create a remote branch for every subagent. Commit coherent checkpoints and preserve accepted work remotely in the authorized integration branch.

Do not merge unverified changes. Do not force push or use destructive resets as routine recovery. Verify that historical work is preserved before deleting a branch.

## 36. Completion

Before claiming completion: confirm ownership, confirm the absence of duplicate mechanisms, review public APIs, error paths, lifecycle and resource bounds, execute applicable verification, measure claimed performance improvements, record remaining gaps, record the exact commit and preserve the continuation point.

A feature is complete only when its behavior is implemented and its applicable guarantees have evidence. A type declaration, TODO, roadmap item or passing superficial test is not implementation. Correctness, coherence and maintainability matter more than implementation volume.
