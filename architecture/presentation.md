# Presentation backends

A presentation consumes coherent runtime observations.

It owns its viewport, platform resources, geometry and applied revision.

Desktop owns native windows, GPU surfaces and platform interaction.

Terminal owns cells, terminal capabilities and output.

Headless owns deterministic execution and optional reference observations.

Shared application behavior belongs to the portable runtime.

Backend capabilities remain explicit. Unsupported capabilities must not silently succeed.

Presenters recover from skipped revisions by applying the next patch only when its base matches, otherwise consuming a snapshot.

Logical commit, presentation application and native submission remain distinct milestones.

## Units

| Presentation | Unit |
| --- | --- |
| Desktop | logical coordinates, converted to physical pixels at the window scale |
| Terminal | cells |
| Headless | logical coordinates |

Do not silently equate a terminal cell with a graphical pixel.
