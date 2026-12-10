# ADR-0004: Component composition over widget hierarchy

Status: Accepted

## Context

A mandatory widget catalog would couple the portable core to application presentation policy.

## Decision

Expose composable nodes, actions, layout and visual primitives. Keep reusable controls in optional libraries.

## Alternatives

A framework-owned inheritance hierarchy or closed widget catalog.

## Consequences

Third-party controls do not require core modifications.

## Verification

An external component implementation using only public primitives.
