# Handoff

State of the architecture completion initiative at this checkpoint.

## Integration branch

`refactor/faceta-runtime-renderer-convergence`, pushed to `origin`.

## Completed at this checkpoint

| Commit | Workstream | What landed |
| --- | --- | --- |
| `496d02d` | Constitution | `AGENTS.md` replaced, `ARCHITECTURE.md`, `architecture/*` (17 contracts + 20 ADRs), `CONTRIBUTING.md`, `SECURITY.md`, reconciled `README.md`, roadmap moved to `docs/implementation/` |
| `f361c55` | Documentation | Application, component, presenter and inspection guides; `platforms.md` renamed to `platform-support.md` |
| `754857e` | Runtime / identity | Dependency-aware evaluation (`ViewContext`, `watch`, `memo`, `MemoStore`, `ViewWork`), `Application::compose`, `TraceEvent::Evaluated`, reconciliation counts, `Node<M>: Clone`, and the `faceta-inspect` CLI |
| `0c510ec` | Performance | Recorded baseline environment, binary digests and raw observations; methodology of what each counter proves |
| `72276db` | Rendering | Paint fragment retention (`FragmentKey`, `retain`), cost-bounded `Cache`, removal of the false `FrameWork::rasterized` counter |
| `89bad01` | Layout | Persistent `LayoutTree` over one Taffy tree, `SolveWork` from solver facts, shared `apply_scroll`, desktop `LayoutCache` rewritten with intrinsic inputs, seeded reference-oracle tests |
| `9062f85` | Verification | `cargo xtask verify` enforces the source ratchet and facade feature isolation |
| `5d9735c` | Terminal | Terminal scroll projection uses the shared layout step, with a shared conformance test |
| `c9e4506` | Progress | The tracked ledger |

P0 inspection work (unified authorization, operation identity, deadlines, receipt bounds, bounded decoder) landed with `754857e`'s predecessor branch state; see the ledger for the exact tests.

## Remaining gaps

The tracked ledger is [`progress.md`](progress.md). Open items in priority order:

1. **GPU retained rendering (P4).** `crates/faceta-render/src/gpu.rs` is still 934 lines and still re-records and re-rasterizes the whole scene for every frame. There is no raster-group reuse, no damage-limited composition, and no device-loss recovery. Vello 0.12 exposes no partial-rasterization API; the next step is to document that precisely, split the module by cohesive responsibility, and implement retained-scene reuse plus the best supported composition strategy.
2. **Reference application convergence (P11).** `crates/faceta/examples/reference/main.rs` (1895 lines) and `terminal.rs` (1041 lines) are separate surfaces. They must become one portable application with one shared scenario run through headless, headless-inspection, terminal and desktop.
3. **Virtualization and streaming workloads (P6).** `VirtualList` exists; a large-history workload with bounded mounted nodes and streaming deltas is not yet measured.
4. **Reactive representation ADR (P2).** `MemoStore` is the selected mechanism; a follow-up ADR must record the concrete representation now that it is implemented and verified.
5. **`Fault::UnstableMemo`.** Declared in `faceta-core/src/runtime/lifecycle.rs` but never raised; either raise it on a changed dependency set or remove it.
6. **Platform certification (P9).** Desktop behavior is verified on Linux only. macOS and Windows require native runs, not cross-compilation.
6. **Accessibility (P8).** The AccessKit adapter forwards actions, but native assistive-technology verification and the sensitive-value projection audit remain.
7. **Benchmark suite (P12).** Only three harnesses exist (runtime turn, desktop layout, desktop shape). Streaming, virtualization, resize, theme, focus, agent loops, concurrency and cache-pressure workloads are missing.

## How to continue

```sh
git checkout refactor/faceta-runtime-renderer-convergence
cargo xtask verify
cargo test --locked --workspace --all-features
```

Read `AGENTS.md`, `ARCHITECTURE.md` and the relevant `architecture/` contract before changing a subsystem, and update `progress.md` with the source location, invariant, owner and verification of anything you resolve.

## Environment notes

- `cargo clean` removed the previous 6.8 GiB target directory; the first rebuild is cold and slow.
- GPU tests need an adapter; without one they are reported as skipped rather than silently passing.
- Workspace tests require the pinned toolchain `1.94.1`.
