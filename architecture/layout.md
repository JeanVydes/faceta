# Layout and measurement

Portable spatial intent is independent of a concrete presentation unit.

Backends provide measurement environments.

Retain layout state where supported by the existing solver (Taffy's tree, dirty propagation and per-node cache).

Layout cache validity includes actual relevant constraints, intrinsic content, resource generations and measurement environment:

- layout-affecting style (size, padding, gap, flex/grid properties, alignment, absolute placement, scroll offset),
- text content and document revision,
- font identity and generation,
- font size, line height, wrapping and text direction,
- image dimensions and resource revision,
- viewport and available space,
- device or presentation scale where measurement depends on it.

Paint-only properties (colors, borders, shadows, gradients, opacity, corner radius) never invalidate layout.

A paint-only mutation must not invoke layout.

Propagate dependency invalidation through affected ancestors, siblings and descendants. Invalidation of only the changed node and its descendants is insufficient for flex, grid and intrinsic sizing.

Do not confuse logical dirty classification with actual solver execution. Counters must record whether the solver ran and which nodes it processed.

Compare incremental results with a complete reference solve. The reference path stays available as the oracle.
