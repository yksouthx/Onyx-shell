# ONYX architecture

## Direction

ONYX is a modular Linux desktop environment implemented primarily in Rust.
The target session is Wayland, with ONYX Land owning the compositor session
and ONYX Shell acting as a client. Hyprland and Quickshell are not architectural
dependencies. The current Land Winit runner is an explicit development
backend, not an installed session.

## Current module boundaries

```text
onyxctl / onyx-shell
        |
        | Pulse: versioned JSON over a per-user Unix socket
        v
onyx-core-daemon ---- onyx-fast-exec ---- managed user processes
        |                    |
        +---- onyx-core -----+

onyx-land: window policy + optional Smithay/Winit development backend
onyx-shell: GTK4/layer-shell client prototype
onyx-wallpaper-cli -> onyx-wallpaper -> configured image collections
                                  \-> swww adapter for apply operations
onyx-term: separate C terminal application
```

`onyx-core` owns shared identifiers, config, component registry, lifecycle
transitions, event envelopes, error codes, and logging. `onyx-pulse` owns
cross-process transport. `onyx-fast-exec` owns component scheduling and the
process adapter. `onyx-core-daemon` composes those libraries. Applications
remain separate from shared infrastructure.

Core configuration reload builds and validates a full candidate before
replacing active state; read, parse, and validation failures leave the prior
configuration intact. The daemon still loads config only at startup and has
no reload signal or file watcher.

`onyx-wallpaper` owns validated collection configuration, recursive image
discovery, an in-memory metadata catalog, duplicate detection, and selection.
The `onyx-wallpaper` CLI package persists the current selection and delegates
apply operations to a backend; the initial adapter invokes `swww` directly.
Wallpaper does not depend on Pulse, GTK, Land, or an external compositor API.

Land owns window/workspace policy; Smithay is an adapter/framework, not the
source of ONYX policy. The current optional backend hosts basic XDG clients in
a nested Winit window and applies policy geometry and workspace visibility.
Physical DRM/KMS, seat/session management, hotplug, shell layer surfaces, and
installed-session startup remain future work.

The Shell is currently GTK4 and gtk4-layer-shell. Its actions/event updates use
Pulse; it must not embed another compositor's command socket. `onyx-term` is a
separate terminal shell and intentionally keeps its `.calm` configuration
format; it is not Core infrastructure.

## Smithay decision

**Decision: continue evaluating Smithay; do not yet treat it as a production
backend commitment.** The repository already uses Smithay 0.7.0 behind Land's
optional `dev-nested` feature, with Winit, Wayland frontend, and desktop
features. This provides a concrete path for protocol dispatch, nested
development, and keeping ONYX policy in ONYX-owned code.

Before selecting it for production, verify the required DRM/KMS renderer,
libseat/session and udev support against supported hardware, lifecycle/error
behavior, dependency/license obligations, and the maintenance/version policy.
The current dependency configuration does not enable that production backend;
the nested prototype does not prove physical session readiness.

## Design constraints

- Keep a modular monolith until a process boundary is justified.
- Keep UI dependencies out of Core, Pulse, and Runtime.
- Keep the compositor policy independent of Smithay and any external
  compositor control API.
- Use TOML for new ONYX configuration; validate before applying.
- Version cross-process messages and make errors explicit.
- Treat broadcast IPC as volatile; consumers must recover from authoritative
  state.
- Preserve user configuration and keep migrations explicit.

## Current gaps

The full component matrix and stopping-point evidence are in
[`../development/REPOSITORY_AUDIT.md`](../development/REPOSITORY_AUDIT.md).
Detailed contracts are in [`IPC.md`](IPC.md) and [`RUNTIME.md`](RUNTIME.md).
