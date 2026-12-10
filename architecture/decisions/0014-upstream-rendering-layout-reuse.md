# ADR-0014: Upstream rendering and layout reuse

Status: Accepted

## Context

Faceta's differentiation is not the reinvention of established graphics and layout algorithms.

## Decision

Reuse maintained upstream implementations such as Taffy, Parley, Vello, wgpu, winit and AccessKit where their semantics apply.

## Alternatives

Independent replacement engines without demonstrated necessity.

## Consequences

Architectural ownership concentrates on coordination, semantics, incremental work and presentation contracts.

## Verification

Dependency review and measured implementation comparisons.
