#!/usr/bin/env sh
set -eu
if pkg-config --exists gtk4 gdk-pixbuf-2.0 pango; then
    cargo test --workspace
else
    echo "GTK development packages unavailable; testing non-GTK workspace members" >&2
    cargo test --workspace --exclude onyx-shell --exclude onyx-configurator
fi
