# Older configuration spellings

Configs written for earlier Halley releases keep loading. Halley still reads
the older spellings below, but the generated config and these docs use the
current ones only, and new spellings are never added to this list. If a config
sets both an older and a current spelling, the current one wins. The full
list lives in `halley-config/src/aliases.rs`, and keybind actions have their
own table under [Older action spellings](keybinds.md#older-action-spellings).

Two spellings are always accepted and are not "older": `snake_case` for any
key (`bg_colour` is `bg-colour`), and the American `color` for any key that
contains `colour`.

## Renamed sections

An older section name works for every key in the section it became.

| Older section | Current section |
|---|---|
| `background:`, `gesso:` | `wallpaper:` |
| `overlay:` | `overlays:` |
| `zoom:` (top level) | `field:` → `zoom:` |

## Renamed keys

| Older key | Current key |
|---|---|
| `field.gap-px` | `field.gap` |
| `field.pins.badge-corner` | `field.pins.corner` |
| `field.pins.pin-colour` | `field.pins.colour` |
| `field.pins.bg-colour` | `field.pins.background-colour` |
| `decay.outside-delay-seconds` | `decay.delay-seconds` |

## Renamed gesture names

| Older name | Current name |
|---|---|
| `apogee-open`, `overview-open` | `zoom-fit-open` |
| `apogee-close`, `overview-close` | `zoom-fit-close` |
| `apogee-swipe-DIRECTION-FINGERS` | `zoom-fit-swipe-DIRECTION-FINGERS` |

## Renamed actions

`cluster-slot-N` now switches to workspace N. The other older action names are
in the table linked above.

## Removed sections

`apogee:` is no longer read, because [zoom to fit](zoom-fit.md) replaced
Apogee. `clusters:`, `tile:` and `stacking:` are no longer read, because
clusters are gone. A config that still has them loads normally; the sections
can be deleted.

## Removed settings

These are no longer read. A config that still has them loads normally; they can
be deleted.

- `decay.inside-delay-seconds`: [automatic decay](nodes.md#automatic-decay)
  applies only to windows entirely off screen.
- `decay-zone:` (or `focus-ring:`) inside a `view.output` entry, and
  `debug.show-decay-zone` (or `debug.show-focus-ring`): the screen edge is the
  only boundary.
- `animations.arrange:`, because Arrange is gone.
- `animations.cluster:`, the `cluster:` entries inside `autostart:`, and
  `cluster-participation` in a window rule, because clusters are gone.

## Removed actions

A key or gesture bound to one of these does nothing, as if it were not bound.
The name is never run as a shell command.

- `arrange-visible`, `undo-arrange`: Arrange is gone.
- `cluster-mode`, `cluster-layout-cycle`, `cluster-toggle-float`,
  `cluster-focus-DIRECTION`, `cluster-tile-swap-DIRECTION`
  and their older spellings, and any binding with `scope "cluster"`, `"tile"`
  or `"stack"`: clusters are gone.
