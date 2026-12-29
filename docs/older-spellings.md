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
| `decorations.border-radius` | `decorations.border.radius` |
| `field.pins.badge-corner` | `field.pins.corner` |
| `field.pins.pin-colour` | `field.pins.colour` |
| `field.pins.bg-colour` | `field.pins.background-colour` |

## Renamed gesture names

| Older name | Current name |
|---|---|
| `apogee-open`, `overview-open` | `zoom-fit-open` |
| `apogee-close`, `overview-close` | `zoom-fit-close` |
| `apogee-swipe-DIRECTION-FINGERS` | `zoom-fit-swipe-DIRECTION-FINGERS` |

## Renamed animations

Windows no longer fly in from the launcher. `type "launch"` under
`animations.window-open:` is now `"rise"`, and `type "retract"` under
`animations.window-close:` is `"sink"`.

## Renamed actions

`node-move` is now `window-move`, and `cluster-slot-N` switches to workspace N.
The other older action names are
in the table linked above.

## Removed sections

`bearings:` is no longer read, because Bearings is gone and [Browse](browse.md)
shows the windows out of sight. `apogee:` is no longer read, because [zoom to fit](zoom-fit.md) replaced
Apogee. `clusters:`, `tile:` and `stacking:` are no longer read, because
clusters are gone. `node:`, `physics:` and `placement:` are no longer read,
because windows no longer collapse into nodes. A config that still has
them loads normally; `halleyctl config verify` points them out so they can be
deleted.

`trail:` is no longer read either, because [Alt+Tab](alt-tab.md) does what Trail
did.

## Removed settings

These are no longer read. A config that still has them loads normally;
`halleyctl config verify` points them out so they can be deleted.

- `decay-zone:` (or `focus-ring:`) inside a `view.output` entry, and
  `debug.show-decay-zone` (or `debug.show-focus-ring`): the decay they
  belonged to is gone.
- `decay.outside-delay-seconds` and `decay.inside-delay-seconds`: `decay:` is
  now a [different feature](decay.md) with one `delay-seconds`. With only the
  old settings it stays off, whatever `decay.enabled` says.
- `decay.pinned`: pinned windows never decay.
- `browse.forget-distance`: a brought window can go back however far you move
  it.
- `browse.unmatched-opacity`: carried windows are pictures in Browse like any other,
  so the search leaves out those that do not match.
- `field.close-restore-nodes`, `animations.node:` and `effects.shadows.node:`,
  because windows no longer collapse into nodes.
- `zoom.max`, `zoom.smooth`, `zoom.filter` and `zoom.sharpen` in a top-level
  `zoom:`, because zoom is always smooth and stops at 100%.
- `animations.arrange:`, because Arrange is gone.
- `animations.cluster:`, the `cluster:` entries inside `autostart:`, and
  `cluster-participation` in a window rule, because clusters are gone.

## Removed actions

A key or gesture bound to one of these does nothing, as if it were not bound.
The name is never run as a shell command.

- `toggle-state`: windows no longer collapse into nodes.
- `arrange-visible`, `undo-arrange`: Arrange is gone.
- `trail-prev`, `trail-next`: Trail is gone.
- `bearings-show`, `bearings-toggle`: Bearings is gone.
- `cluster-mode`, `cluster-layout-cycle`, `cluster-toggle-float`,
  `cluster-focus-DIRECTION`, `cluster-tile-swap-DIRECTION`
  and their older spellings, and any binding with `scope "cluster"` or `"stack"`:
  clusters are gone. `scope "tile"` now means a [tile](tiling.md).
