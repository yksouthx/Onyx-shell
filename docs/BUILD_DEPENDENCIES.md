# ONYX build dependencies

## Rust workspace

- Rust 1.93 or newer
- Cargo
- CMake only for `apps/onyx-term`
- GCC or another C compiler for `onyx-term`

## Headless non-GTK workspace

Core, Pulse, Fast Execute, Land policy, Wallpaper, daemon and CTL do not require
GTK native libraries.

```sh
cargo test --workspace --exclude onyx-shell --exclude onyx-configurator
```

## GTK Shell and Configurator

Debian/Ubuntu:

```sh
sudo apt-get install libgtk-4-dev libgtk4-layer-shell-dev \
  libgdk-pixbuf-2.0-dev libpango1.0-dev libcairo2-dev libgraphene-1.0-dev
```

Arch Linux:

```sh
sudo pacman -S gtk4 gtk4-layer-shell gdk-pixbuf2 pango cairo graphene
```

## Full Wayland Land development

DRM/seat production work additionally requires Wayland, libxkbcommon, libseat,
udev, libinput, DRM, GBM and EGL/GLES development headers. ONYX Land's
production session backend is not yet implemented; do not install or start
it as a physical display session.
