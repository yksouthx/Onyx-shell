# ONYX Language

ONYX source uses `.onyx` files and a native Rust parser. The current desktop
configuration grammar is a validated authoring/serialization layer; the shell
runtime reads `~/.config/onyx/desktop.onyx` when present and maps supported
theme, workspace, bar-height, dock and accent values. TOML remains the fallback
and the migrated file is never activated automatically.

## Desktop configuration

```onyx
import onyx-shell
import onyx-widgets

desktop "main":
    theme: "classic-mono"
    appearance: (transparency: true, blur: true, corner_radius: 14)

    bar "top":
        position: "top"
        height: 38
        widgets: (system.clock(), system.network())

    dock "main":
        position: "bottom"
        alignment: "center"
        floating: true
```

The complete parser example is [`configs/desktop.onyx`](../configs/desktop.onyx).
Supported values are strings, numbers, booleans, arrays, objects/tuples and
function-call references with positional or named arguments. Object maps are
ordered for deterministic serialization. The current schema checks known
desktop, bar, panel and dock properties; it does not resolve imports, resources,
themes, widget calls, variables, profiles or unknown-property schemas.

Imports are recorded but dependency resolution and module registration are not
implemented. Desktop and widget documents currently use separate parsers.

## Widget syntax

```onyx
import onyx-widgets

widget "example":
    display: (
        media.player(source: "mpris", variant: "card")
    )
```

A widget declares sections such as `display`, `layout`, `style`, `shapes`,
`window` and `behavior`. The widget validator rejects missing widget
declarations and malformed syntax, but component schemas are not registered.

## Configuration commands

- `onyxctl config check FILE` and `validate FILE` parse and validate an ONYX desktop document.
- `onyxctl config format FILE` prints canonical formatted ONYX source to stdout.
- `onyxctl config build FILE` writes the serialized configuration AST under
  `$XDG_STATE_HOME/onyx/generated/` (or `~/.local/state/onyx/generated/`).
  Existing output is never overwritten.
- `onyxctl config export FILE [OUTPUT] [--json|--toml|--lucid-keybinds]` writes or
  prints JSON, supported shell TOML, or Lucid keybind JSON. JSON is the default;
  `--toml` exports theme/workspace/panel/dock fields; `--lucid-keybinds` exports
  named shortcut declarations.
- `onyxctl config diff FILE FILE` compares validated serialized documents.
- `onyxctl config explain FILE [PROPERTY]` prints the document or a JSON property.
- `onyxctl config migrate [SOURCE] [OUTPUT] [--dry-run]` discovers shell/widget/workspace TOML.
  Dry runs emit a JSON report without writing. Real migrations create copies under
  the requested output directory and refuse to overwrite existing files. Lucid
  `defaults/prefs.json` maps bar/dock height, dock enablement and theme accent
  while preserving layout/style fields as comments. Unsupported files are preserved
  with migration status recorded as unsupported.

These are compiler foundations, not a runtime build of the desktop. Build/export
JSON represents the current parser AST and is not accepted by ONYX Shell as a
replacement for its TOML settings.

The separate widget CLI currently provides:

- `onyxctl widget validate FILE`
- `onyxctl widget list`
- `onyxctl ui check FILE`
- `onyxctl ui inspect FILE`
- `onyxctl ui run FILE`
- `onyxctl ui preview FILE`

Rendering and backend execution are not implemented; `ui run` and `ui preview`
return an explicit not-implemented error. `widget list` does not discover
installed packs.
