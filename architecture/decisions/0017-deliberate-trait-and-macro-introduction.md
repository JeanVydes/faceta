# ADR-0017: Deliberate trait and macro introduction

Status: Accepted

## Context

Excessive abstraction can obscure ownership and increase framework complexity.

## Decision

Introduce traits for real substitution boundaries and macros for demonstrated repetition or meaningful public syntax.

## Alternatives

Trait-per-struct and speculative code-generation infrastructure.

## Consequences

Concrete algorithms remain concrete. Extension boundaries remain focused.

## Verification

Architectural review of new abstractions and their actual consumers.
