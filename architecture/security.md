# Security boundaries

Inspection clients and external resources are untrusted.

Authorization belongs to the canonical operation boundary.

No alternate command path may bypass capability checks.

Semantic identity does not establish authority.

Validate and bound input before executing effects.

Protect sensitive information in observations, traces, replay, diagnostics and captures.

Local IPC access is deliberate.

Do not expose a remote control service by default.

Resource exhaustion, stale operations and malformed payloads have explicit failure behavior.
