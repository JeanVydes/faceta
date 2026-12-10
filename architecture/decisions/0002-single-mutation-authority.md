# ADR-0002: Single mutation authority

Status: Accepted

## Context

Physical input, accessibility, agents and effects can otherwise introduce competing mutation paths.

## Decision

Logical mutations converge at one command-admission and application mechanism.

## Alternatives

Direct mutation through individual platform or inspection handlers.

## Consequences

Ordering, authorization and lifecycle semantics have one owner.

## Verification

Equivalent operations through different entry points preserve the same invariants.
