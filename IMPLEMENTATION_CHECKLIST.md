# ONYX Implementation Checklist

Status labels:

- `[x]` Implemented and applicable verification passed.
- `[~]` Partial or implemented but not fully verified.
- `[ ]` Missing.

## Verification snapshot

- [x] Rust 1.93 formatting check: `cargo fmt --all -- --check`.
- [x] Headless workspace test gate: `scripts/test.sh` passes for all non-GTK
  workspace members.
- [x] Strict lint: Core, Pulse, Fast Execute, daemon, CTL, design and widget
  crates pass `clippy -- -D warnings`.
- [~] Full workspace GTK gate: blocked by unavailable Pango/GDK-Pixbuf/GTK
  native development packages in the shared environment.
- [~] Arch/Nix package gates: source definitions exist, but no local Arch or
  Nix package build environment was available for verification.

## 1. Repository and workspace

- [x] Canonical Rust workspace and workspace package metadata: `Cargo.toml`
  - Evidence: `cargo` metadata/build scripts successfully select the Rust workspace.
- [x] Rust lockfile: `Cargo.lock`
  - Evidence: dependency resolutions are recorded and used by Cargo.
- [~] Arch `PKGBUILD`: `packaging/arch/PKGBUILD`
  - Evidence: source package definition exists, but no Arch build environment or package verification passed.
- [~] NixOS `flake.nix`: `packaging/nix/flake.nix`
  - Evidence: source flake exists, but no Nix build environment or `nix flake check` passed.
- [~] Packaged build metadata for desktop entry/service units
  - Evidence: user systemd service and Configurator desktop entry exist; no desktop session entry exists.
- [x] Build script: `scripts/build.sh`
  - Evidence: environment-aware non-GTK fallback and full build path when native GTK libraries exist.
- [x] Test script: `scripts/test.sh`
  - Evidence: executed successfully for non-GTK workspace members.
- [x] Root Rust CI: `.github/workflows/rust.yml`
  - Evidence: installs declared Rust 1.93 and native GTK dependencies, formats, builds, tests, and lints.
- [x] Complete installation documentation
  - Evidence: `docs/INSTALLATION.md` documents build, test, user configuration, daemon startup, prototype launch, Wallpaper setup, package artifacts and exact session blockers.
- [x] Dependency documentation
  - Evidence: `docs/BUILD_DEPENDENCIES.md`, Arch, Nix and CI metadata document Rust, GTK, Pango, Wayland and package dependencies.

## 2. ONYX Core

- [x] Central TOML merge and atomic reload: `crates/onyx-core/src/config.rs`
  - Evidence: 13 Core tests include migration, invalid reload, unchanged reload, removal, directory-read failure, and unchanged timestamps.
- [x] Strict Core validation and defaults: `crates/onyx-core/src/config.rs`
  - Evidence: unit tests and `cargo test -p onyx-core`.
- [x] Configuration migrations
  - Evidence: Core migration upgrades missing/zero `[core].version` values; migration unit test is present.
- [x] Safe private configuration writes for Shell and widgets: `apps/onyx-shell/src/lib.rs`
  - Evidence: shell/widget save paths use private temporary files and rename; widget round-trip test passed.
- [~] Safe writes for every configuration file
  - Evidence: Core reload has no public safe save API; Wallpaper and Shell have private atomic saves, but component/workspace writes do not.
- [x] Component registry and dependency validation: `crates/onyx-core/src/component.rs`
  - Evidence: duplicate, lookup, dependency order, and cycle tests pass.
- [x] Lifecycle transition validation: `crates/onyx-core/src/lifecycle.rs`
  - Evidence: transition unit tests pass.
- [~] Complete lifecycle state model
  - Evidence: states include stopped/starting/active/suspended/resuming/failed, but no separate registered/initializing/stopping states.
- [x] Structured stderr tracing: `crates/onyx-core/src/logging.rs`
  - Evidence: tracing subscriber implementation and strict package build checks pass.
- [~] Persistent logs and rotating log retrieval
  - Evidence: `onyxctl logs` invokes journald; no ONYX-owned persistent log store or rotation exists.
- [~] Diagnostics and system information interfaces
  - Evidence: `onyxctl doctor` checks local config, runtime socket, XDG runtime, and `swww`; no complete system-information API exists.
- [x] Shared error conventions and codes: `crates/onyx-core/src/error.rs`
  - Evidence: typed `OnyxError` and numeric `ErrorCode` definitions compile and are used by runtime code.

## 3. ONYX Runtime

- [x] Component registration: `crates/onyx-core/src/component.rs`, `apps/onyx-core-daemon/src/main.rs`
  - Evidence: daemon loads component manifests and registers native process controllers.
- [x] Dependency-aware startup: `crates/onyx-fast-exec/src/scheduler.rs`
  - Evidence: dependency, cycle, missing dependency, and sequential/bounded scheduling tests pass.
- [x] Runtime state tracking: `crates/onyx-fast-exec/src/scheduler.rs`
  - Evidence: registry state transitions and snapshot event implementation pass focused tests.
- [x] Readiness handshake: `crates/onyx-fast-exec/src/process.rs`
  - Evidence: process controller waits for `ONYX_READY <component-id>` and test coverage exists.
- [x] Shutdown procedure: `crates/onyx-fast-exec/src/scheduler.rs`
  - Evidence: reverse-dependency shutdown test passes.
- [x] Periodic health monitoring: `crates/onyx-fast-exec/src/scheduler.rs`, `apps/onyx-core-daemon/src/main.rs`
  - Evidence: daemon polls every 30 seconds and unhealthy-active test passes.
- [x] Failure reporting and bounded retries: `crates/onyx-fast-exec/src/scheduler.rs`
  - Evidence: automatic/manual retry and failure-history tests pass.
- [~] Essential/optional component policy
  - Evidence: dependency and failure isolation exist, but no explicit essential/optional policy or resource policy exists.
- [x] Persistent failure diagnostics
  - Evidence: Fast Execute writes capped failure history to private XDG-state JSON and `onyxctl diagnostics` displays it.
- [~] Resource limits
  - Evidence: startup concurrency, startup timeout, stop timeout, and retry limits exist; CPU/memory/cgroup policies do not.
- [x] Runtime state snapshot IPC: `crates/onyx-core/src/event.rs`, `crates/onyx-pulse/src/server.rs`
  - Evidence: Pulse components/status tests pass.

## 4. ONYX IPC

- [x] Versioned length-prefixed Unix-socket protocol: `crates/onyx-pulse/src/{frame,protocol}.rs`
  - Evidence: protocol tests pass and incompatible versions are rejected.
- [x] Same-user peer UID validation: `crates/onyx-pulse/src/server.rs`
  - Evidence: Linux peer credentials are checked against process UID.
- [x] Private socket permissions: `crates/onyx-pulse/src/server.rs`
  - Evidence: socket is mode `0600` where filesystem permissions permit it.
- [x] Request/response and event subscriptions: `crates/onyx-pulse/src/{client,server}.rs`
  - Evidence: ping, status, components, subscribe, publish, and unknown-destination tests pass.
- [~] Typed destination router
  - Evidence: unknown destinations are rejected, but no routed service registry or destination-specific handler exists.
- [x] Publish failure acknowledgement: `crates/onyx-pulse/src/server.rs`
  - Evidence: server now returns an error response instead of silently acknowledging.
- [~] Durable delivery and bounded backpressure
  - Evidence: broadcast channel and lag recovery exist, but no durable queue or delivery persistence exists.
- [x] Subscriber lag recovery contract: `crates/onyx-pulse/src/server.rs`, `apps/onyx-core-daemon/src/main.rs`
  - Evidence: lagging Pulse subscribers and daemon consumer request/publish runtime snapshots.
- [x] Oversize frame test coverage
  - Evidence: `crates/onyx-pulse/src/frame.rs` tests zero, oversized incoming, and oversized outgoing frames; 6 Pulse tests pass.

## 5. Widget API, engine and library

- [x] Separate `onyx-widget-api` crate
  - Evidence: `crates/onyx-widget-api/src/lib.rs` defines manifests, dimensions, lifecycle and trait; package test target builds.
- [x] Separate `onyx-widget-engine` crate
  - Evidence: `crates/onyx-widget-engine/src/lib.rs` registers, initializes, suspends, resumes, updates and stops widgets; lifecycle test passes.
- [x] Separate `onyx-widget-library` crate
  - Evidence: `crates/onyx-widget-library/src/lib.rs` provides real clock and `/proc` CPU/memory providers; 2 library tests pass.
- [~] Widget configuration schema and validation
  - Evidence: `ShellConfig`/`WidgetConfig` in `apps/onyx-shell/src/lib.rs` validate ID, dimensions, refresh, and placement; no standalone widget API/registry.
- [x] Widget lifecycle
  - Evidence: `onyx-widget-api::WidgetLifecycle` and `onyx-widget-engine` suspend/resume/shutdown lifecycle test pass.
- [x] Clock widget
  - Evidence: `onyx-widget-library::ClockWidget` reports real Unix time and its manifest test passes.
- [~] Calendar widget
  - Evidence: no calendar implementation exists.
- [x] CPU monitor
  - Evidence: `onyx-widget-library::SystemWidget` reads `/proc/stat` and reports CPU usage; Linux test passes.
- [x] Memory monitor
  - Evidence: `onyx-widget-library::SystemWidget` reads `/proc/meminfo` and reports memory usage; Linux test passes.
- [ ] Workspace indicator widget
  - Evidence: top bar workspace buttons exist, but no widget-engine workspace widget exists.
- [ ] Network monitor
  - Evidence: no network interface/provider implementation exists.
- [~] Media widget and controls
  - Evidence: `crates/onyx-mpris` implements a partial zbus client and `MediaWidget` exposes controls; no shared provider, GUI integration, artwork pipeline, or live-player tests exist.
- [ ] Battery widget
  - Evidence: no battery provider exists.
- [x] System status widget as standalone widget
  - Evidence: `onyx-widget-library::SystemWidget` provides real CPU/memory snapshots and is tested.
- [~] Configurable update intervals
  - Evidence: widget config has `refresh_ms` and timers use it; validation range exists.
- [x] Hidden-widget suspension
  - Evidence: Widget Engine suspend/resume lifecycle test passes; GTK timer suspension remains Shell-specific.
- [ ] Event-driven updates and redraw reduction
  - Evidence: no standalone engine or redraw metrics exist.
- [~] Trusted built-in Rust widget registry
  - Evidence: API, engine and library exist and pass tests, but Shell still hardcodes embedded widgets instead of consuming the engine.

## 6. ONYX Shell

- [~] Top bar
  - Evidence: GTK top panel exists with workspaces, status, and clock; native GTK build is unverified in this environment.
- [~] Dock
  - Evidence: pinned desktop-entry launch buttons and layer-shell window exist; running-app indicators/autohide are absent.
- [~] Application launcher
  - Evidence: Gio `AppInfo::all()` discovery and search launch exist; GTK build is unverified.
- [~] Categories and keyboard navigation
  - Evidence: search entry exists, but category list and complete keyboard navigation are not verified.
- [~] Notification center
  - Evidence: Shell popover and real notification-event history/dismissal UI exist in source, but freedesktop service integration and native GTK verification are missing.
- [~] OSD
  - Evidence: transient GTK layer-shell windows exist for volume, brightness and media events; native GTK build and real audio/brightness backends remain unverified.
- [ ] Control Center
  - Evidence: no centralized control center exists.
- [ ] Dashboard
  - Evidence: standalone widget surfaces exist, but no coherent dashboard exists.
- [ ] Network/audio/battery indicators
  - Evidence: no real provider integration exists.
- [~] Configurable layout
  - Evidence: panel/dock/monitor/widget TOML settings exist.
- [x] Workspace Pulse bridge
  - Evidence: Shell publishes workspace commands and handles workspace/fullscreen events over Pulse.
- [~] Application launching by desktop entry
  - Evidence: `gio::AppInfo` launch and app-ID lookup are implemented; no native visual verification exists.
- [~] Shell/Land layer-shell integration
  - Evidence: Shell requests layer-shell, Land does not implement layer-shell; not verified end-to-end.

## 7. Wallpaper

- [x] Discovery and recursive metadata indexing: `crates/onyx-wallpaper/src/lib.rs`
  - Evidence: tests pass for nested discovery, missing roots, duplicates, and metadata.
- [x] Collections and filtering: `crates/onyx-wallpaper/src/lib.rs`
  - Evidence: collection filtering tests pass.
- [x] Random/next/selection: `crates/onyx-wallpaper/src/lib.rs`
  - Evidence: unit tests pass.
- [x] Private persisted selection state: `apps/onyx-wallpaper/src/main.rs`
  - Evidence: JSON state writes use private temporary files.
- [x] Backend abstraction: `WallpaperBackend`, `SwwwBackend`
  - Evidence: trait, factory, and backend error propagation compile and unit tests pass.
- [x] Fake `swww` backend process test
  - Evidence: `onyx-wallpaper` test starts a fake executable and verifies success/error propagation.
- [~] Live `swww` smoke test
  - Evidence: fake backend test passes; no live daemon test was found.
- [x] Headless CLI: `apps/onyx-wallpaper/src/main.rs`
  - Evidence: CLI package builds and smoke tests were previously recorded.
- [~] CLI/fake-backend automated tests
  - Evidence: library fake-backend test and CLI harness build pass; no end-to-end CLI process test suite was found.
- [ ] Persistent in-memory/disk wallpaper index
  - Evidence: catalog is rebuilt per invocation and no index cache exists.
- [ ] Shell integration
  - Evidence: no wallpaper Shell surface exists.
- [ ] Native Land integration
  - Evidence: no native compositor wallpaper backend exists.

## 8. ONYX CTL

- [x] `onyx status`: `apps/onyxctl/src/main.rs`
  - Evidence: Pulse status request test and package smoke checks pass.
- [x] `onyx version`: `apps/onyxctl/src/main.rs`
  - Evidence: prints package version in CLI smoke test.
- [x] `onyx doctor`: `apps/onyxctl/src/main.rs`
  - Evidence: executable implementation checks config, runtime socket, XDG runtime and `swww`; no automated test suite.
- [x] `onyx components`: `apps/onyxctl/src/main.rs`
  - Evidence: requests snapshot and daemon E2E test passes.
- [x] `onyx config`: `apps/onyxctl/src/main.rs`
  - Evidence: show/reload commands exist and invalid-action test passes.
- [x] `onyx wallpaper`: `apps/onyxctl/src/main.rs`
  - Evidence: forwards real arguments to discovered `onyx-wallpaper` executable.
- [x] `onyx widgets`: `apps/onyxctl/src/main.rs`
  - Evidence: parses and prints widget TOML.
- [x] `onyx themes`: `apps/onyxctl/src/main.rs`
  - Evidence: lists theme IDs, but not persistent theme selection.
- [~] Theme management
  - Evidence: theme IDs and Configurator selection exist, but no standalone theme save/application contract is verified.
- [x] `onyx logs`: `apps/onyxctl/src/main.rs`
  - Evidence: executes `journalctl` for `onyx-core-daemon.service`; no automated test suite.
- [x] Actionable unknown-command/help behavior
  - Evidence: usage text is printed and unknown config actions return errors.

## 9. ONYX Configurator

- [~] Graphical GTK Configurator
  - Evidence: `apps/onyx-configurator/src/main.rs` exists; Pango/GTK native compilation is blocked in this environment.
- [x] Shared Shell configuration model
  - Evidence: depends on `onyx-shell`, loads `ShellConfig`, and uses `save_shell_to`.
- [x] Appearance/theme selection fields
  - Evidence: four theme IDs and accent RGB controls are implemented in source.
- [~] Wallpaper management
  - Evidence: no wallpaper UI exists.
- [~] Widget management
  - Evidence: no widget enable/edit UI exists.
- [~] Dock/top-bar configuration
  - Evidence: dock and panel height/workspace controls exist; top-bar layout controls do not.
- [~] Notifications settings
  - Evidence: no notification settings UI exists.
- [~] Runtime status and diagnostics
  - Evidence: runtime Pulse status check exists; diagnostics UI is absent.
- [x] Atomic validated persistence
  - Evidence: shared `save_shell_to` validates and atomically renames private files; source round-trip test exists.

## 10. Design system

- [x] Shared Rust design crate: `crates/onyx-design/src/lib.rs`
  - Evidence: theme IDs, accents, spacing/radius constants, and contrast helper have tests.
- [x] Classic Mono theme
  - Evidence: `Theme::ClassicMono` is implemented and tested.
- [x] Ruby theme
  - Evidence: `Theme::Ruby` is implemented and tested.
- [x] Purple theme
  - Evidence: `Theme::Purple` is implemented and tested.
- [x] Creamy theme
  - Evidence: `Theme::Creamy` is implemented and tested.
- [~] Shared design tokens across applications
  - Evidence: design crate exists, but Shell CSS remains hardcoded and only uses an RGB accent.
- [ ] Accessibility contrast acceptance
  - Evidence: contrast helper exists, but no WCAG token-pair acceptance tests or visual review exist.
- [ ] Reduced-motion behavior
  - Evidence: no GTK reduced-motion integration exists.
- [~] Icon policy and typography specification
  - Evidence: design constants omit font family, icon policy, and complete typography scale.

## 11. ONYX Land

- [~] Compositor-independent workspace/window policy
  - Evidence: policy tests pass for layouts, fullscreen, focus, transitions and workspaces.
- [~] Optional Smithay nested development backend
  - Evidence: source and explicit `--nested` runner exist; native Smithay build not verified here.
- [ ] Physical DRM/KMS output backend
  - Evidence: no DRM/KMS implementation exists.
- [ ] Seat/input/session integration
  - Evidence: nested basic input exists; libseat/udev/logind/physical seat integration is missing.
- [ ] Output hotplug
  - Evidence: policy output removal exists, but no live udev/hotplug implementation exists.
- [ ] Internal or WLR layer-shell support
  - Evidence: no layer-shell protocol handler exists.
- [ ] Shell-to-Land integration
  - Evidence: no launch/session ownership and no verified layer-surface integration exists.
- [ ] Installed desktop session entry
  - Evidence: no session/desktop entry or display-manager integration exists.
- [ ] Window rules
  - Evidence: no rule schema/engine exists.
- [ ] Full physical input/output acceptance
  - Evidence: no hardware tests exist.

## 12. ONYX Greeter

- [ ] Greeter application
  - Evidence: no `onyx-greeter` crate or application exists.
- [ ] PAM authentication
  - Evidence: no PAM integration exists.
- [ ] Session selector
  - Evidence: no session selector exists.
- [ ] Safe greeter/Compositor/session lifecycle
  - Evidence: no graphical greeter or display-manager entry exists.
- [ ] Greeter security boundaries
  - Evidence: no implementation or tests exist.

## 13. Platform integration

- [x] XDG config/state directories
  - Evidence: Core, Shell, Wallpaper and CTL implement XDG env or HOME fallbacks.
- [x] Desktop-entry launch in Shell
  - Evidence: Gio `AppInfo` launch implementation exists.
- [~] Freedesktop notifications
  - Evidence: typed event contract exists, but no freedesktop notification server/client exists.
- [~] Wayland integration
  - Evidence: Shell layer-shell and nested Land source exist; no end-to-end native session verification.
- [ ] Standard audio integration
  - Evidence: no PipeWire/PulseAudio backend exists.
- [ ] Network integration
  - Evidence: no NetworkManager backend exists.
- [ ] Battery/power integration
  - Evidence: no `/sys/class/power_supply` or UPower provider exists.
- [~] Linux distribution independence
  - Evidence: workspace source avoids distribution forks; Arch and Nix source definitions exist but are not locally package-build verified.

## 14. Security

- [x] Socket peer UID checks
  - Evidence: Pulse server validates Linux peer credentials.
- [x] Restricted socket permissions
  - Evidence: Pulse socket creation requests `0600`.
- [x] Configuration validation
  - Evidence: Core, Shell, Widget and Wallpaper validation tests exist.
- [x] Private configuration/state writes
  - Evidence: private temporary writes used by Shell/Widget/Wallpaper.
- [x] IPC frame limits and validation
  - Evidence: Pulse protocol, frame limits and zero/oversized incoming/outgoing boundary tests pass.
- [x] No arbitrary shell-string execution in desktop entry launch
  - Evidence: Gio `AppInfo` launch is used.
- [~] Component process isolation
  - Evidence: native process controller and process groups exist, but no cgroup/resource isolation.
- [ ] No plaintext credentials
  - Evidence: no authentication implementation exists, so no credential storage exists, but PAM boundary remains missing.

## 15. Performance

- [~] Bounded startup and retries
  - Evidence: concurrency, timeout and retry bounds exist.
- [~] Hidden widget suspension
  - Evidence: GTK widget timers stop when hidden.
- [ ] Low idle CPU/memory measurement
  - Evidence: no hardware baseline or benchmark artifact exists.
- [ ] Startup measurement
  - Evidence: no recorded startup benchmark exists.
- [ ] Redraw and frame measurement
  - Evidence: no GTK/Land frame metrics exist.
- [ ] Reduced motion implementation
  - Evidence: no reduced-motion integration exists.
- [ ] Resource policy implementation
  - Evidence: no CPU/memory/cgroup limits exist.

## 16. Testing

- [x] Core unit tests
  - Evidence: `cargo test -p onyx-core` passes.
- [x] Pulse unit/integration tests
  - Evidence: Pulse tests cover ping, publish, subscription, version mismatch and routing.
- [x] Runtime unit tests
  - Evidence: dependency, retry, health, process and shutdown tests pass.
- [x] Land policy unit tests
  - Evidence: layout, workspace, fullscreen and transition tests pass.
- [x] Wallpaper unit tests
  - Evidence: discovery, duplicate, missing path, selection and config tests pass.
- [x] Daemon E2E tests
  - Evidence: ping, workspace, reload/status and SIGTERM tests pass.
- [x] CTL unit tests
  - Evidence: widget parsing and invalid config action tests pass.
- [~] GTK/Configurator tests
  - Evidence: source exists but native GTK build/tests are blocked.
- [~] Live wallpaper backend tests
  - Evidence: no live `swww` daemon test exists.
- [x] Oversize frame/failure tests
  - Evidence: Pulse tests cover protocol mismatch, unknown destinations and zero/oversized frame boundaries.
- [x] Headless workspace test script
  - Evidence: `scripts/test.sh` passed after excluding GTK members.
- [~] Full workspace test
  - Evidence: blocked by missing Pango/GDK-Pixbuf/GTK native packages.
- [x] Strict formatting
  - Evidence: `cargo fmt --all -- --check` passes.
- [x] Strict lint for Core/Pulse/Fast Execute/daemon/CTL/design/widget
  - Evidence: package-specific `cargo clippy ... -D warnings` passed.

## 17. Packaging and distribution

- [~] Arch `PKGBUILD`
  - Evidence: `packaging/arch/PKGBUILD` exists; no local Arch build was verified.
- [~] NixOS `flake.nix`
  - Evidence: `packaging/nix/flake.nix` exists; no local Nix build was verified.
- [~] Systemd user service unit
  - Evidence: `packaging/systemd/onyx-core-daemon.service` exists; no systemd integration test was run.
- [ ] Desktop session entry
  - Evidence: no Wayland session `.desktop` entry exists.
- [~] Desktop application entries
  - Evidence: `packaging/desktop/onyx-configurator.desktop` exists; no desktop database/install test was run.
- [ ] Install/uninstall scripts
  - Evidence: no maintained installer exists.
- [ ] Graphical installer
  - Evidence: explicitly outside current implementation and no application exists.

## 18. Documentation

- [x] Root README
  - Evidence: build/run/status and component overview exist.
- [x] Architecture documentation
  - Evidence: architecture, IPC, runtime, Shell/Land, widget and performance docs exist.
- [x] Core/configuration documentation
  - Evidence: Core, Pulse, Fast Execute, configuration and integration docs exist.
- [x] Known-defect and limitation documentation
  - Evidence: audit, progress and `RELEASE_NOTES.md` document blockers and verification limits.
- [x] Native dependency documentation
  - Evidence: `docs/BUILD_DEPENDENCIES.md` documents Rust, GTK, Wayland and production Land dependencies.
- [~] Release notes/Alpha freeze
  - Evidence: `RELEASE_NOTES.md` documents implementation and blockers; no maintainer-approved final alpha freeze exists.

## 19. License

- [~] Consistent top-level license
  - Evidence: GPL-3.0 `LICENSE` conflicts with MIT workspace metadata; no maintainer decision recorded.
- [x] Third-party terminal notice
  - Evidence: `apps/onyx-term/README.md` and repository documentation preserve upstream context.
