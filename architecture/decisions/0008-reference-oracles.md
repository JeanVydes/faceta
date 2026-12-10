# ADR-0008: Reference oracles for incremental mechanisms

Status: Accepted

## Context

Incremental algorithms can produce plausible but incorrect output.

## Decision

Retain straightforward reference paths for tree reconstruction, layout, rendering and terminal output where required.

## Alternatives

Testing only dirty counters and internal cache decisions.

## Consequences

Optimizations are continuously checked against observable correctness.

## Verification

Seeded mutation sequences and incremental/reference equivalence.
