# ONYX design system

Status: audit and token proposal only. The tokens and theme names below are
not yet implemented as a shared library or applied across all applications.

## Current UI audit

The graphical implementation is a GTK4 prototype in `apps/onyx-shell`. It
uses GTK boxes, buttons, labels, a search entry, panels, a dock, and standalone
clock/system widget surfaces. The current stylesheet is one inline CSS string
in `apps/onyx-shell/src/main.rs`.

Observed styling:

- Fixed near-black translucent panel/card backgrounds, light foreground and
  muted title text.
- User-configurable RGB accent is used for a one-pixel border.
- 12 px panel/card corner radius, 14 px widget-card padding, and local
  3/6/8/10/12 px gaps and margins.
- Typography mostly inherits GTK defaults; widget values use a larger,
  semibold size.
- No centralized font scale, icon policy, elevation tokens, blur policy,
  shared animation system, or theme variants were found.
- No common token package currently spans Shell, Land, Greeter, or
  Configurator. The terminal has an independent `.calm` theme system.

These observations describe the prototype, not a design-complete UI.

## Design principles

- Minimal, modern, precise, and cohesive rather than decorative.
- Use semantic tokens shared by ONYX-owned graphical applications.
- Preserve legibility, keyboard operation, and reduced-motion preferences.
- Prefer opaque/translucent surfaces that remain readable without blur.
- Avoid continuous animation and expensive effects while surfaces are hidden.
- Keep terminal colors/configuration independent unless an explicit shared
  theme bridge is designed.

## Proposed token families

| Family | Tokens |
| --- | --- |
| Color | `background`, `surface`, `surface-raised`, `text-primary`, `text-secondary`, `text-disabled`, `accent`, `accent-contrast`, `border`, `success`, `warning`, `error`, `focus-ring` |
| Typography | `font-family`, `size-xs`, `size-sm`, `size-body`, `size-title`, `size-display`, `weight-regular`, `weight-medium`, `weight-semibold`, `line-height` |
| Spacing | 4 px base scale: `space-1` 4, `space-2` 8, `space-3` 12, `space-4` 16, `space-6` 24, `space-8` 32 |
| Shape | `radius-sm` 4, `radius-md` 8, `radius-lg` 12, `radius-pill` |
| Elevation | `border-subtle`, `shadow-low`, `shadow-overlay`; disable shadows where compositing cost or contrast is unfavorable |
| Motion | `duration-fast`, `duration-normal`, `duration-emphasis`, `easing-standard`; honor reduced-motion settings and stop hidden-surface updates |

Proposed initial theme names are **Classic Mono**, **Ruby**, **Purple**, and
**Creamy**. Each theme should map the same semantic roles to colors rather than
define component-specific styles. Exact palettes are to be selected after
contrast checks and visual review; no palette is represented as implemented
here.

## Implementation direction

Introduce one small shared Rust token/schema package when a second ONYX
graphical consumer exists. Keep theme values in validated TOML, preserve user
overrides, and have GTK CSS generated from semantic tokens. Land animation
timings remain compositor-owned; Shell should consume documented timing and
reduced-motion behavior rather than duplicate compositor policy.

## Acceptance criteria

- All ONYX graphical applications use the same semantic token names and
  theme selection.
- Text and interactive-state contrast is measured against WCAG AA targets.
- Keyboard focus, hover, pressed, disabled, and error states are specified.
- Reduced-motion mode disables nonessential animation.
- Theme changes do not rewrite unrelated user configuration.
- Visual snapshots cover each initial theme and at least one multi-monitor
  layout.
