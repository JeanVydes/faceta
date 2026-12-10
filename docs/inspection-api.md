# Inspection API

The inspection subsystem (`faceta-inspect`) lets an external client observe committed semantic state and submit authorized actions without a display. It is a first-class product surface, not an automation layer attached to a renderer.

## Protocol

Newline-framed JSON-RPC 2.0. Every frame is `{"jsonrpc":"2.0", ...}`. The protocol version is reported by `inspect/version` (`VERSION = "1"`).

| Method | Capability | Parameters | Result |
| --- | --- | --- | --- |
| `inspect/version` | none | none | `{"text": "1"}` |
| `inspect/capabilities` | none | none | `{"capabilities": ["observe", ...]}` |
| `inspect/snapshot` | observe | none | `{"revision": N}` |
| `inspect/tree` | observe | optional `{"offset": N, "limit": N}` | `{"nodes": [...]}` |
| `inspect/resume` | observe | `{"offset": <last applied revision>}` | `current`, next revision, or `resync:<revision>` |
| `inspect/subscribe` | observe | none | `{"revision": <subscription id>}` |
| `inspect/action` | mutate | `{"path": "/a/b", "action": "activate"}` | `{"applied": N}` |

A message without an `id` is a notification. Notifications are admitted and authorized exactly like requests: a notification cannot mutate state that a request with the same method and parameters could not. Notifications produce no reply.

## Capabilities

`Capability::Observe`, `Mutate` and `Capture` are negotiated per session. The host decides the set; a client never grants itself one. `PermissionDenied` (-32003) is returned for a missing capability on any entry path.

## Revisions and preconditions

- A revision is scoped to one runtime. A revision from another runtime is never a valid precondition.
- `inspect/action` resolves the path to a node handle and submits `ActionRequest` guarded by the observed revision. The runtime revalidates the handle generation and the revision before the application sees the action.
- A semantic path is an address, not authorization: it locates a control, it does not prove the instance still exists.
- Cursors resume only while the runtime still recognizes the revision; otherwise the client gets an explicit `resync` answer.

## Operation receipts

A request `id` names one operation only together with its canonical request identity (method and parameters).

| Case | Answer |
| --- | --- |
| Exact duplicate within retention | The retained outcome |
| Same id, different request | `OperationConflict` (-32006) |
| Id evicted from retention | Treated as a new operation |
| Zero receipt capacity | Nothing retained; every request is new |

Receipts are retained per session, newest last, up to `SessionLimits::receipts` (default 256). This is bounded deduplication, not exactly-once execution: a client that retries after eviction may run an operation twice.

## Deadlines

`Session::set_now` and `Session::set_deadline` bound how long a request may run. A deadline that has already expired rejects the request **before** any effect: the answer is `Expired` (-32005) and the mutation did not run.

A timeout after admission is different: it means the outcome is **unknown**, not that the mutation did not occur. The receipt records the expiration so a repeated id reports it.

## Subscriptions

A subscription is a bounded queue owned by the subscriber. When the queue is full the oldest event is dropped and the subscriber is marked lagging; `next_event` then returns `None` until it resynchronizes from a snapshot. A slow subscriber never blocks the runtime.

## Transport

| Transport | Availability |
| --- | --- |
| `MemoryTransport` | Every target (reference) |
| `LocalIpc` (Unix-domain socket) | Unix only |
| Windows named pipe | Not implemented (`NAMED_PIPE == false`) |

The local socket has no authentication of its own: the host chooses the socket path and its filesystem permissions, and the capabilities of the session it serves. Do not expose it on a public network.

## Bounded input

Frames are limited by `SessionLimits::frame_bytes` (default 1 MiB), and the decoder rejects nesting deeper than 32 levels so a hostile frame cannot exhaust the stack.
