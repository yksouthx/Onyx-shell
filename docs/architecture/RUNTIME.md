# ONYX Runtime architecture

## Current implementation

`onyx-fast-exec` evaluates a strict workspace manifest against the Core
component registry. Enabled components pull in registered dependencies.
Components are started in dependency-aware waves with bounded concurrency;
obsolete active components are suspended. Failures are isolated to the
component and dependent branches, while independent work can continue.

`ComponentController` defines start, suspend, resume, stop, and health-check
operations. The native process adapter launches an explicit executable
without a shell, clears inherited environment variables, adds only declared
variables, and waits for `ONYX_READY <component-id>` on stdout. It uses
timeouts and process-group cleanup, tracks the child, and applies bounded
restart policy. Failure diagnostics are retained in memory only.

The daemon loads configuration and component definitions at startup, wires
Pulse events to Fast Execute, and shuts down managed components when it exits.
It does not currently watch configuration files or expose a general runtime
health endpoint.

## Current lifecycle states

Core currently defines `Stopped`, `Starting`, `Active`, `Suspended`,
`Resuming`, and `Failed`. Transition validation is centralized. This is a
useful base but does not yet distinguish `INITIALIZING` from `STARTING` or
`STOPPING` from `STOPPED`; health reporting and persisted diagnostics are
also incomplete.

## Required evolution

- Define essential versus optional components and make failure isolation
  explicit.
- Add observable registration, initialization, activation, suspension,
  stopping, stopped, and failed states without breaking existing event
  consumers.
- Define dependency shutdown order and timeout behavior.
- Make health state authoritative and recoverable after missed events.
- Add resource policy where supported, with explicit Linux capabilities and
  no silent fallback.
- Persist bounded failure diagnostics with privacy-conscious permissions.
- The Core library now validates complete configuration candidates before
  applying them; wiring a daemon reload signal or watcher remains future work.

## Verification gates

Test dependency cycles/missing dependencies, bounded concurrent startup,
startup readiness timeout, crash before/after readiness, independent
component progress on failure, retry exhaustion, suspend/resume failure,
manual retry, process-group cleanup, and orderly daemon shutdown. Optional
components must not block or corrupt essential desktop operation.
