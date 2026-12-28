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
halleyctl window focus left|right|up|down
halleyctl window resize left|right|up|down [SELECTOR] [--output OUTPUT]
halleyctl window fullscreen|maximize|pin [on|off|toggle] [SELECTOR] [--output OUTPUT]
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
focused, latest and pinned flags, when it last had the focus, Field position (its middle), size, and where it
is on screen if it is. `info` prints the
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

## Size and state

`resize` makes a window a step narrower, wider, shorter or taller, like the
resize keys. For a tile it moves the gap beside it.

`fullscreen`, `maximize` and `pin` switch between on and off. With `on` or `off`
they do only that, so a script can say it twice:

```sh
halleyctl window fullscreen on app:mpv
halleyctl window pin off
```

`halleyctl pins show|hide|toggle` shows or hides the pinned windows of a monitor,
and `halleyctl zoom in|out|reset|fit` zooms the view. Both act on the current
monitor unless you name one with `--output`, except `fit`, which is for all of
them.

## Tiling, Browse and Carry

| Command | What it does |
|---|---|
| `halleyctl tiling on\|off\|toggle` | Tile the windows you see, or stop |
| `halleyctl tiling tile\|float [SELECTOR]` | Give a window a tile, or let it float |
| `halleyctl tiling move left\|right\|up\|down [SELECTOR]` | Move a tile that way |
| `halleyctl tiling trade left\|right\|up\|down [SELECTOR]` | Trade places with the tile on that side |
| `halleyctl tiling flip`, `even` | Stack the focused tile and its neighbour or put them side by side, or give all tiles equal shares |
| `halleyctl tiling undo` | Undo the last change to the tiles |
| `halleyctl tiling drop-behind`, `fetch-behind` | Drop the focused window behind the tiles, or get the last one back |
| `halleyctl browse bring SELECTOR` | Bring a window here from wherever it is |
| `halleyctl browse send-back [SELECTOR]` | Send a brought window back where it was |
| `halleyctl browse open\|close\|toggle` | Open or close the mosaic |
| `halleyctl carry pick-up [SELECTOR]` | Pick up a window that is on show |
| `halleyctl carry put-down [SELECTOR\|all]` | Put one down here, or all of them |
| `halleyctl carry drawer` | Open the drawer and select in it, or hide it |

They follow the same rules as the keys, which [Tiling](tiling.md),
[Browse](browse.md) and [Carry](carry.md) explain. When nothing could happen, the
command says why and ends with an error.

`tiling` and `browse` commands take `--output`. For `browse bring` that is the
monitor the window comes to:

```sh
halleyctl browse bring app:firefox
halleyctl browse bring app:firefox --output DP-2
```

## Closing

`close` sends the XDG or X11 close request, exactly as `Mod+Q` does.
