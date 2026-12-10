# ADR-0007: One reactive dependency mechanism

Status: Accepted

## Context

Multiple reactive systems would duplicate dependency ownership and lifecycle.

## Decision

Implement one coherent dependency mechanism integrated with the existing runtime.

## Alternatives

Independent signals, component subscriptions and renderer state stores.

## Consequences

Dependency registration and removal have a canonical owner.

## Verification

Dynamic dependencies, removed components, batched updates and localized evaluation tests. The exact dependency representation is recorded in a subsequent ADR once selected.
