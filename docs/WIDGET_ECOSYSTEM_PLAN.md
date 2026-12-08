# ONYX widget ecosystem: Lucid inventory and implementation plan

Status: reference inventory complete; native widget runtime foundation started.
Reference reviewed: local Lucid 1.21.2 source/configuration and the upstream
[Lucid repository](https://github.com/Sn3akyy1/lucid) and
[published project documentation](https://sn3akyy1.github.io/lucid/docs.html).

Lucid describes 25 widget kinds and close to 90 visual variants. The inventory
below groups variants under each kind. Interactions and data sources are based
on its published feature descriptions and the local widget sources. Dependencies
are service/provider expectations, not a recommendation to copy Lucid's runtime.
Exact optional services vary by widget and host setup.

## Complete widget catalog

| Lucid widget | Purpose and appearance | Interaction | Data and dependencies | Resource notes | ONYX mapping |
| --- | --- | --- | --- | --- | --- |
| Clock | Digital, stacked, analog, shaped, minimal, world-clock, scalloped, poster, and banded-face variants | Change face, hour mode, seconds, date, zones; timer/reminder pages are part of Lucid's clock app | Local clock/time-zone database | Low; seconds and animated hands need visible-only updates | Partial: ONYX digital local clock with optional seconds |
| Calendar | Month, week, today, next reminders | Navigate dates; open/edit reminders | Local date/calendar and Lucid reminders | Low; refresh on date/reminder events | Not implemented; no calendar provider |
| Progress | Day/week/month/year progress using rings, bars, or dots | Variant and display options | Local time/calendar | Low; minute-level refresh | Not implemented |
| System | CPU/RAM/disk/network/temperature/GPU as rings, meters, graph, tiles | Select metrics and display style | Host statistics; optional GPU/thermal sources | Sampling interval configurable; share one collector | Partial: CPU and memory text card; process-shared one-second cache; other metrics absent |
| Quick toggles | Round controls, morphing shapes, button pill, quick-settings tiles | Toggle supported host controls | Network, Bluetooth, audio, brightness and power services as available | Event-driven service state; do not poll each tile | Not implemented; no quick-settings backend |
| Battery | Ring, cell, detail, and wireless-device charge | Open power options; inspect devices | Power supply and paired-device battery data | Low; event-driven battery updates | Not implemented; provider absent |
| Media | Artwork card, disc, cover, progress and compact/expanded forms | Previous/play-pause/next, seek, choose player | MPRIS players, metadata and artwork | Low when idle; artwork cache; no continuous disc animation when hidden | Not implemented; no MPRIS client |
| Lyrics | Word-by-word karaoke, line view, scrolling song | Seek by line; choose presentation | MPRIS timing plus lrclib.net lookup/cache | Network only while visible and missing cache; synchronize from playback events | Not implemented; lyrics/provider absent |
| Visualiser | Bars, mirrored bands, waveform; configurable size/density | Choose look, size and visual options | Cava output; rests while no music plays | Highest sustained visual cost; suspend when hidden or silent | Not implemented; no audio sample/spectrum API |
| Weather | Current conditions, compact card, forecast and hourly curve | Select location/units and forecast view | Configured weather source and network | Cache responses; refresh at provider interval | Not implemented; no weather service |
| Sun | Sun path, sunrise/sunset and daylight curve | Location and display options | Location/coordinates plus solar calculation/weather context | Low; recompute on location/date change | Not implemented |
| Notes | Sticky note, ruled page, or single-line note | Edit text; persist content | Local widget state | Low; persistence writes on edit/debounce | Not implemented; no widget persistence |
| To-do | Checklist or next-item card | Add/check/reorder tasks | Local task state; optional external provider not assumed | Low; update on edits | Not implemented |
| Timer | Countdown, pomodoro, stopwatch | Start/pause/reset and set duration | Local monotonic clock | Low; one timer only while active | Not implemented; clock can share timer service |
| At a Glance | Combined date, weather, reminders/next useful item | Open the source item | Calendar, weather, reminders | Aggregate existing providers; never collect duplicate data | Not implemented |
| Photo | Local photo/image card | Choose/advance image where configured | User-selected local images | Decode/cache thumbnails; do not repeatedly decode full files | Not implemented |
| Fetch | Machine summary styled like terminal fetch output | Refresh or change displayed fields | Host information and local fetch-style data | Low; event/cache based, not command-per-frame | Not implemented |
| Thermals | Temperature and fan display, including rings | Select sensors and supported fan controls | Hardware sensors; optional fan-control permissions | Sensor interval configurable; privileged write controls require explicit support | Not implemented; no sensor provider |
| Network | Network throughput and connection summary | Open network settings/details | Network-manager or host interface statistics | Share collector with System; modest interval | Not implemented |
| Games | Game/library summary | Open or launch selected game | Local Steam/library metadata and desktop entries | Scan on change/startup; avoid repeated library scans | Not implemented |
| Shortcuts | User-chosen system/app actions | Activate configured shortcut | Explicit ONYX action or desktop entry | Low; validate actions and avoid shell-string execution | Not implemented |
| Search | Desktop search entry/card | Search and launch result | Desktop applications and configured search providers | Work only on user input; debounce search | Not implemented; current shell launcher is a starting point |
| GitHub | Contribution grid and profile summary | Open profile/repository | GitHub account/public API and network | Cache; rate limits and credentials must be respected | Not implemented |
| Palette | Current theme colors and palette swatches | Inspect/select palette or accent | ONYX theme state | Negligible | Not implemented; shell has configured accent only |
| Phone | KDE Connect device, status, files, clipboard, ring and media controls | Rescan, send/select files, ring, clipboard, browse, ping, media controls | KDE Connect pairing/service and network peer | Event-driven; avoid scans until requested | Not implemented; no phone integration |

### Widget-related Lucid behavior outside the 25 kinds

The local source/configuration and upstream documentation also show the shared
widget panel/editor, live variant previews, instance options, drag placement,
resize/zoom, edge and center snapping, z-order, saved layouts, wallpaper-level
desktop surfaces, multi-monitor association, and edit-mode undo/revert. These
are ecosystem capabilities, not additional widget kinds. Lucid's wider shell
also has media panel lyrics, control-center gauges, desktop icons, wallpaper
picker/live wallpaper, image tools, and themed system settings; those are not
counted as desktop widgets here.

The local board file stores widget IDs/types/variants, x/y, width/height,
pinning, zoom, z-order, display name, options, and saved/last/stashed instances.
ONYX must persist its own stable instance IDs and display-relative geometry;
it must never edit Lucid's files.

## Current ONYX APIs that can be reused

- GTK4 and gtk4-layer-shell render in the established `onyx-shell` process.
- Shell configuration already supports panel/dock settings and per-monitor
  overrides. It does not yet support widget instances or wallpaper regions.
- Pulse gives the shell a shared event connection for workspace, fullscreen,
  and component lifecycle state. It has no MPRIS, system-statistics, wallpaper,
  or widget events today.
- Core configuration merging/validation and Fast Execute process management
  exist. The component registry is intended for external services, not
  in-process GTK widgets.
- The current launcher can be reused as a surface for search/shortcut actions;
  the panel clock and new clock/system cards are the only implemented
  widget-like elements.

## Native implementation shape

Preserve the documented shell architecture: one in-process GTK widget catalog
and renderer, a shared validated ONYX widget configuration, and event-driven
providers owned by the shell or existing ONYX services. Keep external widgets
out of scope unless there is a specific security or fault-isolation need.

Each instance should have a stable ID, kind, enabled state, dimensions, output,
workspace visibility, z-order, options, and one positioning policy:

- `fixed`: keep the saved display-relative coordinates;
- `adaptive`: choose a composition-aware free region only if no manual lock is
  set;
- `anchored`: position relative to a selected detected or manual anchor;
- `reactive`: adjust allowed style properties while preserving placement.

Manual coordinates must be an explicit lock and automatic layout must never
silently replace them. Wallpaper analysis should run on image change, cache its
result by wallpaper identity and dimensions, and expose dominant colors,
brightness/contrast regions, empty regions, and optional manually confirmed
anchors. Low-cost image analysis is a feasible first milestone; semantic
recognition of a sun, eclipse, building, or mountain is not present and should
remain optional until a dependable local method is selected.

Audio should have one shared media provider and one optional spectrum provider.
Start with MPRIS metadata/playback/position and cached artwork; add lyrics
lookup only while shown; then add one shared Cava/spectrum interface. All
visualizers should consume that shared interface, have bounded update rates,
and pause on hidden/inactive workspaces or silence. The named forms (circular
spectrum, waveform, fluid, bars, landscape, pulse, orbit, vinyl, rings, radial,
particles, ambient field) are rendering styles over shared audio data, not
separate audio runtimes.

Wallpaper palette generation should be a shared library operation in the shell
or a single existing ONYX service, emit contrast-checked design tokens, and
preserve per-color user locks and the previous manual theme. It should not spawn
one process per surface or add Matugen as a required runtime dependency.

## Acceptance sequence and status

| Phase | Deliverable | Current status |
| --- | --- | --- |
| 1 | Existing architecture and Lucid reference inventory | Inventory/audit recorded here; architecture remains GTK in-process |
| 2 | Native widget instance catalog, persistence, configuration, lifecycle | Partial and tested: strict config store, fixed placement, clock/system surfaces, visibility-aware refresh; no visual editor |
| 3 | Media, lyrics, and shared audio visualizations | Not implemented |
| 4 | Wallpaper composition cache, anchors, fixed/adaptive placement | Not implemented |
| 5 | Shared contrast-aware wallpaper theme with user overrides | Not implemented |
| 6 | Remaining system, productivity, and ambient catalog | Not implemented |
| 7 | Persistence, lifecycle, workspace, display, performance, visual QA | Not implemented for widgets; desktop acceptance remains outstanding |

