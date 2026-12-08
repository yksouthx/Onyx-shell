# ONYX development progress

Last updated: 2026-12-08

## Last completed task

Hardened ONYX Core's configuration reload after implementing the headless
Wallpaper library/CLI and completing the repository audit, architecture gap
analysis, design-system audit, and prioritized roadmap. The existing
top-level GPL-3.0 `LICENSE` was preserved because the archive's MIT copy
conflicted.

## Current task

Continue P1-02 by defining event lag recovery and daemon reload integration.
Core config reload now validates and applies complete candidates atomically;
full workspace checks still need native GTK development libraries. See
[REPOSITORY_AUDIT.md](REPOSITORY_AUDIT.md) and
[IMPLEMENTATION_ROADMAP.md](IMPLEMENTATION_ROADMAP.md).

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
