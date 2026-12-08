# Architecture

## Boundaries

```text
onyxctl ──Unix socket──> ONYX Pulse ──EventBus──> ONYX Core / Fast Execute
                                                    │
                                                    ├─ TOML config + registry
                                                    └─ component controllers
```

Core owns metadata, not presentation. Pulse is the process boundary. Fast Execute evaluates workspace intent against the registry and controllers. Applications are separate from libraries, so unit tests can exercise policy without starting a compositor or external processes.

### Crates and dependency choices

| Crate | Responsibility | Main dependencies |
| --- | --- | --- |
| `onyx-core` | Config, events, registry, lifecycle, diagnostics | serde, TOML, Tokio broadcast, UUID, thiserror, tracing |
| `onyx-pulse` | IPC protocol and local transport | Tokio Unix sockets, serde_json, Core |
| `onyx-fast-exec` | Async scheduling and process adapter | Tokio, async-trait, nix signal handling, Core |
| `onyx-land` | ONYX-owned workspace/window policy and animation timing; optional nested Smithay/Winit development backend, no physical-session backend | Rust policy crate |
| `onyx-shell` | GTK4 shell client prototype, app launcher, panels, workspace UI, Pulse bridge | gtk4, gtk4-layer-shell, Pulse; intended to run inside ONYX Land |

The framing layer uses a four-byte network-order length followed by a JSON frame, bounded to 1 MiB. JSON is easier to inspect during early protocol work; it is not claimed to be the fastest choice. Cross-process benchmarks should guide any later codec change.

## Security boundaries

- The socket is set to mode `0600`; Linux peer credentials must match the daemon UID. If the environment blocks changing socket mode, Pulse requires the socket to sit below a same-user private directory.
- Messages are length-limited, version-checked, and structurally validated.
- Component programs use explicit absolute executable paths. The process adapter does not invoke a shell and clears inherited environment variables.
- A registry entry alone does not start a component; a validated workspace manifest must enable it.
- Existing socket paths are not removed automatically. This avoids deleting an unrelated filesystem entry, but means an administrator or user may need to remove a stale socket after an unclean shutdown.

## Event flow

Pulse accepts workspace, retry, and other event envelopes. Workspace events are delivered to Fast Execute, which loads `workspaces/<id>.toml`, computes dependency closure, suspends obsolete components, and starts or resumes required components. Component readiness is the completion of the controller's explicit readiness contract; for managed processes, that is the `ONYX_READY <id>` stdout line. Failures are recorded per component and do not cancel independent work.

## Deliberate limits

There is no DRM/GBM compositor backend, Wayland session launcher, custom greeter, automatic config watcher, system service installer, or privilege escalation. `onyx-land` currently implements compositor-independent window policy, not a running Wayland server. The GTK shell remains a client prototype; the [Land and Shell architecture document](ONYX_SHELL_ARCHITECTURE.md) tracks the new independent compositor design and acceptance work. ONYX does not use a runtime connection to another window manager. Component restart policies are bounded and component-specific. Pulse currently implements `ping`, subscriptions, event publication, and event routing; it is not yet a general command router.
