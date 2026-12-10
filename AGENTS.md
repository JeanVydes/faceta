# Working in Faceta

Read the [architecture](docs/architecture.md) and [roadmap](docs/roadmap.md) before changing crate boundaries. Use the [runtime contracts](docs/runtime-contracts.md) for changes to state, scheduling, diagnostics, or presenters. Use [contributing](CONTRIBUTING.md) for the Git workflow and validation commands.

## Crate and domain boundaries

- Keep `crates/faceta` limited to facade exports, feature wiring, and public API documentation. Implement each capability in the crate that owns it. Keep third-party platform types behind the corresponding adapter.
- Keep the core independent of GPU, window, terminal, IPC, and platform text dependencies. Keep the component-agnostic style vocabulary and shared geometry values in `faceta-style`, and spatial intent plus solving in `faceta-layout`. Core owns node descriptors, semantic identifiers, and dispatch contracts. Desktop, terminal, and headless consume the same control contract. Native input, accessibility requests, agent commands, and headless tests use the same action dispatcher.
- Impose no widget catalog from the framework. A control is an application- or library-defined composition of nodes, layout, style, and semantics. Shared primitives belong in `faceta-core` only when several independent compositions need the same behavior. Optional control libraries, such as `faceta-components`, are separate crates that keep their own role namespace and depend on core, style, and layout, never on a presenter.
- Direct dependencies from the consumer to the domain owner. Presenters depend on shared control contracts. Inspection depends on published runtime observations and commands. Keep desktop and terminal independent of one another. Run `cargo xtask verify` when changing the graph.
- Organize modules by domain and behavior first. Give each file and type one coherent responsibility and one reason to change. Split unrelated behavior out of large files, functions, structs, and traits. Roughly 300 lines in a file or 40 in a function is a prompt to review cohesion. Keep small, tightly coupled concepts together where that improves readability.
- Keep APIs private by default. Use `pub(super)` or `pub(crate)` where the consumer lives inside the crate. Expose public types for deliberate cross-crate contracts. Give directories domain names such as `focus`, `editing`, or `damage`. Avoid `utils`, `helpers`, `misc`, and catch-all shared crates.
- Preserve node generations, logical revisions, capability validation, and dirty tracking by phase. Measure layout, paint recording, rasterization, and frame submission separately. Keep Web outside the initial roadmap and implementation crates private until the registry strategy is decided.

## Runtime invariants and diagnosis

- Model every lifecycle with legal transitions explicitly. Use named states, events, and outcomes. Keep one owner for the transition and put each state's required data on that state. Derive convenience flags from the owner. Use exhaustive matches for owned enums and test rejected transitions, stale events, and teardown.
- Keep independent lifecycles independent. Ordinary flags and optional values are appropriate when they do not encode a pending step or a hidden transition. Prefer a local enum and transition function. Introduce typestate only when a real API boundary benefits from compile-time ordering.
- Put each mutation under one owner. Commit state and the logical revision coherently. Run managed effects after commit and return results through typed commands. Document failure semantics where an operation can stop part way through.
- Define the ordering, capacity, and overflow behavior of each queue. Carry the intended lifetime on work that can outlive its owner. Test stale completions and dropped presentation revisions where applicable.
- Add causal diagnostics at the boundary that can explain the work. Connect a command, its revision and its presentation using typed IDs. Keep observation independent of scheduling and redact sensitive data before publishing diagnostics.
- Prove behavior through the normal entry point. Use deterministic replays for ordering bugs, an uncomplicated reference for incremental results, and work counts for hot-path regressions. Record durable changes to ownership, compatibility, or dependency direction near their contract.

## One source of truth across crates

- Give every shared type, constant, vocabulary, validation rule, state transition, and algorithm one canonical owner. Before adding a definition, search the workspace and the relevant upstream APIs for an existing one.
- When a second crate needs a struct or enum, use the original definition. Put it in the lowest domain crate that naturally owns its invariants. Import it from that owner in implementation crates. The facade may re-export the original type as part of the public API.
- Keep constructors, validation, and behavior with the owning type. Adapter-specific behavior belongs in the adapter. Use conversions or an extension trait when that behavior needs capabilities from a higher layer.
- Preserve the dependency direction when moving a contract. If reuse would introduce a cycle, move the contract and its pure behavior to the correct lower layer or remove the unnecessary dependency. Introduce a crate for an independently meaningful contract with a clear owner.
- Give each wire shape one typed definition shared by the encoder and decoder. Reuse domain types when their semantics, lifecycle, and compatibility obligations match. Introduce a separate transport or view projection only when representation, security, or versioning genuinely differs. Keep explicit conversions at that boundary and document the difference.
- Reuse upstream types inside adapters when they already express the needed contract. A repeated literal with domain meaning belongs with its owner. An intentional copy required by tooling, such as the license in the Cargo package, must be checked against its canonical source.

## Types and serialization

- Model closed sets such as actions, states, commands, roles, and error causes with enums. Parse external strings at the boundary and use exhaustive matches for locally owned enums. Use `#[non_exhaustive]` on public contracts that are deliberately extensible.
- Use `bool` for independent yes-or-no properties. Use an enum when switches represent one mode or permit invalid combinations. Validate IDs, paths, revisions, offsets, and units at their boundary. Introduce a newtype when it enforces an invariant or prevents mixing domains or units.
- Preserve plain strings for free-form text and genuinely open names. Treat absence with `Option` and failure with `Result`. Use typed props, events, requests, responses, and configuration. Reuse a suitable enum, struct, or standard type before introducing another similar representation.
- Use Serde derives for owned schemas. Keep `serde_json::Value`, `json!`, and string-keyed maps out of known shapes. If an external extension truly supplies an unknown payload, prefer a narrow borrowed representation such as `RawValue`. Isolate decoding at the boundary, give any lint exception a concrete reason, and validate before handing data to the core.
- Build paths and commands with `Path` and `Command`. Use serializers and upstream parsers for structured formats. Keep each canonical textual representation in one place. A local formatter is enough for simple output.

## Errors and runtime safety

- Use specific, typed errors with the facts a caller needs. Reuse upstream errors where that preserves the right contract. When adding domain context, retain the original error as its source. Use `?`, standard conversions, or a small `map_err` where the context becomes known.
- Recover only at the boundary that can retry, report, or choose a valid fallback. Report an unrecovered error once at the CLI, host, or protocol boundary. Preserve source chains and avoid duplicate logs. Use a typed semantic error for actions an agent can recover from.
- In implementation and test setup, avoid `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, and `unimplemented!`. Prefer checked access, fallible APIs and exhaustive matching. Handle out-of-range indices, invalid UTF-8 boundaries, borrow conflicts and arithmetic failure where inputs can trigger them. Reserve assertion macros for test expectations.
- Treat lint suppressions as narrow, documented exceptions. Avoid error strings and boxed dynamic errors in reusable library contracts. Keep unsafe code denied by default. If a leaf adapter genuinely requires it, isolate the safe wrapper and document the safety invariant.
- Keep IO, blocking waits, serialization, and readback off UI and rendering loops when the host supports asynchronous work. Bound queues and propagate cancellation and lifecycle errors through the owning API.

## Reuse, traits, and macros

- Prefer straightforward code with domain names, ordinary control flow, borrowed values, and minimal duplication. Share behavior that has the same invariant and reason to change. Avoid look-alike types, forwarding layers, unused abstractions, and clones added only to bypass a poorly placed borrow.
- Use focused traits for real substitution and shared behavior, especially host services, presenters, data access, and test doubles. Give traits names from the domain. Prefer generics or `impl Trait` for static dispatch and use `dyn Trait` when selection or heterogeneity happens at runtime. Reuse standard traits such as `TryFrom`, `Display`, and `Write`.
- Use derive and declarative macros when they keep related declarations in sync or give a clearer public syntax. Keep macro inputs typed, names hygienic, and caller expressions evaluated once. Document exported macros with examples. Reach for a procedural macro when an existing derive or a small `macro_rules!` implementation cannot express the contract cleanly.

## Documentation and tests

- Rustdoc is mandatory for public crates, modules, types, functions, trait contracts, and macros. Document behavior, units, ownership, invariants, and revision or platform semantics when relevant. Include `# Errors` or `# Safety` where the contract calls for them, and runnable examples for non-obvious entry points. Keep private comments focused on constraints and decisions the code cannot express.
- Keep test sources in `tests/<domain>/`. Use integration tests for public behavior. A test that must reach private implementation can link to a separate file under `tests/<domain>/` with a test-only module declaration. Keep test bodies out of production files. Colocate fixtures and reusable setup with their owning test domain.
- Test behavior at the narrowest boundary that reproduces the issue. Use the production types and actions in fixtures. Raw wire fixtures are useful for malformed-input and compatibility tests. Prefer virtual clocks, explicit revisions, and deterministic inputs. Compare logical outcomes across hosts and check geometry or output with backend-specific assertions.
- Run formatting, Clippy, tests, and Rustdoc before handoff. When changing crate dependencies or presentation features, run the workspace guard and the facade feature checks from [contributing](CONTRIBUTING.md). Describe unverified checks accurately and keep the change scoped to its domain.
