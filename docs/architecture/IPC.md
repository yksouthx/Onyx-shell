# ONYX IPC architecture

## Current Pulse transport

Pulse is a per-user Unix-domain socket server and Rust client library in
`crates/onyx-pulse`. A frame is a four-byte big-endian payload length followed
by UTF-8 JSON. Payloads must be between 1 byte and 1 MiB. Version 1 frames
carry a UUID message ID, optional correlation UUID, source, optional
destination, Unix timestamp, and a tagged payload.

The server creates the parent directory, refuses to replace an existing
socket path, sets socket permissions to `0600`, and on Linux checks peer UID
against its own UID. If mode setting fails, it only continues when an
ancestor is a private directory owned by the process user. A connection has a
request reader, serialized response writer, and optional event-forwarding
task.

Supported payloads include request/response, publish/event, subscribe, and
acknowledgement. The only implemented request method is `ping`; event
subscriptions filter by event kind. Workspace changes and retry requests are
currently sent as published event envelopes and handled by the daemon.

## Current limitations

- `destination` is a schema field, not implemented service routing.
- Event delivery is in-memory broadcast; it is not durable and can lag.
- The server currently discards the `EventBus::publish` result before sending
  a publish acknowledgement. Define acknowledgement semantics and report
  failures explicitly before expanding the command surface.
- No replay, durable queue, permission groups, or cross-user service access
  exists.
- The current protocol is Rust-oriented; stable external compatibility
  guarantees have not yet been documented.

## Compatibility rules for future changes

1. Keep explicit protocol versioning and reject unsupported versions.
2. Bound frame size and validate payload dimensions before processing.
3. Keep client request timeouts explicit; do not retry non-idempotent
   commands automatically.
4. Define correlation and acknowledgement behavior before adding commands.
5. On event lag/disconnect, clients resynchronize from an authoritative
   service state instead of assuming they saw every event.
6. Add failure-path integration tests using temporary sockets.

## Required tests

Cover short/oversized frames, invalid JSON, unsupported protocol versions,
unknown methods/destinations, event publication failure, client disconnect,
subscriber lag, same-user enforcement on Linux, and daemon shutdown/socket
cleanup. Run workspace tests when Rust tooling is available.
