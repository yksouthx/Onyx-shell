# ONYX Pulse

## Wire frame

Each message is a 4-byte big-endian unsigned payload length followed by UTF-8 JSON. Frames must be 1 byte to 1 MiB. A message contains protocol version, UUID ID, optional correlation UUID, source, optional destination, Unix timestamp in milliseconds, and a tagged payload. Version 1 payloads are Request, Response, Publish, Event, Subscribe, and Ack. The JSON representation is independent of Rust memory layout.

Client requests have an explicit timeout. Retry is left to the caller because commands may not be idempotent. The client demultiplexes responses by correlation ID and publishes incoming events through a local broadcast channel.

## Server behavior

The server binds a user socket, sets mode `0600`, and on Linux checks `SO_PEERCRED` against its own UID. It rejects unsupported versions and malformed frames without terminating the daemon. Subscriptions are event-kind filters. A lagging subscriber receives a diagnostic; event delivery is not durable.

The initial request surface is `ping`; event publication and subscription are implemented. Destination-based service discovery and general request routing remain open work. A pre-existing socket path produces `AddrInUse` and is never unlinked automatically.

## Measurement plan

An initial full-path ping baseline is recorded in [PERFORMANCE.md](PERFORMANCE.md). It is not a transport-only measurement. A broader benchmark should add cold connection setup, separate encode/decode timing, one-way event delivery, daemon CPU, memory, and idle measurements. It should separate application processing and scheduler delay from transport time.
