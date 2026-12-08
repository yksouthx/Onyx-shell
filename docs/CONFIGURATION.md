# Configuration

User files live under `$XDG_CONFIG_HOME/onyx` or `~/.config/onyx`.

- `core.toml`: Core configuration.
- `core.d/*.toml`: ordered fragments merged into Core configuration.
- `components.toml`: registered component definitions, including executable path, optional args, explicit environment, and working directory.
- `workspaces/<id>.toml`: workspace selection and execution limits.
- `widgets.toml`: versioned desktop widget instances, stored separately from
  shell preferences so layout edits do not rewrite `shell.toml`.

Examples are in `configs/`. Core rejects unknown keys and validates the merged result before applying it. Workspace files reject unknown keys and enforce limits. Component executables must be absolute. Never put secrets in workspace or component files; they are ordinary user-readable configuration.

The sample service currently reads configuration at startup. Runtime reload support is available through the Core library API but has not yet been connected to a daemon signal or watcher.

## Desktop widgets

`widgets.toml` is optional. It supports up to 64 instances of the native
`clock` and `system` widgets. Instances have stable IDs, dimensions, display,
workspace, fixed coordinates, z-order, and refresh interval (1–60 seconds).
Unsupported
widget kinds and placement modes are rejected instead of displayed as if they
worked. The file is validated before the shell creates its surfaces.

```toml
version = 1

[[widgets]]
id = "desk-clock"
kind = "clock"
x = 32
y = 80
width = 240
height = 112
placement = "fixed"
refresh_ms = 30000

[[widgets]]
id = "system-overview"
kind = "system"
x = 32
y = 208
width = 280
height = 120
monitor = "DP-1" # optional; without it the first active output is used
workspace = 1    # optional; without it the widget is available on each workspace
refresh_ms = 2000
```

An optional starting example is in [`configs/widgets.toml`](../configs/widgets.toml).
Copy it to `~/.config/onyx/widgets.toml` to enable those sample instances.

The shell stores widget settings through an atomic, user-only (`0600`) write
when its widget store API is used. Current layout editing is by configuration;
the visual editor, adaptive/anchored placement, media, wallpaper, and additional
widget kinds are still future work. Widget refresh timers stop while their
window is hidden by a workspace or fullscreen transition.
