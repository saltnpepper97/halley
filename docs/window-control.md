# Controlling windows with `halleyctl window`

`halleyctl window` lists, focuses, moves and closes windows from a terminal or a
script. Every application window, native or XWayland, has one stable window ID
until it closes. Popups, layer-shell surfaces and X11 override-redirect menus
are not listed. Up to Halley 0.9 the command was called `halleyctl node`, and
that name still works.

```text
halleyctl window list [--output OUTPUT] [--json]
halleyctl window info [SELECTOR] [--output OUTPUT] [--json]
halleyctl window focus [SELECTOR] [--output OUTPUT]
halleyctl window move left|right|up|down [SELECTOR] [--output OUTPUT] [--distance UNITS]
halleyctl window move to X Y [SELECTOR] [--output OUTPUT]
halleyctl window close [SELECTOR] [--output OUTPUT]
```

## Selectors

Selectors are `focused`, `latest`, a bare numeric ID, `id:NUMBER`,
`title:TEXT`, and `app:TEXT`. Title and app matching are case-insensitive
substrings and return an error when ambiguous. With no selector, commands use
the focused window and otherwise the latest one. `--output` limits selection to
one connector.

## Listing

`list` groups windows by output and marks the focused window with `*`, the
latest with `+`, and others with `-`. Each entry includes its application ID,
role, protocol family, modal and parent relationships, child-popup count,
focused, latest and pinned flags, Field position, and size. `info` prints the
same fields for one window. `--json` is available for both and is the stable
form for scripts.

## Moving

Without `--distance`, `move` shifts a window by 80 Field units. With
`--distance UNITS` (or `--distance=UNITS`), it shifts it by that many. Windows
may overlap, so nothing on the Field blocks a move. A pinned window moves on its
monitor instead of the Field.

```sh
halleyctl window move right --distance 10
halleyctl window move up app:firefox --output DP-1 --distance 200
```

Distances are positive whole numbers in `1..=2147483647` Field units. Field
units are logical coordinates at native camera zoom, not physical pixels, so
zoom and output scaling change how far a move looks but not how far it goes.

`move to X Y` places a window's client top-left at exact coordinates relative
to its monitor's Field origin. Negative values are accepted.

```sh
halleyctl window move to 300 200
halleyctl window move to -300 200 app:firefox -o DP-1
```

A move past the coordinates Halley can represent fails without moving anything.
Pinned, fullscreen, maximized and currently dragged windows, and windows on a
workspace that is not showing, reject movement. Moves use
[`animations.window-move`](animations.md), and repeated commands continue from
the visible position.

The same movement is available as a key: see `window-move` under
[Actions](keybinds.md#actions). To send a window to another workspace, use
[`halleyctl workspace move`](workspaces.md#taskbars-and-scripts).

## Closing

`close` sends the XDG or X11 close request, exactly as `Mod+Q` does.
