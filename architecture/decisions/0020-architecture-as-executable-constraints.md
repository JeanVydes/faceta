# ADR-0020: Architecture as executable constraints

Status: Accepted

## Context

Documentation alone cannot prevent architectural erosion.

## Decision

Enforce machine-checkable architectural invariants through the existing verification tooling.

## Alternatives

Relying exclusively on manual code review.

## Consequences

Dependency, feature, schema and source-quality regressions become visible in CI.

## Verification

Architecture gate tests containing both accepted and forbidden examples.
