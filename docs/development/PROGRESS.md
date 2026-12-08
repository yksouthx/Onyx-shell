# ONYX development progress

Last updated: 2026-12-08

## Last completed task

Added daemon-level Core configuration reload handling and runtime state
resynchronization events. `onyxctl status` and `onyxctl config reload` now
use the Pulse request interface, while the daemon responds to SIGHUP and
Pulse `ReloadConfigRequested` events with atomic `ConfigStore` reloads.
Pulse subscribers also trigger a runtime snapshot request after event lag.

## Current task

Verify the P1-02/P1-03 runtime reload and resynchronization implementation.
Full workspace checks still need a Rust toolchain and native GTK development
libraries in the execution environment.

## Completed functionality observed

- Rust workspace foundations for Core, Pulse, Fast Execute, daemon, `onyxctl`,
  Shell prototype, and Land policy/nested Smithay backend.
- Separate C terminal application with CMake/CTest.
- Strict TOML samples for Core, components, workspaces, Shell, widgets, and
  Wallpaper.
- Corrected stale Land documentation to reflect the nested backend's actual
  basic XDG-surface policy connection.
- Corrected the terminal app-sync test's expected count from nine to the
  implementation's eight registered writers.
- Added `onyx-wallpaper` and `onyx-wallpaper-cli`, a sample TOML config, and a
  headless `swww` backend adapter.
- Wallpaper supports recursive discovery, metadata indexing, duplicate
  detection, collection filtering, selection, random/next, and persisted
  current-selection state.
- Updated workspace and README Rust minimum to 1.93 to match locked
  dependency requirements.
- Core config reload validates a complete candidate before applying it,
  detects edits independent of mtime, resets to defaults after file removal,
  and preserves prior state on read/parse/validation errors.
- Removed the 6.7 GB ignored `target/` build-output directory and two
  redundant target-only archives (including one truncated archive).

## Remaining functionality

- Pulse now exposes status/components requests and rejects unknown destinations;
  focused routing and daemon E2E coverage was added, but cannot be executed
  until a Rust toolchain is available in this environment.
- Wallpaper's index is in-memory only; the `swww` adapter and apply commands
  need a live-daemon smoke test, and CLI/fake-backend tests remain to be added.
- Core event lag recovery still needs an authoritative state source, and the
  daemon has no config reload signal or file watcher.
- No Configurator or Greeter implementation.
- Land does not yet own a physical display/session or implement layer-shell.
- Shell is not integrated as an ONYX session.
- Full workspace check/tests remain blocked by missing GTK system
  development libraries; focused Wallpaper tests and Clippy pass.
- Strict Clippy across non-GTK packages also reports pre-existing
  `collapsible_if` warnings in Pulse and Fast Execute.
- Root/license declarations conflict and need an explicit maintainer decision.

## Verification performed

- Rust 1.93.0 was installed in isolated session storage for source
  verification.
- `cargo fmt --all -- --check`: passed.
- `cargo test --workspace --exclude onyx-shell`: passed, 38 unit tests and 3
  daemon E2E tests across Core, daemon, Fast Execute, Land, Pulse, Wallpaper,
  and CLI targets.
- Strict Clippy for Core, Pulse, Fast Execute, the daemon, and `onyxctl`
  passed with `-D warnings`.
- Expanded `onyxctl` with configuration display/reload, doctor diagnostics,
  widget inspection, wallpaper command forwarding, log retrieval, and initial
  theme inventory. Focused CTL tests and smoke checks passed.
- Added a GTK `onyx-configurator` application that loads and validates the
  shared Shell configuration schema and persists appearance/dock/workspace
  settings atomically. Native Pango/GTK packages are absent, so graphical
  compilation cannot complete in this environment.
- Added root Rust CI and environment-aware build/test scripts. The scripts
  build/test non-GTK members when GTK native packages are absent and preserve
  full-workspace verification when GTK dependencies are installed.
- Added `onyx-design` shared theme tokens for Classic Mono, Ruby, Purple, and
  Creamy, plus contrast-ratio and theme round-trip tests.
- Added periodic runtime health checks to the daemon and an unhealthy-active
  component failure test in Fast Execute.
- Added typed volume, brightness, media, and notification events to ONYX
  Core. `onyxctl watch` subscribes to them and the GTK Shell status surface
  consumes real published values.
- Added separate `onyx-widget-api`, `onyx-widget-engine`, and
  `onyx-widget-library` crates. Engine lifecycle and real Linux CPU/memory
  providers pass focused tests.
- Full `cargo test --workspace` reached the Shell/GTK dependency graph but
  could not compile because `gdk-pixbuf-2.0.pc` is absent from the shared
  environment.
- `cargo +stable fmt -p onyx-wallpaper -p onyx-wallpaper-cli`: passed.
- `cargo +stable test -p onyx-wallpaper -p onyx-wallpaper-cli`: passed,
  seven library tests; CLI harness compiled.
- `cargo +stable test --workspace --exclude onyx-shell`: passed, 35 tests
  across Core, daemon E2E, Fast Execute, Land, Pulse, Wallpaper, and CLI
  targets.
- `cargo +stable test -p onyx-core`: passed with 11 tests after config reload
  hardening.
- `cargo +stable clippy -p onyx-core --all-targets -- -D warnings`: passed.
- `cargo +stable fmt -p onyx-core -- --check`: passed.
- `cargo +stable clippy -p onyx-wallpaper -p onyx-wallpaper-cli --all-targets
  -- -D warnings`: passed.
- `cargo +stable clippy --workspace --exclude onyx-shell --all-targets --
  -D warnings`: blocked by pre-existing `collapsible_if` warnings in Pulse
  and Fast Execute.
- Wallpaper CLI smoke test passed for help, init, discover, list, collections,
  duplicates, and protection against overwriting an existing config.
- `cargo +stable check --workspace`: blocked because `gdk-pixbuf-2.0` system
  development files are missing.
- `cargo +stable test --workspace`: blocked by unavailable native GTK
  libraries during linking.
- `cargo +stable metadata --no-deps --format-version 1` and
  `cargo +stable fmt --all -- --check`: passed.
- Fresh CMake configure/build of `apps/onyx-term`: passed.
- Baseline CTest: 261 checks, one stale expected-count assertion failed.
- Post-correction CTest: passed, 1/1 test executable (261 checks).

## Known problems

- Full workspace verification is blocked only when building the GTK Shell:
  `gdk-pixbuf-2.0.pc` and related GTK development packages are absent from the
  shared environment.
- This checkout has one Git commit containing only `LICENSE`; extracted
  project files are untracked, so no implementation phase can be established
  from commit history.
- Root GPL-3.0 license text conflicts with MIT declarations in manifests and
  documentation.
- Archived `build/` cache refers to the source archive's original absolute
  path.
- No workspace-level CI workflow was found.

## Next recommended task

Continue P1-02 by defining authoritative runtime state and recovering from
event lag, then wire a safe Core reload trigger into the daemon. The workspace
CI and GTK-enabled full-workspace verification remain separate P0-01 work.
Do not build the graphical Wallpaper manager before the engine/backend
contract and integration tests exist.
