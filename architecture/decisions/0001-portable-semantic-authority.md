# ADR-0001: Portable semantic authority

Status: Accepted

## Context

Multiple presenters and control mechanisms require coherent application behavior.

## Decision

The portable runtime owns logical application state. Presenters and inspection adapters consume observations and submit actions.

## Alternatives

Independent application models per backend.

## Consequences

Renderer convergence becomes a semantic contract. Backend-specific state must remain presentation-local.

## Verification

Cross-backend conformance scenarios produce equivalent logical outcomes.
