# Desktop Configuration Migration Checklist

The active desktop setup was not changed. The inspected user config directory
contained only `/home/codespace/.config/fish/conf.d/rustup.fish` and a VS Code
first-run marker. The supplied [Lucid repository](https://github.com/Sn3akyy1/lucid)
was also inspected as a migration source; it is a Hyprland/Quickshell desktop
project, not a local `~/.config` snapshot, and was not cloned, installed, or
modified. No ONYX runtime cutover was attempted.

Status: `[x]` implemented and verified, `[~]` partial or unverified, `[ ]` missing.

## User configuration discovered

| Original file | Existing responsibility | ONYX replacement | Status / verification |
|---|---|---|---|
| `/home/codespace/.config/fish/conf.d/rustup.fish` | Rustup shell initialization | None; external shell initialization is not currently modeled | `[ ]` No converter or behavior-parity test |
| `/home/codespace/.config/vscode-dev-containers/first-run-notice-already-displayed` | VS Code environment marker | None; not a desktop preference | `[ ]` Preserved; no migration attempted |

No existing user bar, dock, widget pack, theme, wallpaper, keybinding, window
rule, animation, monitor, application, or compositor configuration was found in
the inspected local `~/.config` tree. Lucid's corresponding source files are
inventoried below.

## Supplied Lucid repository inventory

Responsibilities were identified from the repository README, file tree, and
the listed configuration sources. ONYX replacements below are target areas,
not claims of behavioral parity.

| Original file(s) | Original functionality | ONYX replacement | Status / verification |
|---|---|---|---|
| `support/hypr/hyprland.lua`, `support/hypr/modules/*.lua` | Hyprland compositor setup and Lua configuration modules | Desktop/compositor settings and runtime integrations | `[ ]` Parser has no Hyprland model/exporter; original source remains remote and untouched |
| `support/hypr/keybinds.json` | Named exec/Lua keybindings for launcher, windows, workspaces, media, hardware keys and screenshots | `shortcuts` and typed action declarations | `[ ]` No action schema, command/Lua safety model, exporter, or parity test |
| `support/hypr/modules/windowrules.lua`, `layerrules.lua` | Window matching, floating, sizing, focus, blur and layer rules | Window/layer rule declarations | `[ ]` No rule grammar/exporter |
| `support/hypr/modules/animations.lua` | Named easing curves and Hyprland animation speeds/styles | Animation tokens/transitions | `[ ]` No animation model or runtime integration |
| `support/hypr/modules/input.lua`, `gestures.lua` | Keyboard layout/options, pointer sensitivity, touchpad and workspace swipe | Input/gesture settings | `[ ]` No input schema/exporter |
| `support/hypr/modules/monitors.lua` | Preferred modes, scale/transform/VRR, disable/mirror and hot-applied monitor data | Typed display/monitor configuration | `[ ]` No display model or hot-apply path |
| `support/hypr/modules/startup.lua`, `autostart.lua`, `env.lua` | Startup apps/environment and XDG autostart, protected environment variables, quickshell and cursor plugin launch | Startup/service/environment declarations | `[ ]` No migration/export; scripts and environment behavior must be audited before mapping |
| `defaults/prefs.json` | Large shell preferences model: bar/dock, modules, media, notifications, control center, appearance and motion | ONYX desktop/theme/panel/widget settings | `[ ]` No JSON importer or complete typed schema |
| `defaults/widgets.json` | Desktop widget instance and board state | Reusable ONYX widget/layout declarations | `[ ]` No widget instance importer/runtime |
| `defaults/wallpaper.json`, `support/wallpaper/*`, `support/lucid/wallpaper-*` | Current wallpaper selection, output settings and wallpaper color hooks | Wallpaper/resource declarations and generated integrations | `[ ]` No resource manager, wallpaper exporter, or effect parity |
| `support/lucid/themes/*/quickshell.json`, `Theme.qml`, `lucidbar/Theme.qml` | Theme token palettes, including Nord, Catppuccin, Gruvbox, Nightfox, Pywal and Tokyo Night | ONYX themes/design tokens | `[ ]` No theme loader or token mapping |
| `lucidbar/*.qml`, `defaults/prefs.json` | Quickshell bar, islands/notches, modules, panels, tray, clock, workspaces, media, notifications and system/control panels | ONYX bars, panels, widgets and reusable components | `[ ]` Existing ONYX parser accepts example declarations only; no renderer/import of QML |
| Lucid desktop apps and shell modules (Lumen, Lens, LucidShot, settings, lock/login, launcher, notification center) | Native desktop apps and integrations described by project README | ONYX apps/components and integrations | `[ ]` No equivalent component inventory, migration or runtime parity |
| `support/lucid/*.sh`, `support/lucid/*.py`, `support/hypr/scripts/*` | Theme generation/application, wallpaper colors, launch/reload and setup scripts | Resource/theme/compiler integrations | `[ ]` Scripts are executable behavior, not safely representable or migrated as data |
| `support/look/kitty.conf`, `support/matugen/templates/*`, `support/cava/quickshell.conf`, `support/sddm/*`, `support/zen/*`, `support/spicetify/*` | External terminal, theme generator, visualizer, login-screen, browser and media-player configuration | ONYX-owned source plus format-specific exporters | `[ ]` No exporters or external-app validation |
| Lucid README install and dependency sections | Arch/Hyprland/Quickshell install path and integrations including system utilities | ONYX dependency/integration declarations | `[ ]` No dependency manifest importer or install/migration dry-run |

This inventory is deliberately not a conversion result. Lucid features that
depend on Hyprland Lua, Quickshell/QML, application scripts, or external native
configuration have no ONYX equivalent today. A future migration must preserve
the source, report unsupported behavior, generate reviewed copies, and validate
against the running applications before claiming parity.

## ONYX repository configuration inventory

These are tracked project inputs, not active user configuration. They remain
unchanged; the ONYX source example is an additional file.

| Original file | Existing responsibility | ONYX replacement | Status / verification |
|---|---|---|---|
| `configs/core.toml` | Core logging, performance, workspace transition and Pulse transport defaults | Future `core` configuration declaration | `[ ]` Daemon still reads TOML; no ONYX export |
| `configs/components.toml` | Optional external component registrations; current sample is commented | Future service/component declarations | `[ ]` No parser or runtime migration |
| `configs/shell.toml` | Theme, workspace count, panel/dock sizes, pinned apps and monitor overrides | `desktop` appearance/bar/dock declarations | `[~]` Migrator maps theme, workspace count, panel/dock and accent values to `desktop.onyx`; monitor/pinned-app details remain review comments and runtime consumption is absent |
| `configs/widgets.toml` | Fixed-position clock/system widget instances and refresh rates | `bar`/widget declarations and layout properties | `[~]` Migrator creates one ONYX file per widget under `widgets/` and maps clock/system kinds; placement, dimensions, refresh and unrecognized fields remain comments, with no runtime parity |
| `configs/wallpaper.toml` | swww backend and named wallpaper collections | Desktop wallpaper/resource declaration | `[~]` Preserved as an unsupported safety copy; no behavior equivalent or resource mapping |
| `configs/workspaces/1.toml` | Workspace component activation and start strategy/timing | Workspace/profile declarations | `[ ]` No ONYX equivalent or export |
| `crates/onyx-widget-library/media-player.onyx` | Declarative MPRIS media widget layout, shapes, styling and behavior | Current ONYX widget source | `[~]` File exists; widget parser/runtime validation and rendered MPRIS parity are not verified |

## Feature inventory

| Feature | Original location | ONYX replacement | Status / evidence |
|---|---|---|---|
| Top bar/panel sizing | `configs/shell.toml` | `bar "top"` with position/height/spacing | `[~]` Parses and validates; `ShellConfig::load_onyx_from` maps panel height |
| Dock | `configs/shell.toml` | `dock "main"` declaration | `[~]` `dock_enabled` and `dock_height` load from desktop ONYX; remaining layout behavior is not implemented |
| Widgets | `configs/widgets.toml` | `bar.widgets` calls | `[~]` Example parser test covers calls; no installed widget discovery/runtime |
| Theme | `configs/shell.toml`, `crates/onyx-design` | `desktop.theme` | `[~]` String validation only; theme token resolution absent |
| Wallpaper/assets | `configs/wallpaper.toml` | `resources.wallpaper(...)` reference | `[ ]` No resource manager or output generation |
| Media integration | `.onyx` media player and `onyx-mpris` crate | Native media widget | `[~]` Rust backend tests exist; UI rendering and live-player parity remain incomplete |
| Startup services/components | `configs/components.toml`, workspace TOML | ONYX service declarations | `[ ]` No migration/export |
| Workspaces/window rules | workspace TOML and shell runtime | ONYX workspace declarations | `[ ]` Window rules and ONYX runtime consumption absent |
| Keybindings/input/display/animations | Not found in inspected user config | ONYX settings | `[ ]` No source settings to migrate; runtime/schema support absent |
| External application settings | Not found in inspected user config | ONYX-generated native files | `[ ]` No exporter or parity evidence |

Migration is not complete. Existing TOML remains canonical for the active ONYX
runtime until an explicit, tested migration and runtime cutover is implemented.
No configuration was copied, overwritten, or automatically activated.
