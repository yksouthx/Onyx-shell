# ONYX

ONYX is an early Rust foundation for a modular Linux desktop environment. This workspace implements the Core, Pulse, and Fast Execute foundation, plus the first Phase 4 graphical shell panel.

## Workspace

- `onyx-core`: validated TOML configuration, component registry, lifecycle transitions, event envelopes, event bus, and structured stderr logging.
- `onyx-pulse`: versioned IPC frames over Unix domain sockets, peer UID checks, restrictive socket permissions, a client library, request/reply, and event subscriptions.
- `onyx-fast-exec`: workspace manifest validation, dependency-aware bounded scheduling, readiness and failure reporting, isolated retry, and a native process controller.
- `onyx-wallpaper` library and `onyx-wallpaper-cli` package (binary: `onyx-wallpaper`): headless collection discovery, metadata indexing, duplicate detection, and random/next selection through a backend interface (`swww` initially).
- `onyx-core-daemon`: per-user service that routes Pulse events to Fast Execute.
- `onyxctl`: `ping`, `switch`, and `watch` commands.
- `onyx-land`: ONYX-owned workspace/window policy with tiled, columns, and floating layouts, output/window state, fullscreen handling, and bounded geometry transitions. A standalone Wayland compositor/backend is still in development.
- `onyx-shell`: GTK4 shell client prototype with panels, configurable dock, workspace controls, searchable app launcher, clock, and Pulse event handling. The GTK layer-shell surfaces must be hosted by ONYX Land in the finished session.
- `onyx-configurator`: GTK4 appearance and desktop settings client using the shared validated Shell configuration schema and atomic save functions.

The core services do not depend on graphical libraries. ONYX Land will own the Wayland compositor session; ONYX Shell is a client of that session. The shell does not start registered programs on discovery; a workspace manifest must enable a registered component.

Initialize Wallpaper configuration with `onyx-wallpaper init`, then add
collection paths to `~/.config/onyx/wallpaper.onyx`. `discover`, `list`,
`collections`, and `duplicates` work without a running `swww` daemon;
`select`, `random`, and `next` require the configured backend to be available.

## Build and run

See [docs/INSTALLATION.md](docs/INSTALLATION.md) for the complete source-build,
configuration, service and prototype-run documentation.

Rust 1.93 or newer is required by the currently locked GTK dependencies. Build
and run the automated checks with:

```sh
cargo build --workspace --release
cargo test --workspace
```

For a local run, copy `configs/core.onyx`, `configs/components.onyx`, and `configs/workspaces/1.onyx` to `$XDG_CONFIG_HOME/onyx` (default: `~/.config/onyx`), keeping the workspace manifest under `workspaces/1.onyx`. Set `XDG_RUNTIME_DIR` as provided by the login session. Start `onyx-core-daemon`, then try `onyxctl ping`, `onyxctl switch 1`, or measure ping round trips with `onyxctl bench 10000`.

Each `component "id":` entry in `components.onyx` needs a unique ID and an absolute executable path. Workspace activation starts a process with a cleared environment plus only explicitly listed variables. The process must write `ONYX_READY <component-id>` to stdout after initialization. This readiness handshake prevents process creation from being reported as readiness. Only register programs you trust.

Pulse uses JSON in length-prefixed frames for debuggability and to keep the first implementation dependency-light. The protocol is versioned so a compact codec can be considered after measurements justify it.

## Current status

This is not yet a complete desktop environment. The Hyprland runtime bridge has been removed. ONYX Land has workspace/window policy and an optional Smithay nested development compositor (`dev-nested`, launched explicitly with `--nested`). The nested backend registers XDG toplevels with the policy and applies its layout to the test-window surfaces, but it does not own the physical display or run as the installed session. DRM/seat support, ONYX layer-shell support, shell-to-Land integration, notification center, custom greeter, configurator, graphical installer, AUR package flow, and visual/performance acceptance remain unfinished. See the [Land and Shell architecture](docs/ONYX_SHELL_ARCHITECTURE.md), [integration audit](docs/INTEGRATION_AUDIT.md), and [widget inventory and plan](docs/WIDGET_ECOSYSTEM_PLAN.md) for current status.

The top-level `LICENSE` currently contains GNU GPL-3.0 text, while the Cargo
workspace metadata and some project documentation declare MIT. This
inconsistency is unresolved; see the [repository audit](docs/development/REPOSITORY_AUDIT.md)
before relying on package license metadata.

Development status and prioritized next work are tracked in the
[repository audit](docs/development/REPOSITORY_AUDIT.md),
[implementation roadmap](docs/development/IMPLEMENTATION_ROADMAP.md), and
[progress log](docs/development/PROGRESS.md).

## ONYX terminal shell

`onyx-term` is the interactive terminal tool, distinct from the graphical `onyx-shell` and the `onyxctl` Pulse client. It is based on [yksouthx/calm-shell](https://github.com/yksouthx/calm-shell), rebuilt under ONYX naming, with the upstream MIT license retained. Design boundaries and config compatibility are in [ONYX_TERM.md](docs/ONYX_TERM.md). Build it from the workspace root with:

```sh
cmake -S apps/onyx-term -B build/onyx-term
cmake --build build/onyx-term
ctest --test-dir build/onyx-term --output-on-failure
```

## Graphical ONYX Shell

`onyx-shell` is currently a frontend prototype, not a standalone desktop session. It must not be used as a replacement for ONYX Land or installed as the login session. The Land policy and compositor status are in [ONYX_SHELL_ARCHITECTURE.md](docs/ONYX_SHELL_ARCHITECTURE.md). `onyx-term` remains a separate terminal application.
