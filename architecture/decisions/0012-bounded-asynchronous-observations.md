# ADR-0012: Bounded asynchronous observations

Status: Accepted

## Context

Slow subscribers and presentation consumers must not block logical progress or accumulate unbounded memory.

## Decision

Bound retention, report gaps and require explicit resynchronization when needed.

## Alternatives

Unbounded reliable delivery to every observer.

## Consequences

Consumers must handle documented gaps.

## Verification

Slow-consumer, disconnection and skipped-revision tests.
