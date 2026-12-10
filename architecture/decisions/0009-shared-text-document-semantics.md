# ADR-0009: Shared text document semantics

Status: Accepted

## Context

Desktop and terminal have different text measurement and input mechanisms.

## Decision

Maintain one portable editing model with backend-specific shaping and display adaptation.

## Alternatives

Independent text editor implementations per presenter.

## Consequences

Editing behavior and document revisions remain consistent.

## Verification

Shared Unicode editing and selection scenarios.
