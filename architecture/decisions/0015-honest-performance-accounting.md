# ADR-0015: Honest performance accounting

Status: Accepted

## Context

Dirty classification and logical cache eligibility do not prove reduced computational work.

## Decision

Measure actual work at execution boundaries and identify comparable benchmark conditions.

## Alternatives

Reporting theoretical avoided work as measured optimization.

## Consequences

Performance metrics distinguish invalidated, visited, computed, rasterized and submitted work.

## Verification

Instrumentation regression tests and reproducible benchmark reports.
