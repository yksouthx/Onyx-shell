# ONYX Term

## Role

`onyx-term` is ONYX's interactive terminal shell and command-line workspace. It is separate from the graphical `onyx-shell` planned for the desktop session, and separate from `onyxctl`, which speaks to ONYX Pulse. A user can run `onyxctl` commands from an `onyx-term` prompt like any other program.

The initial implementation is based on [yksouthx/calm-shell](https://github.com/yksouthx/calm-shell), retained under its MIT license (upstream snapshot `d613469`). The terminal editor, history, completion, prompt, and standalone CMake build stay self-contained. ONYX does not embed this code into Core or Fast Execute and does not make it the compositor's command runtime.

## Configuration and compatibility

New settings are stored under `$XDG_CONFIG_HOME/onyx/term` (normally `~/.config/onyx/term`). If that path does not exist but the former `~/.config/onyx-shell` directory does, ONYX Term continues using the old directory. It leaves the old files in place. Once the new directory is present, it takes precedence.

The imported terminal keeps its `.calm` configuration syntax for aliases, functions, themes, and plugins. Core, Pulse, Fast Execute, and workspace manifests continue using the ONYX TOML configuration under `~/.config/onyx`. The shell-specific syntax is an isolated compatibility exception; replacing it with a shared TOML model would require an explicit migration for includes, plugin manifests, themes, and profile semantics. No user files are rewritten automatically.

## Execution and safety boundary

Commands entered by the user run through `/bin/sh`, as expected of an interactive command shell. Plugins can add shell code to new sessions, so installing and enabling a plugin is a trust decision. The shell does not install itself as the system login shell and does not modify display-manager or compositor configuration.

To request ONYX service actions, use the existing `onyxctl` client. This keeps Pulse socket permissions, event validation, and component lifecycle decisions inside the Rust services.

## Build and verification

```sh
cmake -S apps/onyx-term -B build/onyx-term -DONYX_WERROR=ON
cmake --build build/onyx-term
ctest --test-dir build/onyx-term --output-on-failure
```

The package keeps the upstream tests and adds coverage for its ONYX config root and legacy-path fallback.
