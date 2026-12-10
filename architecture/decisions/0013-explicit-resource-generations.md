# ADR-0013: Explicit resource generations

Status: Accepted

## Context

Replaced fonts, images, textures and devices can invalidate retained output.

## Decision

Resource-dependent caches include relevant identity and generation information.

## Alternatives

Cache keys based only on logical node identity.

## Consequences

Resource replacement and device recovery invalidate affected work.

## Verification

Resource replacement and cache recovery tests.
