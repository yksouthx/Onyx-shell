# ONYX integration and validation audit

Status: native compositor transition audit, 2026-12-07

## Direction

The project master prompt defines ONYX Land as the Wayland compositor and
window manager, ONYX Shell as its desktop client, ONYX Configurator and
Wallpaper as separate applications, and ONYX Greeter as the login component.
The existing GTK shell was a temporary frontend; it was not the intended
compositor. The latest direction makes the separation firm: ONYX must own its
desktop session and must not control or depend on another window manager.

The Hyprland runtime socket bridge added during an earlier iteration has been
removed. The terminal theme writer no longer edits Hyprland configuration.
Offline import/migration documents describe a possible future migration tool;
they do not authorize a live connection or become part of the ONYX session.

## Repository map

```mermaid
graph TD
  Land[onyx-land: ONYX window policy; compositor runtime pending]
  Shell[onyx-shell: GTK desktop client prototype]
  Core[onyx-core: config, registry, lifecycle, events]
  Pulse[onyx-pulse: per-user event IPC]
  Fast[onyx-fast-exec: component scheduling]
  Daemon[onyx-core-daemon]
  Term[onyx-term: separate terminal application]
  Land --> Shell
  Core --> Pulse
  Core --> Fast
  Pulse --> Daemon
  Fast --> Daemon
  Pulse --> Shell
  Term
```

The Rust workspace is acyclic. Core, Pulse, Fast Execute, the daemon, CLI, and
terminal are earlier infrastructure components. `onyx-shell` is still GTK4
plus gtk4-layer-shell, so it only works when a compositor implements the
layer-shell protocol. ONYX Land now has an optional Smithay nested development
server with basic XDG shell, input, and rendering. It can host test clients
inside a window, but it does not yet own physical outputs, run the session, or
connect its policy layer to real windows.

## System status

| Area | Current owner | Status |
| --- | --- | --- |
| Core configuration, registry, lifecycle | `onyx-core` | Partial; TOML load/validation and lifecycle implemented, no automatic watcher |
| Event transport | `onyx-pulse` | Implemented for current request/event set; no durable queue or general command router |
| Managed process scheduling | `onyx-fast-exec`, daemon | Implemented for current scope; retries are bounded, failure history is memory-only |
| Window policy | `onyx-land` | Policy covers nine workspaces, output/window state, focus, master/stack, columns and floating layouts, fullscreen and a 2 px default gap. The nested backend registers XDG toplevels and applies policy layouts; input/output integration remains development-only |
| Native compositor | `onyx-land` | Optional Smithay/Winit nested backend creates a Wayland socket, one virtual output, XDG shell, keyboard/pointer input, and renders clients inside a host window. DRM/KMS/GBM session support, udev hotplug, physical seat integration, layer-shell, and installed-session lifecycle are missing |
| Desktop UI | `onyx-shell` | Partial GTK prototype: panel, dock, launcher, clock, CPU/memory cards; no live compositor integration through ONYX Land |
| Shell protocol surfaces | `onyx-shell` / Land | Shell uses GTK layer-shell. Land must implement and own that protocol; no external compositor may be required in the installed session |
| Notifications, tray, quick settings | planned Shell modules | Missing |
| Configurator and wallpaper app | separate components | Missing |
| Greeter | separate login component | Missing PAM integration, session selector, and installed session entry |
| Installer and Arch packaging | installation components | Missing graphical disk/system installer and installable AUR package |
| AUR manager | Shell application | Missing search, metadata, dependency view, unprivileged build flow, install/remove and logs |
| Animations | Land policy started | Bounded geometry transition and configurable timings exist; no compositor frame scheduler or rendered transitions |
| Terminal app integration | `onyx-term` | Hyprland theme writer removed; other ordinary application theme writers remain |

## Lucid review and widget plan

The earlier audit reviewed the local Lucid 1.21.2 source and widget data as a
visual reference only. The inventory of widget types and variants remains in
[WIDGET_ECOSYSTEM_PLAN.md](WIDGET_ECOSYSTEM_PLAN.md). No Lucid code or
Quickshell runtime is included. The current native GTK widget catalog only has
clock and CPU/memory cards, with fixed placement and persisted settings.

The complete widget list is not a substitute for the missing compositor and
desktop services. The next integration order is: (1) connect the policy model
to live Smithay windows and outputs; (2) add the standalone DRM/GBM output and
seat/session backend; (3) implement layer-shell inside Land and launch the
existing shell through an ONYX session; (4) add notifications, tray, settings,
and rendered animations; (5) add greeter, installer, Arch package flow, and
remaining desktop services; (6) test on the reference laptop and a second
output/GPU setup.

## Validation

Earlier project work passed Core/daemon/Fast Execute/Pulse/Shell tests, the
workspace release build, and the terminal C tests. Those results cover the
then-existing system; they do not prove ONYX Land is a compositor.

The policy crate has unit tests for master/stack geometry, workspace ownership,
fullscreen, floating placement, invalid settings, and transition
interpolation. The optional nested Smithay backend connects basic XDG
toplevel creation, layout, workspace visibility, and focus to the policy while
hosting clients inside a development window. It still needs a graphical host
session and is not an installed ONYX desktop. Visual screenshots, physical
input/output hotplug, layer-shell and shell launch, session shutdown,
notifications, greeter, installer, and idle/active performance measurements
remain outstanding.

Do not install an ONYX login session or claim desktop completion until the
compositor can start from a Linux VT, launch a Wayland client, display the shell,
manage keyboard/pointer focus and workspaces, and cleanly return to the greeter.
