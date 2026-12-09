# ONYX Configuration Language Checklist

Status: `[x]` implemented and verified, `[~]` partial or unverified, `[ ]` missing.
Every `[x]` item includes implementation and test evidence.

## Language and compiler

- [~] Desktop declaration grammar, nested bars/docks/panels, imports and values
  - Evidence: `crates/onyx-language/src/config.rs`; desktop example parser, format round-trip and type validation tests pass. Imports are recorded but not resolved.
- [~] Parser and source diagnostics
  - Evidence: `crates/onyx-language/src/config.rs`; malformed values, duplicate properties, indentation, and line-aware parse errors are tested. The legacy widget parser remains a separate grammar.
- [~] Typed properties and validation
  - Evidence: known desktop, bar, panel, and dock properties have type checks; there is no complete schema registry or unknown-property rejection.
- [~] Variables, reusable values, profiles and inheritance
  - Evidence: variable declarations, `$reference` resolution, cycle detection, named profiles and profile bar overrides pass unit tests. Environment-specific conditionals and full inheritance merge remain missing.
- [~] Import/module dependency resolution and conflict detection
  - Evidence: local `.onyx` imports resolve relative to the source directory and built-in `onyx-*` modules are registered as external; module merge/conflict detection remains missing.
- [~] Deterministic serialized configuration output
  - Evidence: `compile_config` serializes ordered maps, with a deterministic-output test. Output is an AST representation, not a runtime-ready shell configuration.
- [~] CLI `config check`, `validate`, `format`, `build`, `diff`, `explain`, and JSON `export`
  - Evidence: implemented in `apps/onyxctl/src/main.rs`; language and CLI test suites cover parser/validator entry points. `build` creates a JSON AST artifact under the ONYX state directory without overwriting existing files. Export supports JSON and supported shell TOML.
- [~] CLI migration, rollback, backups and generated-native external configs
  - Evidence: `onyx_language::migrate_toml_directory` plus `onyxctl config migrate` implement dry-run and real copies for shell/widget TOML, Lucid `defaults/prefs.json`, and Lucid keybind JSON. Widget packs are split into one-widget `.onyx` files and unsupported JSON/TOML is preserved as safety copies. Existing files are never overwritten. Rollback, backups and remaining native exporters are missing.

## Shell configuration domains

- [~] Desktop appearance, bar/dock declarations and widget ordering in source syntax
  - Evidence: `configs/desktop.onyx` parses, validates and format-round-trips. `ShellConfig::load_user` now prefers `desktop.onyx` and maps supported theme/workspace/bar/dock/accent values.
- [~] Runtime integration for bars, panels, widgets and dynamic visibility
  - Evidence: supported desktop appearance values load through `onyx_shell::ShellConfig::load_onyx_from`; widget ordering, dynamic visibility and layout rendering remain absent.
- [~] Themes/design tokens, resources, wallpaper effects and reusable components
  - Evidence: Lucid Quickshell palettes migrate to named ONYX theme declarations and real theme smoke checks pass. Runtime theme tokens, wallpaper effects and reusable resource components remain missing.
- [ ] Workspaces, window rules, shortcuts, input, displays and animations
- [ ] Startup services, audio/media, notifications, control center and integrations

## Resource and migration systems

- [~] Unified resource resolution, path policy, validation and caching
  - Evidence: `ResourceManager` scans and SHA-256 indexes image/icon/font/theme/widget/animation/sound resources and rejects unsafe names; predictable runtime lookup integration remains missing.
- [~] TOML/YAML/JSON and desktop-format discovery, conversion and migration reports
  - Evidence: migrator discovers known TOML and Lucid JSON, recursively discovers unknown TOML/JSON/YAML/YML files, and emits migration reports/safety copies. Format-specific conversion for unknown desktop formats remains missing.
- [~] External application config exporters and feature-parity verification
  - Evidence: `onyxctl config export --toml` exports supported desktop shell fields and `--lucid-keybinds` exports named shortcuts. Hyprland Lua/window-rule/export and other external native exporters remain missing.
- [~] Inventory of available configuration sources
  - Evidence: `DESKTOP_MIGRATION_CHECKLIST.md` records repository TOML files, the inspected user config directory, and the supplied Lucid repository sources. No active local desktop profile was available.
- [x] Reproducible QML-to-ONYX source conversion
  - Evidence: `scripts/rewrite_qml.py` converts all 569 QML sources into individually labeled component folders plus `configs/components.onyx`; all 570 ONYX files passed `onyxctl config check`. Runtime execution mapping remains partial.

## Verification

- [x] Desktop example parser, property-type and invalid-bar-position tests
  - Evidence: `cargo test -p onyx-language`.
- [x] Canonical format round-trip of `configs/desktop.onyx`
  - Evidence: `example_file_formats_and_parses_without_losing_configuration` in `crates/onyx-language/src/config.rs`.
- [~] CLI and broader workspace integration
  - Evidence: `cargo test -p onyxctl` passes 3 tests and `cargo test -p onyx-language --lib` passes 22 tests. Real Lucid JSON/Lua migration generated valid desktop/keybind/theme/review ONYX files and recursive unknown-format discovery passes tests. Shell GTK integration reaches native dependencies but cannot complete because Ubuntu lacks the `gtk4-layer-shell-0 >= 1` package; desktop source loading remains unverified end-to-end in this environment.
- [ ] Full external migration examples and end-to-end shell behavior tests
