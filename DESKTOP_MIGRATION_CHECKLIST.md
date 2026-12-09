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
| `support/hypr/hyprland.lua`, `support/hypr/modules/*.lua` | Hyprland compositor setup and Lua configuration modules | Desktop/compositor settings and runtime integrations | `[~]` Migrator generated 14 explicit unsupported review declarations under `lucid-hypr/`, preserving source paths and SHA-256 hashes; native Hyprland semantics are not claimed |
| `support/hypr/keybinds.json` | Named exec/Lua keybindings for launcher, windows, workspaces, media, hardware keys and screenshots | `shortcuts` and typed action declarations | `[~]` Migrator generates `lucid-keybinds.onyx` with keys/type/action payloads; real Lucid JSON smoke check passes, Lua exec safety and exporter parity remain incomplete |
| `support/hypr/modules/windowrules.lua`, `layerrules.lua` | Window matching, floating, sizing, focus, blur and layer rules | Window/layer rule declarations | `[ ]` No rule grammar/exporter |
| `support/hypr/modules/animations.lua` | Named easing curves and Hyprland animation speeds/styles | Animation tokens/transitions | `[ ]` No animation model or runtime integration |
| `support/hypr/modules/input.lua`, `gestures.lua` | Keyboard layout/options, pointer sensitivity, touchpad and workspace swipe | Input/gesture settings | `[ ]` No input schema/exporter |
| `support/hypr/modules/monitors.lua` | Preferred modes, scale/transform/VRR, disable/mirror and hot-applied monitor data | Typed display/monitor configuration | `[ ]` No display model or hot-apply path |
| `support/hypr/modules/startup.lua`, `autostart.lua`, `env.lua` | Startup apps/environment and XDG autostart, protected environment variables, quickshell and cursor plugin launch | Startup/service/environment declarations | `[ ]` No migration/export; scripts and environment behavior must be audited before mapping |
| `defaults/prefs.json` | Large shell preferences model: bar/dock, modules, media, notifications, control center, appearance and motion | ONYX desktop/theme/panel/widget settings | `[~]` Migrator maps bar/dock height, dock enablement and theme accent; layout/style preferences remain comments until a complete schema exists |
| `defaults/widgets.json` | Desktop widget instance and board state | Reusable ONYX widget/layout declarations | `[ ]` No widget instance importer/runtime |
| `defaults/wallpaper.json`, `support/wallpaper/*`, `support/lucid/wallpaper-*` | Current wallpaper selection, output settings and wallpaper color hooks | Wallpaper/resource declarations and generated integrations | `[ ]` No resource manager, wallpaper exporter, or effect parity |
| `support/lucid/themes/*/quickshell.json`, `Theme.qml`, `lucidbar/Theme.qml` | Theme token palettes, including Nord, Catppuccin, Gruvbox, Nightfox, Pywal and Tokyo Night | ONYX themes/design tokens | `[~]` Migrator generated named ONYX theme files for six palettes and real ONYX validation passed; runtime token resolution and Qt/QML theme export remain missing |
| Supplied Quickshell bar, dock, control center, desktop, app and module QML sources | Quickshell bar, dock, control center, desktop, apps and module components | One labeled `.onyx` component folder per component under `components/<category>/<component-id>/`, indexed by `configs/components.onyx` | `[~]` Reproducible converter organized 569 component declarations into individual folders; all 570 ONYX files passed `onyxctl config check`. Native QML behavior/rendering has not been reimplemented |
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

These are tracked project inputs, not active user configuration. Native ONYX
files replace the corresponding TOML examples; legacy user TOML is supported
only as a compatibility fallback during migration.

| Original file | Existing responsibility | ONYX replacement | Status / verification |
|---|---|---|---|
| `configs/core.onyx` | Core logging, performance, workspace transition and Pulse transport defaults | Native `core` declaration | `[x]` Core daemon loads and validates the ONYX config; legacy TOML is fallback-only |
| `configs/components.onyx` | Optional external component registrations | Native component declarations | `[~]` ONYX parsing is wired; trusted absolute executable paths are required for user registrations |
| `configs/desktop.onyx` | Theme, workspace count, panel/dock sizes and appearance | Native desktop declaration | `[~]` Shell and Configurator load/save native configuration; compositor rendering remains partial |
| `configs/widgets.onyx` | Fixed-position clock, system and media widget instances | Native widget declarations | `[~]` Native loader consumes supported settings; visual rendering/discovery remains incomplete |
| `configs/wallpaper.onyx` | swww backend and named wallpaper collections | Native wallpaper declaration | `[~]` Wallpaper loader supports ONYX; backend behavior remains in its Rust implementation |
| `configs/workspaces/1.onyx` | Workspace component activation and start strategy/timing | Native workspace declaration | `[~]` Fast Execute loads ONYX manifests; profile discovery/UI is incomplete |
| `crates/onyx-widget-library/media-player.onyx` | Declarative MPRIS media widget layout, shapes, styling and behavior | Current ONYX widget source | `[~]` File exists; widget parser/runtime validation and rendered MPRIS parity are not verified |

## Feature inventory

| Feature | Original location | ONYX replacement | Status / evidence |
|---|---|---|---|
| Top bar/panel sizing | `configs/desktop.onyx`, Lucid `lucidbar/*.qml` | `bar "top"` plus component descriptors | `[~]` Panel height loads in Shell; native bar rendering is not reimplemented |
| Dock | `configs/desktop.onyx`, Lucid `luciddocks/*.qml` | `dock "main"` plus component descriptors | `[~]` Dock settings load from ONYX; native launcher/dock behavior remains partial |
| Widgets | `configs/widgets.onyx` | Native `widget` declarations | `[~]` Clock, System and Media settings parse; full visual runtime is incomplete |
| Theme | `configs/desktop.onyx`, `crates/onyx-design` | `desktop.theme` | `[~]` Theme ID validation exists; token resolution is incomplete |
| Wallpaper/assets | `configs/wallpaper.onyx` | Native wallpaper declaration | `[~]` Resource resolution exists; full integration/output generation remains incomplete |
| Media integration | `.onyx` media player and `onyx-mpris` crate | Native media widget | `[~]` Rust backend tests exist; UI rendering and live-player parity remain incomplete |
| Startup services/components | `configs/components.onyx`, workspace ONYX | ONYX service declarations | `[~]` Runtime loader supports component descriptors; registrations remain user-provided |
| Workspaces/window rules | workspace TOML and shell runtime | ONYX workspace declarations | `[ ]` Window rules and ONYX runtime consumption absent |
| Keybindings/input/display/animations | Lucid keybind JSON and Hyprland Lua; no local input config | ONYX shortcuts/settings | `[~]` Lucid keybind JSON generated valid `lucid-keybinds.onyx`; input/display/animation native export remains absent |
| External application settings | Not found in inspected user config | ONYX-generated native files | `[ ]` No exporter or parity evidence |

Migration is not complete. Existing TOML remains canonical for the active ONYX
runtime until an explicit, tested migration and runtime cutover is implemented.
No configuration was copied, overwritten, or automatically activated.
