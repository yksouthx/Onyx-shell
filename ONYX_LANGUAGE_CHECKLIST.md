# ONYX Language Implementation Checklist

Status labels:

- `[ ]` Not implemented.
- `[~]` Partially implemented or unverified.
- `[x]` Implemented and verified.

## 1. Language engine

- [ ] Versioned `.onyx` specification and grammar
- [~] Lexer with source positions and diagnostics
  - Evidence: `crates/onyx-language/src/lib.rs`; source positions and unterminated-string diagnostics are covered, but escape sequences and complete grammar coverage are absent.
- [~] Parser with a native AST
  - Evidence: `crates/onyx-language/src/lib.rs`; import/widget/section/property test passes; nested component trees, bindings, events and full grammar are absent.
- [~] Semantic validation and strict unknown-property errors
  - Evidence: `onyx_language::validate_file` validates declarations and I/O; component-property schemas are not yet registered.
- [ ] Imports and component registration
- [ ] Property binding and reactive state
- [ ] Event handling
- [ ] Component lifecycle
- [~] Runtime loading and execution of real `.onyx` files
  - Evidence: `parse_file`, `validate_file` and CLI `check` load real files; rendering execution remains pending.
- [ ] Debug and source-mapped error reporting

## 2. Component framework

- [ ] Text, Icon, Image and Artwork
- [ ] Button, IconButton and Input
- [ ] Card, Panel and Container
- [ ] Row, Column, Grid and Stack
- [ ] ScrollView and Overlay
- [ ] Popup, Dialog and Tooltip
- [ ] ProgressBar and CircularProgress
- [ ] Slider, SeekBar and WaveSeek
- [ ] Navigation and Menu
- [ ] Media metadata and controls

## 3. Layout and rendering

- [ ] Shared layout model
- [ ] Measurement and intrinsic sizing
- [ ] Constraint propagation
- [ ] Render tree
- [ ] GTK integration
- [ ] Hidden-widget suspension
- [ ] Reduced-motion behavior

## 4. Shape Engine

- [~] Circle and square
  - Evidence: shape registry includes both kinds; SVG path generation exists, but rendering integration and visual tests are pending.
- [ ] Rounded rectangle and capsule
- [ ] Polygon shapes
- [ ] Clover and flower
- [ ] Cookie and soft-burst shapes
- [ ] Custom vector paths
- [ ] Image masks and clipping
- [ ] Morph and shape interpolation
- [ ] Reusable shape registry

## 5. Design system

- [ ] Classic Mono theme
- [ ] Ruby theme
- [ ] Purple theme
- [ ] Creamy theme
- [ ] Shared spacing and typography tokens
- [ ] Transparency and blur
- [ ] Borders, shadows and radii
- [ ] Interaction states
- [ ] Dynamic contrast tokens
- [ ] Smooth and reduced-motion animations

## 6. Widget packs

- [ ] Multiple `.onyx` file packs
- [ ] Reusable components
- [ ] Backend imports
- [ ] Configuration schemas
- [ ] Assets
- [ ] Dependencies and imports
- [ ] Pack metadata and versioning
- [ ] Validation and preview
- [ ] Lifecycle execution

## 7. Developer tooling

- [~] `onyx ui check`
  - Evidence: implemented in `onyxctl`; real media `.onyx` file smoke check passes.
- [~] `onyx ui run`
- [~] `onyx ui preview`
- [~] `onyx ui inspect`
- [~] `onyx widget validate`
- [~] `onyx widget list`
- [~] Syntax documentation
  - Evidence: `docs/ONYX_LANGUAGE.md` documents the current subset; complete grammar reference is pending.
- [~] Migration guidance
  - Evidence: media migration checklist and docs exist; 569 supplied QML components were organized into individually labeled ONYX component folders under `components/<category>/<component-id>/`, with explicit partial status.

## 8. Verification

- [~] Language unit tests
  - Evidence: focused lexer/parser tests pass; broad grammar and semantic cases remain untested.
- [ ] Component tests
- [~] Shape tests
  - Evidence: registry/interpolation/path scaling tests pass; visual output and transitions are not exercised.
- [ ] Layout tests
- [~] CLI smoke tests
  - Evidence: `.onyx` validation smoke test passes; runtime and preview explicitly remain unavailable.
- [~] Workspace build gate
  - Evidence: `sh scripts/test.sh` passes the headless workspace suite; GTK workspace build remains blocked by missing native development libraries.
