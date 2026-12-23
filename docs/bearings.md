# Bearings

Bearings points to the windows that are outside what a monitor currently shows,
with a chip at the screen edge for each. It is hidden by default and no key is
bound to it: bind one yourself, or use [`halleyctl bearings`](#halleyctl-bearings).

Bearings makes every offscreen window reachable without turning navigation into
a center-then-activate sequence. It is computed independently for each output
from that output's live camera viewport, and covers only the
[workspace](workspaces.md) the output shows.

To use it, add either action to `keybinds:`:

```rune
"$var.mod+z" "bearings-show"
"$var.mod+shift+z" "bearings-toggle"
```

- `bearings-show` shows Bearings until its key is released. Releasing Mod first
  does not leave the overlay stuck open.
- `bearings-toggle` shows or hides Bearings persistently.

Each offscreen window gets a title chip on the nearest
of eight edge lanes. Chips retain the window's projected edge position. Crowded
neighbors are grouped, and a forward/backward lane pass prevents chips from
overlapping.

Bearings stay hidden on an output while immersive fullscreen owns it, including
games, browser video, and compositor `Mod+F`. Chips return when that
presentation is parked (for example by Alt-Tab) or left. Field-maximize does
not hide them.

Clicking a chip focuses and raises its window. The camera moves only far enough
to reveal it, rather than centering it.

## Configuration

```rune
bearings:
  show-distance true
  show-icons true
  show-pinned true
  fade-distance 1200.0
  blur true
end
```

`show-distance` adds the distance beyond the current viewport edge.
`show-icons` reserves a 16-pixel application-icon slot for windows with an app
ID. Icon lookup is asynchronous; the slot remains blank until the real icon is
ready and never flashes a temporary letter. `show-pinned` keeps pinned
windows at full overlay opacity instead of
applying distance fade. Their chips reserve space for and display the same
original-Halley pin badge used on the field. `fade-distance` is clamped from 120 through 100000 field pixels.
Unpinned chips dim to 34% opacity at that distance, then disappear at 1.5 times
that distance (1800 field pixels with the default). Crowded groups include all
their eligible members in the count and use the nearest member's distance for
the fade and click target. A group disappears when even its nearest member is
beyond the cutoff, unless `show-pinned` keeps a pinned member visible.

Labels and distance text use the shared Cosmic Text renderer and the global
`font:` section. Titles are Unicode-safe and shorten after 24 characters.
Crowded groups use a count such as `3 windows`. Chip shape, palette, and borders
come from the shared [`overlays:`](overlays.md) section; `bearings.blur`
continues to control the Bearings-only backdrop effect.

With `blur true`, all chips on one output share a single persistent backdrop
capture and [configured blur filter](effects.md). The blurred result is
recomputed when the backdrop changes and then reused for every chip; Bearings does not run one
full-frame capture or blur chain per label.

## `halleyctl bearings`

The old remote controls are available unchanged:

```text
halleyctl bearings show
halleyctl bearings hide
halleyctl bearings toggle
halleyctl bearings status
```

`status` prints `visible` or `hidden`. These commands use the versioned
[`halley-api` contract](api.md), including its connection handshake and
structured failures.
