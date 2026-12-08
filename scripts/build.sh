#!/usr/bin/env sh
set -eu
if pkg-config --exists gtk4 gdk-pixbuf-2.0 pango; then
    cargo build --workspace --release
else
    echo "GTK development packages unavailable; building non-GTK workspace members" >&2
    cargo build --workspace --exclude onyx-shell --exclude onyx-configurator --release
fi
