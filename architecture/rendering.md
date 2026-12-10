# Rendering and composition

Paint recording, rasterization and composition are independent stages.

Each stage has explicit inputs, outputs, cache validity and work instrumentation.

Retain unchanged paint fragments. Reuse rasterized resources where compatible.

Damage includes previous and new bounds, removed content and relevant composition dependencies.

Compute damage against the last applied presentation, not merely the preceding logical revision.

Bound GPU resources by meaningful memory cost. Recover from resource and device generation changes.

Incremental output must agree with full-reference rendering within documented tolerances.

Do not use dirty-node counts as proof of reduced GPU work.

## Distinguish these properties

| Property | Evidence required |
| --- | --- |
| Drawing commands retained | Fragment recorded once and replayed |
| Rasterized pixels retained | Raster group texture reused on a valid key |
| GPU textures retained | Texture belongs to the current device generation |
| Composition output retained | Composed destination copied only inside damage |

A scene-fragment cache is not proof of raster reuse. A counter that increments `rasterized` without a reuse path behind it is misleading instrumentation and must be corrected or removed.
