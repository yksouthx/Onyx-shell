# ONYX Alpha 0.1.0 - implementation state

## Implemented and headlessly verified

- Core TOML validation, migrations, reload and atomic Shell/Widget/Wallpaper writes.
- Pulse versioned Unix-socket IPC, peer checks, subscriptions and runtime state snapshots.
- Dependency-aware process runtime, readiness, bounded retries, health checks and persisted diagnostics.
- Wallpaper discovery, collections, duplicate detection, selection and `swww` backend abstraction.
- `onyxctl` status, components, config, wallpaper, widgets, themes, logs and diagnostics commands.
- Separate widget API, engine and built-in clock/system library crates.
- Shared design tokens and four theme definitions.
- GTK Shell prototype, Configurator, notification history UI and transient OSD source.
- Environment-aware build/test scripts and a root Rust CI workflow.
- Arch and Nix source package definitions and systemd/desktop metadata.

## Verified in this environment

- Rust formatting.
- Strict lint for Core, Pulse, Fast Execute, daemon, CTL, design and widget crates.
- Headless unit and daemon E2E tests.
- Fake `swww` process invocation and error propagation.
- Runtime migration and persistent diagnostics tests.

## Not production-ready

- The GTK Shell and Configurator could not be compiled in this shared environment because
  Pango/GTK/GDK-Pixbuf development packages are unavailable.
- ONYX Land has policy and a nested Smithay development backend, but no production
  DRM/KMS, libseat/udev, physical seat/output hotplug or layer-shell session.
- Notification, audio, brightness and media providers are not all integrated; only
  typed event contracts and Shell status/OSD consumers exist.
- No PAM greeter, session selector or display-manager entry exists.
- No graphical installer or package publication was performed.
- Arch and Nix definitions are source artifacts and require real package builds.
- The repository license declarations remain unresolved: the top-level LICENSE is GPL
  while workspace metadata declares MIT.
