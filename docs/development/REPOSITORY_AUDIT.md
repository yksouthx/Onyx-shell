# ONYX repository audit

Audit date: 2026-12-08

## Executive summary

ONYX is an early modular desktop foundation, not a complete desktop
environment. The extracted source contains a Rust workspace for Core, Pulse
IPC, Fast Execute, Wallpaper, the daemon, CLIs, GTK shell prototype, and Land
policy plus an optional nested Smithay backend. A separate CMake-built
terminal shell is also present. The Wallpaper engine and CLI now provide a
headless first implementation; no Configurator or Greeter implementation
exists.

The largest integration gap is ONYX Land's production session: its optional
Winit backend hosts basic XDG clients and routes their layout/workspace
visibility through the ONYX policy, but it does not own a physical display or
provide an installable desktop session. The GTK shell depends on layer-shell;
Land does not yet implement that protocol. Core and process-management
foundations exist. Wallpaper package tests and Clippy pass, but full workspace
verification is blocked by missing native GTK development libraries.

The repository history contains only an initial commit of `LICENSE`. The
extracted project source is untracked, so Git history cannot establish when
these components were implemented or what the last completed development
phase was. The report therefore describes the current snapshot and does not
attribute it to a particular implementation sequence.

## Repository inventory

| Area | Contents |
| --- | --- |
| Rust workspace | Nine members: `onyx-core`, `onyx-pulse`, `onyx-fast-exec`, `onyx-wallpaper`, `onyx-core-daemon`, `onyxctl`, `onyx-wallpaper-cli`, `onyx-shell`, `onyx-land` |
| C application | `apps/onyx-term`, built independently with CMake; not a Cargo workspace member |
| Configuration | `configs/core.onyx`, `components.onyx`, `desktop.onyx`, `widgets.onyx`, `wallpaper.onyx`, and `workspaces/1.onyx` |
| Documentation | Architecture, configuration, core, Pulse, Fast Execute, Land/Shell, integration, widgets, performance, and terminal docs |
| Tests | Rust unit tests and daemon E2E tests; C test executable with 48 test functions |
| Build artifacts | The initial archive contained generated `target/` and `build/` outputs; `target/` and two target-only archives were removed, and no live `build/` directory remains |
| CI | Workflow exists under `apps/onyx-term/.github/workflows/ci.yml`; no root Rust workspace workflow was found |
| Recent history | One commit, `7ce7900 Initial commit`, containing the top-level GPL-3.0 license only |

The archive has 20,003 tar entries, mostly build output. Its `target/` subtree
contains 19,569 entries and `build/` contains 210. Build artifacts copied from
another checkout are not considered verification of the current source. The
initial extraction contained 16,145 filesystem files excluding `.git`; the
generated 6.7 GB `target/` directory was subsequently removed. `build/` was
absent at cleanup time.

## Component status

| Component | Status | Evidence and limits |
| --- | --- | --- |
| ONYX Core | PARTIAL | `crates/onyx-core` implements TOML configuration merge/validation with atomic candidate reload, a component registry, checked lifecycle transitions, event envelopes/broadcast, and tracing logging. There is no daemon-connected configuration watcher/reload signal or persistent diagnostics. Core unit tests and daemon E2E tests pass in the non-GTK workspace test run. |
| ONYX IPC (Pulse) | PARTIAL | `crates/onyx-pulse` implements bounded JSON frames over Unix sockets, protocol version validation, Linux same-UID checks, subscriptions, event publication, and a `ping` request. There is no general destination-based request router or durable delivery. |
| Configuration | PARTIAL | Core, component, workspace, shell, and widget TOML are present with validation. Live reload, migration support, and a single end-user configuration management path are incomplete. `onyx-term` intentionally retains its isolated `.calm` format. |
| ONYX Runtime (Fast Execute) | PARTIAL | `crates/onyx-fast-exec` and the daemon implement dependency-aware bounded startup, process readiness, retries, suspend/resume, and shutdown. States omit the requested `INITIALIZING`/`STOPPING` distinctions; failure history is in-memory and health reporting is not a full service-health model. |
| ONYX Wallpaper | PARTIAL | `crates/onyx-wallpaper` and `apps/onyx-wallpaper` provide recursive image discovery, an in-memory metadata index, SHA-256 duplicate groups, collection filtering, missing/unreadable-path reporting, TOML validation, selection/random/next, and a CLI. The `swww` adapter has not been tested against a live daemon; the index is rebuilt for each invocation, and no GUI manager or Land integration exists. |
| ONYX Shell | PARTIAL | `apps/onyx-shell` is a GTK4/gtk4-layer-shell prototype with panel, dock, launcher, workspace controls, clock, and clock/system widgets. It is not integrated into a production Land session, and notification, OSD, control-center, and visual configuration features are absent. |
| ONYX Land | PARTIAL | `apps/onyx-land` has tested compositor-independent layout policy and an optional Smithay/Winit nested server. The nested adapter creates a virtual output, accepts basic XDG toplevels, renders them, and applies policy layout/workspace visibility. Policy tests pass; the optional Smithay backend was not built here. DRM/KMS, physical seat/session management, hotplug, layer-shell, and installed-session lifecycle are absent. |
| ONYX Configurator | MISSING | No application or crate found. |
| ONYX Greeter | MISSING | No greeter, PAM integration, session selector, or installed session entry found. |
| ONYX CLI | PARTIAL | `onyxctl` supports Pulse operations described in the README, including ping, workspace change, watch, and benchmark. It is not a complete desktop administration or Wallpaper CLI. |
| ONYX Term | PARTIAL | The standalone C application builds from source and its CTest suite passes after correcting a stale app-sync result-count assertion. It remains a separate terminal application, not the desktop session or Core runtime. |
| Design system | PARTIAL | Shell styling exists as one inline CSS string with fixed dark colors, accent border, 12 px radius, and local spacing values. No shared token package, typography specification, icon policy, theme set, or cross-application system exists. |

`COMPLETE` is not assigned to a desktop component: no end-to-end desktop
session has been verified, and the GTK-dependent workspace member could not
be built in this environment.

## Important files and responsibilities

| File(s) | Responsibility |
| --- | --- |
| `Cargo.toml`, `Cargo.lock` | Rust workspace members, shared dependency versions, package metadata, and locked dependency graph |
| `crates/onyx-core/src/config.rs` | Core TOML merge, validation, and reload API |
| `crates/onyx-core/src/component.rs`, `lifecycle.rs`, `event.rs` | Registry/dependency graph, state transition rules, and in-process event envelopes |
| `crates/onyx-pulse/src/{frame,protocol,client,server}.rs` | Pulse framing, wire schema, client, and Unix socket server |
| `crates/onyx-fast-exec/src/{manifest,scheduler,process}.rs` | Workspace validation, scheduling/retry policy, and native process controller |
| `apps/onyx-core-daemon/src/main.rs` | Per-user daemon startup, config/registry loading, Pulse and Fast Execute wiring, shutdown |
| `apps/onyx-land/src/lib.rs`, `state.rs`, `winit.rs` | Land layout policy and nested Smithay state/output/render adapter |
| `apps/onyx-shell/src/lib.rs`, `main.rs` | GTK shell configuration/widget validation and graphical prototype |
| `crates/onyx-wallpaper/src/lib.rs`, `apps/onyx-wallpaper/src/main.rs` | Headless Wallpaper catalog, configuration, `swww` backend, and CLI |
| `apps/onyx-term/CMakeLists.txt`, `src/`, `tests/` | Independent C terminal application and its CMake/CTest suite |
| `configs/` | Sample Core, component, shell, widget, Wallpaper, and workspace configuration |
| `docs/INTEGRATION_AUDIT.md`, `docs/ONYX_SHELL_ARCHITECTURE.md` | Existing integration and compositor direction documentation; corrected during this audit where it understated Land's current nested policy connection |

## Build and test verification

| Check | Result |
| --- | --- |
| `cargo +stable fmt -p onyx-wallpaper -p onyx-wallpaper-cli` | Passed |
| `cargo +stable test -p onyx-wallpaper -p onyx-wallpaper-cli` | Passed: seven library tests; CLI test harness builds with no tests |
| `cargo +stable clippy -p onyx-wallpaper -p onyx-wallpaper-cli --all-targets -- -D warnings` | Passed |
| `cargo +stable metadata --no-deps --format-version 1`, `cargo +stable fmt --all -- --check` | Passed |
| `cargo +stable test --workspace --exclude onyx-shell` | Passed: Core, daemon E2E, Fast Execute, Land, Pulse, Wallpaper, and CLI test targets |
| Core reload verification | Passed: 11 Core tests, including unchanged timestamps, removal, invalid config, and directory-read failure; strict Core Clippy passed |
| Wallpaper CLI smoke test | Passed: help, init, discover, list, collections, duplicates, and init no-overwrite |
| `cargo +stable check --workspace` | Blocked: `gdk-pixbuf-2.0` development files are missing (`pkg-config` cannot find the system library) |
| `cargo +stable test --workspace` | Blocked while linking GTK-dependent packages because required native GTK libraries are unavailable |
| `cargo +stable clippy --workspace --exclude onyx-shell --all-targets -- -D warnings` | Blocked by existing `collapsible_if` warnings in Pulse and Fast Execute; Wallpaper's strict package Clippy passes |
| Archived CMake build directory | Not usable: its cache points to `/home/south/Dokumenty/ONYX`, not this checkout |
| Fresh CMake configure/build of `apps/onyx-term` | Build succeeded with GCC 13.3.0 |
| Baseline CTest | 261 checks; one failed at `tests/test_app_sync.c:71` because the test expected nine results while `app_sync_write_all` calls eight writers |
| Post-correction CTest | See `PROGRESS.md`; the test assertion was changed to match the eight current app writers |

The archived Rust `target/` directory contained binaries and build outputs,
but they could not substitute for compiling the current sources and were
removed during cleanup. The archive's `build/onyx-term/CMakeCache.txt` also
carries the original absolute source path, so validation used a fresh
out-of-tree build.

## Dependencies and architecture

The workspace is a modular monolith with four shared Rust libraries and five
Rust applications. GTK4 and gtk4-layer-shell are isolated to the Shell;
Smithay 0.7.0 is optional under Land's `dev-nested` feature. Pulse uses Tokio
Unix sockets and JSON; Fast Execute uses explicit process execution and `nix`
signals. Wallpaper uses `walkdir`, `sha2`, and `rand`; its CLI only invokes
the configured `swww` backend for apply operations. The separate terminal
uses C11/CMake and ordinary Linux/POSIX interfaces. This separation is
broadly compatible with the intended compositor-independent architecture.

`cargo tree`, unused-dependency analysis, and Rust target/platform checks were
not run; no unused dependency is asserted. The optional
Smithay backend is only configured with Winit/Wayland/desktop features, not a
production DRM/udev/libseat backend.

## Corrections made during this audit

- Corrected the `onyx-term` app-sync test from nine results to the eight
  writers currently called by `app_sync_write_all`; the post-change CTest
  passed.
- Updated the Land and Shell architecture docs to state that the nested
  backend applies policy to basic XDG toplevels, while retaining the
  production-session gaps.
- Added the initial headless Wallpaper library/CLI, sample configuration,
  focused tests, and package-level verification.
- Reworked Core config reload to compare validated values instead of file
  modification times, propagate directory-read errors, and preserve the
  active configuration on failed reloads.
- Updated the workspace and README minimum Rust version to 1.93, matching the
  locked GTK dependency requirements.
- Documented the license mismatch rather than claiming an unverified
  top-level license.

## Technical debt and gaps

- The top-level `LICENSE` is GNU GPL-3.0, while
  `[workspace.package].license` and `apps/onyx-land/SMITHAY_NOTICE.md` declare
  MIT. The README now records this mismatch. It remains unresolved; the
  existing top-level license was preserved and no license choice was inferred.
- The root has no CI workflow that builds, formats, tests, and lints the Rust
  workspace. Existing CI only covers the C terminal.
- Full Rust workspace checks need GTK development libraries, which are absent
  in this environment. No root CI currently verifies the full workspace.
- The archived CMake cache is checkout-specific; build artifacts should not
  be used as evidence or distributed as source.
- Shell colors and spacing are locally hard-coded. Typography, iconography,
  reduced-motion behavior, and cross-app tokens have not been standardized.
- Pulse currently accepts only `ping` as a request method; workspace changes
  are represented as published events. `destination` is not a request router.
- Core reload is a library operation, not a daemon-connected file watcher or
  control signal. Event lag recovery still lacks an authoritative runtime
  state source. Configuration migrations are not implemented.
- `onyx-term` has a deliberately separate `.calm` format and upstream
  compatibility concerns; it should not be migrated as a side effect of Core
  configuration work.

## Architecture gap analysis

| Concern | Current support | Gap |
| --- | --- | --- |
| Shared types and Core | Registry, event envelope, error codes, config structs | No frozen compatibility policy or complete diagnostics surface |
| IPC | Versioned frames, same-user Unix socket, subscriptions | No general service routing, backpressure recovery contract, or persistence |
| Configuration | Strict TOML and validation in several components | Inconsistent component ownership, reload wiring, migration and preservation policy |
| Event system | In-process broadcast and Pulse forwarding | Broadcast is volatile; consumers need authoritative state recovery |
| Runtime lifecycle | Bounded scheduler and process readiness contract | Requested transitional states, resource limits, persistent health/failure state are missing |
| Component isolation | Process boundary for managed services; GTK isolated | No policy for process crash propagation across optional/essential components |
| Shell integration | Pulse bridge plus GTK layer-shell surfaces | Land does not yet implement layer-shell; workspace events do not prove full end-to-end integration |
| Compositor independence | No live Hyprland bridge; Land owns policy | Physical backend, session startup, and shell surface protocol are unfinished |
| Greeter/session | None found | PAM-backed user login and safe session launch do not exist |
| Resource management | Bounded startup concurrency and stop timeout | No whole-session CPU/memory policy or load measurement |

## Actual stopping point

The committed Git history cannot establish a last completed development phase:
it contains only the initial license commit, while the implementation files are
untracked. The current source snapshot does establish that Core/IPC/runtime
foundations, a GTK shell prototype, Land's policy, and an optional nested
Wayland development backend exist. The nested backend already applies policy
to basic XDG surfaces, but physical-display/session and shell layer-shell
integration remain incomplete.

The current snapshot now includes a first headless Wallpaper engine/CLI, with
focused package tests and Clippy passing. Core and the rest of the Rust
workspace still lack a full local verification run because required native
GTK development libraries are absent. Therefore the truthful stopping point
is a partially integrated early desktop foundation; it is not possible to say
from Git evidence that work stopped during or after a specific
Wallpaper/Core phase.
