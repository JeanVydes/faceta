# ADR-0010: First-class semantic inspection

Status: Accepted

## Context

Agents need reliable programmatic interaction independent of visual coordinates.

## Decision

Inspection observes committed semantic state and submits authorized revision-aware actions.

## Alternatives

Screenshot-only automation or unrestricted runtime state access.

## Consequences

Inspection is independent of any particular renderer.

## Verification

External clients operate the reference application through the supported protocol.
