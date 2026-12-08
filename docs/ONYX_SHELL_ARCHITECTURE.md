# ONYX Land and Shell architecture

Status: native window-management policy is partially connected to an optional nested Smithay development backend; a standalone physical-display compositor and desktop session are not implemented yet.

## Product boundary

ONYX Land is the compositor and window manager. It owns Wayland client
connections, outputs, input, window rules, focus, workspaces, tiling, fullscreen,
and compositor animations. ONYX Shell is a client UI containing the panel,
launcher, dock, widgets, OSD, notifications, and settings. The shell reports
user intent to ONYX Core through Pulse; it does not inspect or control another
window manager.

The earlier GTK shell prototype had a Hyprland IPC bridge. That bridge has been
removed. Workspace state and window policy now belong to the new `onyx-land`
crate. No `hyprctl`, `HYPRLAND_INSTANCE_SIGNATURE`, or external compositor
command socket is used by ONYX Land or ONYX Shell.

## Current implementation

`apps/onyx-land` contains the first native policy layer:

- Nine independently configured workspaces.
- Per-output window placement and focus state.
- Master/stack, columns, and floating layout policies.
- Window moves, output removal handling, and fullscreen geometry.
- Compact 2 px default spacing.
- Bounded window/workspace animation settings and cubic ease-out geometry
  transitions. The renderer should request frames only while a visible
  transition is active.

The explicit `dev-nested` backend currently supplies a Wayland socket, a
virtual output, an XDG shell, basic keyboard/pointer input, and rendering
inside a Winit host window. It registers XDG toplevels with `WindowManager`
and applies policy geometry and workspace visibility to Smithay surfaces.
This is development-only: DRM/KMS output and rendering, physical session/seat
handling, hotplug, layer-shell, and installed-session lifecycle are absent.
Until those parts exist, ONYX cannot start or own a desktop session, and the
GTK panel cannot be treated as an integrated ONYX desktop.

## Compositor architecture

The installed ONYX session will start `onyx-land` directly on a Linux VT using
Smithay, libseat, udev, DRM/KMS, GBM, and EGL/GLES. It will create and own its
Wayland socket, seat, output globals, frame clock, renderer, focus policy, and
window tree. It will launch `onyx-shell` and user applications with that socket
in their environment. The production session will not use Hyprland, Sway,
KWin, Mutter, or another compositor as a control plane or display host.

Smithay is a compositor framework, not the window manager itself. ONYX owns
the policy in `apps/onyx-land`; Smithay provides Wayland protocol dispatch,
session/device access, and rendering/backend building blocks. The AUR package
must build this implementation from source and install an ONYX session entry.

During development, any nested display backend must be an explicit test-only
mode. It is not the installed session and it must not be required for normal
startup.

## Responsibilities

### ONYX Land

- Wayland protocol server and client isolation.
- DRM/KMS output discovery, modesetting, hotplug, and frame presentation.
- Keyboard, pointer, touch, seat, shortcuts, and cursor focus.
- Tiled and floating window placement, stacking, focus, and decorations.
- Workspaces, window rules, fullscreen, and output assignment.
- Internal layer-shell support for ONYX Shell surfaces.
- Animation scheduling, interruption, reduced motion, and fullscreen policy.
- Session shutdown and child-process cleanup.

### ONYX Shell

- Panel, dock, launcher, widgets, notifications, OSD, and quick settings.
- Theme and user-facing settings.
- Pulse connection for ONYX component and service state.
- No compositor-specific IPC adapter. Shell actions must use ONYX-owned
  protocols or Pulse commands.

### ONYX Greeter

The requested greeter is a separate login component. It will authenticate via
PAM, start ONYX Land as a session, and return to the greeter on session exit.
It must not put authentication or root privileges in the compositor process.

## Animation policy

Animation policy is configured in ONYX Land. Window geometry changes use
bounded transitions; workspace transitions, focus changes, panel surfaces,
notifications, and installer progress use the same timing and reduced-motion
settings. Transitions are interruptible and sample the current geometry before
retargeting. Hidden workspaces do not advance visual animations or request
frames. Fullscreen suppresses nonessential effects while input and composition
continue normally.

## Build and verification gates

The current policy crate tests layouts, workspace ownership, fullscreen
geometry, spacing, animation bounds, and interpolation. An optional Smithay
development compositor is available with the `dev-nested` Cargo feature and
the explicit `onyx-land --nested` command. It hosts basic Wayland clients in a
test window using the current desktop session. Its XDG shell, input, and
rendering adapt Smithay's smallvil example; the nested adapter applies policy
decisions to basic toplevel surfaces but does not yet provide production
session or hardware integration.

Land still has no DRM/KMS/udev output backend or seat/session integration and
cannot own the physical display or run as the installed desktop. Before an
AUR install or desktop-completion claim, it must start on a VT, launch native
Wayland clients, handle input/output changes, run the shell, and shut down
cleanly. Test that on the reference i3-8130U/UHD 620/8 GB system and a second
GPU/output configuration.
