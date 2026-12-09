# ONYX installation and first run

ONYX Alpha 0.1.0 is source-first. Do not install or replace a login session
until the ONYX Land physical backend is production-ready. The documented flow
below builds and runs headless services and prototype graphical applications
only.

## Prerequisites

- Rust 1.93 or newer
- Cargo
- Linux with XDG user directories
- GTK4/Pango/GDK-Pixbuf/Wayland development packages for Shell or Configurator
- CMake/GCC for `onyx-term`

See [BUILD_DEPENDENCIES.md](BUILD_DEPENDENCIES.md) for distribution package
names and the production-Land dependency gap.

## Build

```sh
cargo build --workspace --release
```

For an environment without GTK native development libraries:

```sh
sh scripts/build.sh
```

The script builds the non-GTK workspace members and reports that fallback.

## Test

```sh
sh scripts/test.sh
cargo fmt --all -- --check
```

Full workspace tests require native GTK packages and must not be inferred from
the headless fallback test.

## Per-user configuration

Create the ONYX configuration directory:

```sh
mkdir -p "$XDG_CONFIG_HOME/onyx"
```

If `XDG_CONFIG_HOME` is unset, ONYX uses `~/.config/onyx`.

Copy the strict sample files:

```sh
cp configs/core.onyx ~/.config/onyx/core.onyx
cp configs/components.onyx ~/.config/onyx/components.onyx
cp configs/desktop.onyx ~/.config/onyx/desktop.onyx
cp configs/widgets.onyx ~/.config/onyx/widgets.onyx
cp configs/wallpaper.onyx ~/.config/onyx/wallpaper.onyx
mkdir -p ~/.config/onyx/workspaces
cp configs/workspaces/1.onyx ~/.config/onyx/workspaces/1.onyx
```

Do not copy these samples over an existing ONYX configuration. Review and edit
them before use.

## Run the core service

Set `XDG_RUNTIME_DIR` from the login session, then start:

```sh
XDG_RUNTIME_DIR=/run/user/$(id -u) target/release/onyx-core-daemon
```

The daemon creates a private Pulse socket at
`$XDG_RUNTIME_DIR/onyx/pulse.sock`.

Check it with:

```sh
onyxctl status
onyxctl components
onyxctl doctor
```

The packaged systemd unit at
`packaging/systemd/onyx-core-daemon.service` is a source package artifact; it
must not be enabled until the binary is installed and the user environment is
reviewed.

## Run graphical prototypes

The GTK Shell and Configurator are not installed-session components:

```sh
target/release/onyx-shell
target/release/onyx-configurator
```

The Shell requires a compositor that implements the protocols it declares,
including layer-shell. It must not replace ONYX Land or an existing desktop
session.

## Wallpaper

Initialize a private user configuration:

```sh
target/release/onyx-wallpaper init
```

Edit `~/.config/onyx/wallpaper.onyx`, then inspect without applying a backend:

```sh
target/release/onyx-wallpaper discover
target/release/onyx-wallpaper list
target/release/onyx-wallpaper collections
target/release/onyx-wallpaper duplicates
```

Selection commands require a working `swww` backend.

## Package definitions

Source package definitions are provided at:

- `packaging/arch/PKGBUILD`
- `packaging/nix/flake.nix`
- `packaging/systemd/onyx-core-daemon.service`
- `packaging/desktop/onyx-configurator.desktop`

These definitions are not proofs of package installation. Arch, Nix and system
database builds must be performed in their own environments before distribution.

## Known session blockers

Do not install ONYX Land as a display session until it has:

- A DRM/KMS output backend.
- libseat/logind/udev seat and session integration.
- Output hotplug and clean session release.
- Internal layer-shell support for the Shell.
- Verified Shell-to-Land startup and shutdown.
- A security-reviewed greeter/PAM/session entry.

These blockers are tracked in `IMPLEMENTATION_CHECKLIST.md` and
`RELEASE_NOTES.md`.
