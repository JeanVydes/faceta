# Faceta security

Faceta provides programmatic observation and control of application interfaces. This capability introduces a deliberate security boundary.

## Authority

The host controls which inspection sessions may observe, mutate or capture a presentation.

Semantic identity is not authorization.

Every external mutation must pass through the canonical authorization and action-admission mechanism.

## Transport

Local inspection transport must have explicit access-control semantics.

Do not expose remote network control by default.

Bound frames, queues, subscriptions, operation receipts and query results.

Reject malformed and conflicting operations.

## Sensitive information

Sensitive values must not appear in ordinary semantic snapshots, traces, logs or replay artifacts without explicit authorization.

Capture is an independent capability and may expose information absent from ordinary observations.

Do not claim that semantic redaction automatically redacts graphical captures.

## External resources

Treat externally supplied SVG, images, fonts, text, schemas and custom action payloads as untrusted.

Enforce supported size, complexity and resource limits.

Do not allow dynamic schema references to trigger arbitrary network access.

## Lifecycle

Validate target identity and applicable revisions before mutation.

Expired effects cannot revive removed component instances.

Timeouts and disconnects do not imply that an admitted operation did not occur.

## Reporting

Report suspected vulnerabilities through the repository's configured private vulnerability-reporting channel.

Do not disclose sensitive exploit artifacts in public issues.

The maintainer must configure the actual reporting channel (`https://github.com/JeanVydes/faceta/security/advisories`) before claiming supported security-reporting operations.
