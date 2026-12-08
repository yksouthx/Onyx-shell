# Media Widget Migration Checklist

Status labels:

- `[ ]` Not implemented.
- `[~]` Partially implemented or unverified.
- `[x]` Implemented and verified.

## 1. Native migration

- [~] Supplied `MediaWidget.qml` inventoried
  - Evidence: no QML source file was present in the repository/workspace; the supplied migration specification was inventoried.
- [~] Native `.onyx` source for the media pack
  - Evidence: `crates/onyx-widget-library/media-player.onyx` parses through `onyxctl ui check`.
- [~] Shared media component API
  - Evidence: `onyx-mpris::MediaState`, `MediaCommand`, and `MediaVariant` are shared Rust types.
- [~] Configuration schema
  - Evidence: `.onyx` properties are parsed; typed per-variant schema registration remains pending.
- [~] Migrated widget manifest
  - Evidence: `onyx-widget-library::MediaWidget` has a real widget manifest and lifecycle; GUI registration remains pending.
- [~] Migration documentation
  - Evidence: `docs/ONYX_LANGUAGE.md` documents source and CLI migration syntax.

## 2. MPRIS backend

- [~] D-Bus player discovery
  - Evidence: zbus session D-Bus discovery and player proxy implementation compile; live-player smoke test remains pending.
- [~] Player selection and switching
  - Evidence: `MediaWidget::select_player` retains selection across calls and a unit test verifies it; selection against a live multi-player D-Bus session is not tested.
- [~] Playback state
  - Evidence: snapshot reads `PlaybackStatus` and `Position` through zbus.
- [~] Track title and artist
  - Evidence: metadata Dict parsing reads title/artist/art URL/length fields; live-player verification remains pending.
- [~] Album artwork URI
  - Evidence: snapshot reads `mpris:artUrl`; artwork fetching, decoding and display remain unimplemented.
- [~] Duration and position
  - Evidence: snapshot reads `Position` and `mpris:length`.
- [~] Previous, Next and Play/Pause
  - Evidence: zbus Player command calls are implemented.
- [~] Seek
  - Evidence: Seek, SetPosition and fraction seek are implemented and unit tested.
- [~] Capability detection
  - Evidence: snapshot reads CanGoPrevious, CanGoNext, CanPlay and CanSeek.
- [~] Missing-player and error states
  - Evidence: missing-player snapshots and proxy errors are represented in `MediaState.error`.
- [ ] Shared provider with event-driven updates
  - Evidence: backend class supports one connection, but `MediaWidget` reconnects on every update/command and has no event subscription.

## 3. Artwork and palette

- [ ] Local artwork loading
- [ ] Remote artwork loading with controlled limits
- [ ] Asynchronous loading
- [ ] Safe cache
- [ ] Decode and scaling
- [ ] Fallback artwork
- [ ] Color extraction
- [ ] Automatic contrast
- [ ] Animated palette transitions

## 4. Visual variants

All variants share `MediaVariant` typed parsing and round-trip tests:
`onyx-mpris/src/lib.rs`; GTK rendering implementations are not present.

- [~] `card`
- [~] `row`
- [~] `art`
- [~] `disc`
- [~] `pill`
- [~] `orbit`
- [~] `shape`
- [~] `capsule`
  - Evidence for each: variant identifiers and round-trip tests exist in `onyx-mpris`; visual implementations do not.

## 5. Advanced behavior

- [ ] Artwork transitions
- [ ] Waveform seek
- [ ] Circular and linear progress
- [ ] Position interpolation
- [ ] Interactive seeking
- [ ] Marquee titles
- [ ] Animated controls
- [ ] Hover and press states
- [ ] Configurable artwork masks
- [ ] Shape morphing
- [ ] Automatic fallback

## 6. Verification

- [~] Native Rust backend tests
  - Evidence: `onyx-mpris` unit tests pass; live D-Bus discovery and real-player control tests are not available in the environment.
- [~] Media state and control tests
  - Evidence: basic state/default, variant mapping and seek math tests pass; backend command integration is not exercised.
- [ ] Variant rendering tests
- [ ] Real-player smoke test
- [ ] Missing-player test
- [ ] Cache and resource-limit tests
- [~] Workspace build and test gate
  - Evidence: focused crates and `onyxctl` tests pass; full GTK workspace gate was not rerun.
