# ADR-0011: Unified operation authorization

Status: Accepted

## Context

Separate RPC request and notification paths can create authorization discrepancies.

## Decision

All externally submitted mutations use a common authorization and admission boundary.

## Alternatives

Per-method or per-transport permission logic without shared enforcement.

## Consequences

Alternative entry paths cannot silently gain authority.

## Verification

Observe-only sessions fail to mutate through all supported external paths.
