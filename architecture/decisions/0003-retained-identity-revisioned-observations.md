# ADR-0003: Retained identity and revisioned observations

Status: Accepted

## Context

Agents and incremental presenters require stable references to changing application structure.

## Decision

Use retained node instances, generational identities, semantic paths and immutable logical revisions.

## Alternatives

Transient positional identity or renderer-specific object identity.

## Consequences

Stale references are detectable. Presenters can recover from observation gaps.

## Verification

Keyed reorder, replacement, removal and stale-action tests.
