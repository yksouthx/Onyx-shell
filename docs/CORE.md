# ONYX Core

`CoreConfig` loads `core.onyx`; legacy `core.toml` and `core.d/*.toml` files are retained only for migration compatibility. Unknown fields are rejected, version is currently 1, and cross-field validation runs before replacing the active value. Each `ConfigStore::reload_dir` call reads and validates a complete candidate before applying it, returns whether the effective configuration changed, and preserves the previous value on read, parse, or validation errors. It compares values rather than modification times, so same-timestamp edits are detected. Removing all config files restores defaults. Applications currently load configuration at startup; a file watcher or reload signal has not been wired into the daemon.

The registry supports register, unregister, lookup, state updates, duplicate detection, and dependency validation/topological ordering. Definitions are inert metadata until a workspace asks Fast Execute to activate them.

Lifecycle transitions are checked centrally: `Stopped → Starting → Active`, `Active → Suspended`, `Suspended → Resuming → Active`, startup/resume failures to `Failed`, and explicit retry from `Failed → Starting`. Active and suspended components can stop.

Events carry protocol version, UUID event ID, optional correlation ID, Unix timestamp in milliseconds, source, and a typed payload. `EventBus` is an in-process broadcast channel; it is not a durable queue. Slow receivers can observe lag and must recover from authoritative state.

Logging uses a small tracing subscriber that writes structured fields to stderr, suitable for journald capture. Span storage and rotation are not implemented.
