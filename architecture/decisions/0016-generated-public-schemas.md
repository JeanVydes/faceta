# ADR-0016: Generated public schemas

Status: Accepted

## Context

Inspection consumers require machine-readable contracts without schema drift.

## Decision

Generate applicable public schemas from authoritative typed representations.

## Alternatives

Manually synchronized Rust types and independent protocol schemas.

## Consequences

Schema generation and runtime validation remain distinct responsibilities.

## Verification

Schema freshness and serialization compatibility tests.
