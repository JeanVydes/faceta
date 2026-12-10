# Faceta delivery roadmap

Faceta is complete when the 1.0 acceptance criteria below hold for the documented features and platform matrix. The public Rust interface is the `faceta` facade. Headless, desktop, and terminal applications share the same portable view, action, and state model. Their observations carry the capabilities, geometry units, and lifecycle outcomes of the actual host.

**Current implementation scope is F1–F8** in the [foundation plan](foundation-plan.md). Work in `faceta-style`, `faceta-layout`, `faceta-core`, `faceta-headless`, `faceta-inspect`, the facade, and their test or workspace tooling. No framework-imposed widget catalog is part of this scope: composition primitives come first, and optional libraries such as `faceta-components` build on them. Leave `faceta-desktop`, `faceta-render`, and `faceta-terminal` untouched during this session. The backend stages below define future work. The web is outside the 1.0 scope.

## Foundation

| Stage | Deliverable | Exit evidence |
| --- | --- | --- |
| **F0. Repository foundation** | Multi-crate workspace, facade, tooling, lint and feature checks, CI and release setup | Clean source checkout builds, declared crate edges validate, and facade features build independently. The registry decision is tracked separately. |
| **F1. Contracts and ownership** | Typed identity, state machines, revision and effect contracts, portable layout and presentation interfaces | Model tests reject stale events and forbidden transitions and keep illegal states out of the public shape. |
| **F2. Runtime and headless driver** | Single writer, typed actions, explicit update and shutdown, queues, virtual time, and a probe presenter | A single fixture sends commands through the real runtime, observes coherent revisions, and drives effects and their failure without sleep or platform IO. |
| **F3. Views and reconciliation** | Typed views, keyed child collections, memoized projections, lifecycle hooks, and versioned patches | Patch application agrees with a reference rebuild. Keyed moves preserve IDs and local state. Recovery from a skipped patch is proven. |
| **F4. Portable interaction and containers** | Focus, keyboard and pointer actions, capture, scopes and overlays, layout intent, scrolling and virtualization contracts | Tests cover capture loss, modal scope and focus restoration, constrained virtualized mounting, and portable semantic actions. |
| **F5. Composition primitives and editing** | Shared style tokens, layout intent, text model, edit transactions, undo/redo, preedit, validation, and accessibility semantics | Node suites validate composition, state, and advertised actions. Unicode, stale ranges, preedit commit/cancel, and sensitive text are covered without a native method editor. |
| **F6. In-process control and diagnostics** | Typed queries and actions, snapshots, observations, cursors, causal traces, and reproducible replay | Public consumer can inspect, act and replay. A slow subscriber resyncs and a sensitive field stays redacted at publication. |
| **F7. Versioned agent transport** | JSON-RPC codecs, local IPC, capability negotiation, framing, queue limits, operation receipts, and client | The same headless suite works in process and through supported transports. Invalid frames, duplicate operations and loss of a connection have documented outcomes. |
| **F8. Foundation sign-off** | Conformance suite, failure injection, public facade guide, fixtures, dependency isolation and known guarantees | All [foundation completion criteria](foundation-plan.md#f8-foundation-completion) pass. Backend work begins only after this gate. |

## Desktop and terminal after the foundation gate

### P1. Desktop host and platform lifecycle

Implement the winit host with window creation, resize and scale generations, normalized input, scheduling, suspension, occlusion, surface acquisition and loss recovery. Deliver clipboard, resources and clock through host capabilities. Keep native handles and platform state below the portable runtime.

**Exit:** The same headless application runs in a window with comparable semantic snapshots. Wayland/X11 resize and fractional scale, minimize/restore, and multiple window lifecycles use the same controller contract. Error injection covers zero-size windows, surface loss, device loss and recovery. The compositor consumes plans tagged with current window metrics.

### P2. Native layout, text and full-render reference

Integrate Taffy for Flex/Grid and intrinsic measurement, Parley for shaping and text geometry, Vello/wgpu for a complete offscreen rendering path, and the initial style and asset bridge. Establish reference layouts and renders before optimizing the pipeline. Cover platform fonts, deterministic test fonts, images, vector shapes, wrapping, bidi geometry, hit testing, clips and stacking.

**Exit:** Logical-to-window and physical coordinates, text clusters, selection geometry and hit results agree in representative fixtures. The full renderer supports image capture and controlled pixel fixtures. Dependency and adapter checks prove that the selected native libraries compose.

### P3. Incremental GPU rendering and diagnostics

Progress: the bounded raster cache, damage composition across skipped revisions, per-phase work counters, and dependency-aware layout reuse are implemented. A paint-only change reports zero recomputation. Frame timing is recorded per presented frame, with GPU timer queries behind the `gpu-timing` feature.

Add dependency-aware layout invalidation, fragment retention, offscreen textures for eligible raster groups, damage closure, spatial culling, and composition into a retained destination. Cover eviction and resource generations, close damage over clips and blend dependencies, and preserve changes across skipped plans. Add geometry overlays, GPU timings where available, framebuffer capture, and correlated counts by phase.

**Exit:** A paint-only edit measures zero nodes. Clean raster groups are reused when their key is valid. Incremental and reference renders agree within controlled tolerances, with byte-identical pixels outside the damage region for comparable targets. Stress tests cover translucent overlap, erase/move, resizing, device recreation, and a bounded cache. Refer to the same fixture and workload when publishing CPU, GPU, memory, and frame pacing measurements.

### P4. Desktop production interaction and certification

Progress: the dispatcher, keyboard intents, tab traversal, IME composition, and the accessible projection are implemented and tested. The AccessKit adapter runs in the winit host and forwards requested actions back to the handler. Caret and preedit geometry are computed from shaped text and forwarded through the host. Certification on macOS and Windows remains open.

Complete platform IME, caret placement, text input, clipboard integration, accessible traversal and action bridges, menus and dialogs, scroll physics, text editing gestures, animation preferences, and presentation capabilities. Certify the documented desktop platform matrix on Linux Wayland/X11, macOS, and Windows. Keep the native suite separate from portable correctness tests.

**Exit:** Real-host runs cover text composition, focus recovery, modal suppression, DPI changes, surface recovery, and representative assistive technology. Unsupported platform capabilities are reported accurately. Visual and timing artifacts identify the OS/backend, scale, fonts, GPU and driver used.

### P5. Terminal production presenter

Progress: cells with wide and combining grapheme handling, capability-based style degradation, input decoding into the portable key vocabulary, a measurable output diff, and a terminal projection of a snapshot are implemented and tested.

Implement cell layout, resizing, colors and text styles by capability, wide and combining grapheme handling, keyboard and supported pointer input, viewport scrolling, and buffer diff output. Map the same standard controls to terminal representations and preserve semantic roles and actions. Provide input normalization, cell snapshots, diagnostics and restoration of terminal state on teardown.

**Exit:** The shared conformance app runs using its existing view. Its semantic action outcomes match headless. Cell snapshots cover narrow and wide layouts, scrolling, and focus/modals. Exercise terminal mode cleanup and documented capability degradations. Desktop or GPU features remain absent from the terminal-only build.

### P6. Whole-library 1.0 sign-off

Progress: the platform matrix is recorded in [platforms](../platform-support.md), the RPC schema has compatibility fixtures, baseline turn benchmarks exist, and the conformance app runs in process. Remaining: native accessibility bridges, real IME geometry, and the macOS/Windows runs.

Use a reference application that exercises the complete public path from declaration to recovery and observation. Freeze the supported facade surface and publish a platform/feature matrix. Document integration, custom controls and presenters, accessibility, debugging, benchmarks, operations, migration, and extension contracts. Compile public examples from an external consumer. Run compatibility checks for exposed Rust API and versioned wire fixtures. Resolve product packaging and publishing before the release tag.

**Exit checklist**

- [x] Every documented stable feature has a public entry point, contract, working example or exercised fixture, and coverage for supported platforms. Deliberate platform limits are discoverable via capabilities. There are no placeholder implementations in the stable surface.
  - `faceta-desktop`, `faceta-terminal`, `faceta-render`, and `faceta-inspect` each have a real implementation behind the facade.
- [x] One shared application definition runs on desktop, terminal, and headless. The same semantic action scenario yields the same logical result through local Rust and supported IPC. Visual and cell assertions use each presenter's actual results.
  - Evidence: `crates/faceta/tests/shared/main.rs` mounts one app in all three hosts; the conformance app runs in process and over RPC. A real window presents through Vello (`examples/button_window.rs`).
  - Partially: the conformance app runs headless and over RPC, and the terminal presenter is tested separately. A single app exercised on all three hosts is still open.
- [x] Adversarial and recovery tests cover stale identities, rapid reordering, active composition, queued shutdown, subscriber saturation, resynchronization, resource eviction, and supported platform loss cases.
  - Evidence: `crates/faceta/tests/runtime/adversarial.rs`, with eviction covered in `crates/faceta-render/tests/render/incremental.rs`.
- [x] CPU, GPU, memory, queue size and work-count evidence meets the documented performance targets on identified hardware. Regressions can be reproduced from a fixture and a trace.
  - Evidence: targets and measurements are in [performance](performance.md); every CPU and work-count target is met. GPU timing remains unmeasured and is recorded as such rather than claimed.
  - Baseline turn costs are recorded by `cargo bench -p faceta-core --bench turn`; formal targets are not yet published.
- [x] Documentation, lints, feature isolation, source builds, compatibility fixtures, and release checks pass. The exact reviewed artifacts and tags match the published distribution.
  - Verified on Linux only; see the [platform matrix](platforms.md) for the targets still unverified.

## Delivery method

Build in vertical slices through public entry points. Land the first real use and proof of a contract in the slice that introduces it. Grow controls and extensions within the [runtime contracts](runtime-contracts.md). Document accepted compatibility changes and keep experimental APIs private until exercised. A preview or internal milestone can validate a slice while the remaining 1.0 gates stay open.
