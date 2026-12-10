# Concurrency and scheduling

The runtime has one logical mutation owner.

External workers communicate through typed commands, effects and results.

Queues are bounded.

Backpressure follows the meaning of the queued operation.

Mutation commands cannot be silently dropped after admission.

Presentation work may coalesce when net correctness is preserved.

Slow observers receive explicit gaps.

Tasks have owners, lifetimes and shutdown semantics.

Blocking work stays outside latency-sensitive execution boundaries.
