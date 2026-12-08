# ONYX implementation roadmap

This roadmap is based on the source snapshot documented in
[REPOSITORY_AUDIT.md](REPOSITORY_AUDIT.md). P0 items unblock reliable
verification or resolve release-critical ambiguity. The subsequent order
respects the project's stated priority of Wallpaper before Core and Runtime.

## P0 - Critical

### P0-01 - Restore reproducible Rust workspace verification

- **Component:** Build and CI
- **Description:** Provide a supported Rust toolchain at the workspace's
  declared minimum (1.93), then run metadata, formatting, workspace check,
  workspace tests, and Clippy. Add a root CI job that performs these checks.
- **Reason:** The Rust applications and libraries are not verified; archived
  `target/` outputs do not prove the checked-out source builds.
- **Dependencies:** Rust 1.93 toolchain and the system libraries required by
  GTK/Smithay feature sets.
- **Expected result:** A clean, reproducible workspace build/test path and
  CI evidence for source changes.
- **Acceptance criteria:** `cargo metadata`, `cargo fmt --all -- --check`,
  `cargo check --workspace`, `cargo test --workspace`, and
  `cargo clippy --workspace -- -D warnings` pass in CI; any unsupported
  system feature is explicitly isolated and documented.
- **Verification:** Run the listed commands locally and inspect the root CI
  run for all nine workspace members.

### P0-02 - Resolve repository license declarations

- **Component:** Repository metadata
- **Description:** Decide the intended top-level license, then align
  `LICENSE`, Cargo workspace metadata, README, and `SMITHAY_NOTICE.md`.
  Preserve the distinct upstream license notice for `onyx-term`.
- **Reason:** The current GPL-3.0 top-level text conflicts with MIT declarations
  and could misstate distribution terms.
- **Dependencies:** Explicit maintainer/legal decision; do not infer or
  overwrite the existing license.
- **Expected result:** One consistent, documented license for ONYX-owned code
  plus accurate third-party notices.
- **Acceptance criteria:** The selected license text matches Cargo metadata
  and documentation; all third-party notices remain present and correct.
- **Verification:** Compare the chosen license identifiers and notice files
  before release.

## P1 - High

### P1-01 - Establish the ONYX Wallpaper engine and CLI

**Status:** Initial headless implementation is present; remaining validation
and integration work is listed below.

- **Component:** ONYX Wallpaper
- **Description:** Maintain a Rust library/CLI for recursive discovery, metadata
  indexing, collections, duplicate detection, missing-file reporting,
  selection, random/next selection, and validated TOML configuration. Define
  a backend interface and isolate the temporary backend adapter. Do not begin
  a GUI manager in this task.
- **Reason:** Wallpaper is the highest-priority missing product component and
  is explicitly required for later Shell/Land integration.
- **Dependencies:** P0-01; agree on supported image formats and the initial
  backend's control contract.
- **Expected result:** A testable, headless Wallpaper engine with a CLI and no
  dependency on Hyprland or Quickshell.
- **Acceptance criteria:** Tests cover nested discovery, inaccessible and
  missing files, duplicate content, stable collection ordering, random/next
  selection, invalid config, and backend error propagation. CLI exposes
  discover/list/select/next with actionable errors.
- **Verification:** Current package tests cover nested discovery, missing
  collection roots, duplicate content, collection filtering, random/next
  selection, and invalid config; package formatting and strict Clippy pass.
  Add CLI/fake-backend tests and verify against a live `swww` daemon; run
  full workspace checks once GTK development libraries are available.

### P1-02 - Complete the Core configuration and event contract

**Status:** Core configuration reload semantics are implemented and tested;
daemon reload wiring and event-lag recovery remain open.

- **Component:** ONYX Core
- **Description:** Document and test versioned Core configuration reload,
  lifecycle event ownership, and recovery after a broadcast receiver lags.
  Connect a daemon reload signal only after an explicit safe reload contract
  is defined.
- **Reason:** Existing library primitives are useful but do not yet define a
  service-level source of truth or operational reload behavior.
- **Dependencies:** P0-01; P1-01 only if Wallpaper configuration is being
  incorporated into the shared configuration contract.
- **Expected result:** A documented Core API whose configuration changes
  either apply atomically or leave prior state intact, with consumers able to
  resynchronize from authoritative state.
- **Acceptance criteria:** Tests cover malformed reload, file removal,
  unchanged config, content changes with unchanged file timestamps, and failed
  reads without losing active state. Follow-up tests cover event lag/recovery
  and observable daemon reload behavior.
- **Verification:** Core unit tests cover config atomicity and change
  detection. Add daemon integration tests when reload and state-resync
  interfaces are wired.

### P1-03 - Harden and version Pulse service routing

- **Component:** ONYX IPC
- **Description:** Specify request/response semantics, destination behavior,
  event publication acknowledgements, subscription limits, and error
  responses. Add a narrow router rather than silently accepting
  success-shaped acknowledgements when an event cannot be published.
- **Reason:** Current request handling only implements `ping`; `destination`
  is not routed and publish errors are discarded by the server.
- **Dependencies:** P0-01; P1-02 for the authoritative event contract.
- **Expected result:** A stable, versioned local IPC surface with explicit
  routing and failure semantics.
- **Acceptance criteria:** Tests cover unknown destinations/methods, failed
  event publication, client disconnects, malformed/oversize frames, protocol
  version mismatch, and subscriber lag.
- **Verification:** Pulse integration tests over temporary Unix sockets and
  full workspace tests.

### P1-04 - Complete Land's physical Wayland session backend

- **Component:** ONYX Land
- **Description:** Add the production Linux session backend: DRM/KMS output,
  renderer, seat/input integration, output hotplug, session acquisition and
  release, and orderly child/session shutdown. Keep the existing Winit runner
  explicit and development-only.
- **Reason:** A nested host window cannot own the user's desktop session.
- **Dependencies:** P0-01; select and verify the required Linux system
  dependencies and supported hardware baseline.
- **Expected result:** ONYX Land starts directly from a Linux VT and owns its
  Wayland socket, display, input seat, and session lifecycle.
- **Acceptance criteria:** On reference and second-GPU hardware, a native
  Wayland client starts, receives input, survives output hotplug, and exits
  cleanly back to the greeter without another compositor.
- **Verification:** Backend integration tests plus documented hardware
  acceptance runs; do not infer readiness from nested-mode tests.

### P1-05 - Integrate Shell surfaces with Land

- **Component:** ONYX Shell / ONYX Land
- **Description:** Implement ONYX-owned layer-shell support in Land, launch
  Shell under the Land session, and define the Pulse/Wayland action boundary.
- **Reason:** `onyx-shell` currently requires layer-shell and cannot yet serve
  as the integrated ONYX desktop UI.
- **Dependencies:** P1-04.
- **Expected result:** The panel, dock, launcher, and widgets render and
  receive workspace/fullscreen state from ONYX Land without an external
  compositor.
- **Acceptance criteria:** Session test launches Shell, shows layer surfaces
  on each output, handles workspace/fullscreen changes, and shuts down without
  orphaning child processes.
- **Verification:** Automated protocol tests plus visual checks on multiple
  outputs.

## P2 - Medium

### P2-01 - Define resilient optional-component policies

- **Component:** ONYX Runtime
- **Description:** Add explicit essential/optional component policy, health
  reporting, resource limits, persistent diagnostic records, and lifecycle
  states for initialization and shutdown.
- **Reason:** Current runtime has bounded startup/retry behavior but not the
  complete lifecycle/resource policy described by the project requirements.
- **Dependencies:** P1-02, P1-03.
- **Expected result:** An optional failure cannot destabilize the essential
  desktop path; failures are actionable and recoverable.
- **Acceptance criteria:** Failure tests cover crash during start, dependency
  failure, retry exhaustion, suspend/resume errors, and shutdown timeout.
- **Verification:** Runtime unit tests and daemon integration tests.

### P2-02 - Build the Configurator against shared schemas

- **Component:** ONYX Configurator
- **Description:** Add a graphical configuration client only after Core,
  Shell, and Wallpaper configuration schemas and migration behavior are stable.
- **Reason:** No Configurator exists; implementing it against unstable or
  duplicated schemas would create rework and inconsistent UX.
- **Dependencies:** P1-01, P1-02, P1-05.
- **Expected result:** A native UI that validates and safely edits ONYX-owned
  TOML configuration without overwriting user settings.
- **Acceptance criteria:** Round-trip, invalid-value, migration, and atomic
  save tests; visual review against `../design/DESIGN_SYSTEM.md`.
- **Verification:** Integration tests against the same validation APIs used
  by daemon and Shell.

### P2-03 - Implement an authenticated native Greeter

- **Component:** ONYX Greeter
- **Description:** Implement a graphical login/session selector using
  established PAM and Linux session infrastructure; never verify passwords
  in application code.
- **Reason:** No greeter or session entry exists; installed desktop startup
  needs a secure owner.
- **Dependencies:** P1-04 and P1-05; choose display-manager integration.
- **Expected result:** Secure authentication, keyboard/display choices,
  accessibility, error reporting, and launch/return of the ONYX session.
- **Acceptance criteria:** Successful/failed login, invalid session, user
  cancellation, and session exit all have tested, safe outcomes.
- **Verification:** Isolated PAM/session integration tests and a manual
  accessibility/security acceptance checklist.

## P3 - Low

### P3-01 - Measure and refine desktop performance and design

- **Component:** Shell / Land / Wallpaper
- **Description:** Establish shared design tokens, theme variants, idle and
  active resource baselines, and reduced-motion behavior; optimize only from
  measurements.
- **Reason:** Current Shell styles are inline and performance evidence is
  limited to an earlier Pulse ping baseline.
- **Dependencies:** P1-01, P1-04, P1-05.
- **Expected result:** Cohesive UI tokens and measurable performance
  acceptance without unnecessary polling or animation work.
- **Acceptance criteria:** Classic Mono, Ruby, Purple, and Creamy themes use
  shared tokens; accessibility contrast and idle/active CPU/memory targets
  are documented and tested.
- **Verification:** UI snapshots/accessibility review and repeatable
  hardware-recorded performance measurements.
