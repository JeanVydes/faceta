# ADR-0006: Incremental execution by phase

Status: Accepted

## Context

Component evaluation, layout, paint and rasterization have different invalidation dependencies.

## Decision

Treat each stage as an independently measurable mechanism with explicit validity.

## Alternatives

One universal dirty flag representing all rendering work.

## Consequences

Optimization claims require actual stage-specific evidence.

## Verification

A local mutation demonstrates avoided work and reference-equivalent output.
