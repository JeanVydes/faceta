# Ownership and dependency direction

Every domain concept has one canonical owner.

The application runtime owns logical state. The retained tree is a runtime-owned semantic representation. Presenters own backend state and resources. The layout subsystem owns spatial solving. The style subsystem owns portable visual values. The inspection subsystem owns external observation and control representation. Component libraries own their composed controls.

Shared types must be imported from their natural owner. Do not create duplicate contracts to avoid imports.

## Enforced dependency direction

`cargo xtask verify` reads resolved Cargo metadata and checks the following edges. It is the normative machine-checked graph; this table must describe the same graph.

| Crate | May depend on |
| --- | --- |
| `faceta-core` | style, layout |
| `faceta-style` | nothing |
| `faceta-layout` | style |
| `faceta-icon` | style |
| `faceta-svg` | icon |
| `faceta-render` | core, style, icon |
| `faceta-desktop` | core, style, layout, render |
| `faceta-terminal` | core, style, layout |
| `faceta-headless` | core, style, layout |
| `faceta-inspect` | core |
| `faceta-components` | core, style, layout |
| `faceta` | core, style, layout, icon, svg, and optional desktop, terminal, headless, inspect, components |

New crates require an independently meaningful boundary.

No direct or indirect architecture cycle is permitted.

`faceta-core` never depends on a presenter, a platform library or an IPC implementation. `faceta-desktop` and `faceta-terminal` never depend on each other. `faceta-components` never depends on a presenter.
