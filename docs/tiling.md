# Tiling

Tiling lets the windows you see share the monitor without overlapping. It is a
mode of one workspace: turn it on when you want it, and off again when you
don't. Everything else on that workspace, and every other workspace, stays as it
is.

## On and off

`Mod+G` tiles the windows you can see. Windows on the left stay on the left, and
those above stay above. A little of a window is enough, whether other windows or
the edge of the monitor hide the rest. Windows you could hardly see wait out of
sight behind the tiles, and so do those there is no room for. A
[sign](#windows-behind-the-tiles) counts them. With only one window in view, it
fills the space.
A maximized window goes straight to its tile. Alone, it stays where it is.

`Mod+G` again turns tiling off. Every window goes back to the size and place it
had, the view zooms back to where it was, and those that waited behind are
visible again.

Turn it on again and the tiles are back just as you left them, so you can take a
quick look at the windows as they float. Those that floated or waited behind do so
again. If a window came or went, or you moved one that was a tile, or look at
another part of the Field, the tiles are made anew.

Tiling also turns off when the last window of the workspace closes or goes
somewhere else, floating ones and those behind the tiles included. One that you
[carry](carry.md), or [brought](browse.md) somewhere and can still send back,
counts as there. Pinned windows do not count. On an empty workspace, `Mod+G`
gets it ready: the first window you open there fills the space.

## New windows

While there is room, a new window takes a tile. The tile you are using, or used
last, is split across its longer side. If it is too small for that, the biggest
one is. Windows that you
[carry](carry.md) or [bring](browse.md) here, or send here from another
workspace, take a tile too. Closing a tile gives its space back to the tiles
beside it.

There is a limit, so that every tile stays big enough to work in: at most
`max-tiles`, and none smaller than `min-width` by `min-height`. A window that
does not fit opens floating on top of the tiles, and nothing that is already
there moves.

Some apps, such as Steam, ask for a size of their own that is bigger than that.
They get it while there is room. Otherwise they get an ordinary tile, and what
they draw beyond its edges is cut off. To let such an app float instead, set
`tile false` in a [window rule](window-rules.md).

While a window is maximized or fullscreen, new windows open floating on top of
it, and it stays as it is. They keep floating afterwards; `Mod+Shift+G` gives one
a tile.

These always float: dialogs, pop-ups, [pinned](field.md) windows and windows of
one fixed size. The `tile` [window rule](window-rules.md) decides for an app.

## The view stays put

While a workspace is tiled, its view does not pan or zoom, so the tiles always
fill the monitor. `center-last-focused` and zoom to fit do nothing there. If you
choose a window that is out of view, such as with Alt+Tab, it comes to you.

With `lock-view false`, the view moves as anywhere else. The tiles stay at their
place, and windows you open away from them float.

## Floating windows

Floating windows stay above the tiles, also when you click a tile. They move and
resize as anywhere else, and dragging one never tiles it.

A tile that floats gets back the size it had before. One that opened as a tile never
had another size, so it gets a share of the monitor, set by `float-size`, or the size
a [window rule](window-rules.md) gives it.

- `Mod+Shift+G` lets the focused tile float, or gives a floating window a tile.
- `Mod+X` drops the focused window behind the tiles, floating or not. The others
  share the space of a tile. When tiling is off, it puts a window behind the
  others.
- `Mod+Shift+X` gets the last one back. [Browse](browse.md) and Alt+Tab find them
  too. One that floated floats again, where it was. One that was a tile gets a
  tile if there is room.

## Windows behind the tiles

A small sign in a corner says how many windows are behind the tiles. It is there
for as long as there are any.

- **Click** it to get the last one back, as `Mod+Shift+X` does.
- **Rest the mouse on it** and it opens to show which one that is, and the key.

It stands beside the sign for [hidden pins](field.md#hiding-pins), in the corner
that `field.pins.hidden-corner` sets, and opens and moves like the icons for
windows that [want attention](workspaces.md#when-an-app-wants-attention). There is
none over a fullscreen window. `behind-sign false` turns it off.

## Moving tiles

Drag a tile and an outline shows exactly where it goes:

- in the **middle** of another tile, the two trade places
- near an **edge** of another tile, it goes beside that one
- at the **edge of the monitor**, it takes that whole side

A window you drag out of the [Carry](carry.md) drawer goes between the tiles in
the same way.

## Resizing tiles

Drag the gap between tiles, or right-drag inside a tile with `Mod` held to move
the gap nearest to the mouse. Double-click a gap to give all tiles equal shares.

## Keys

| Keybind | Action | What it does |
|---|---|---|
| `Mod+G` | `tiling` | Turn tiling on or off on this workspace |
| `Mod+Shift+G` | `tile-toggle` | Let the focused tile float, or give the window a tile |
| `Mod+X` | `drop-behind` | Drop the focused window behind the tiles |
| `Mod+Shift+X` | `fetch-behind` | Get the last one back |
| `Mod+Shift+Arrow` | `tile-move DIRECTION` | Move the tile that way, see below |
| `Mod+Z` | `tile-undo` | Undo the last move, trade, flip or resize |
| `Mod+Ctrl+Arrow` | `resize-window-DIRECTION` | Move the gap beside the tile that way |

What `Mod+Shift+Arrow` does shows on the screen before you press it:

- What **lines up** with the tile on that side trades places with it. That can be
  one tile as high or as wide, or several that are together.
- A tile that does **not line up** shares its space: yours takes the half it was
  already nearest to. A small tile goes below or above a tall one this way.
- With **nothing there**, the tile takes that whole side of the monitor.

`Mod+Z` goes back one change at a time, whether you made it with the keyboard or
the mouse. It starts afresh when a tile comes or goes.

Three more actions have no key until you give them one:

- `tile-flip` stacks the focused tile and the one after it if they are side by
  side, and puts them side by side if they are stacked. The last one goes with the
  one before it. The other tiles stay as they are.
- `tile-even` gives all tiles equal shares, as double-clicking a gap does
- `tile-trade DIRECTION` trades places with the tile on that side, whatever its
  size

`tile-flip`, `tile-even`, `tile-trade` and `tile-move` only work while the focused window is
a tile. Their keys can do something else the rest of the time: `Mod+Shift+Arrow`
moves a tile, and otherwise the floating window. Use `with scope "tile"` to bind any other action only
for tiles.

`halleyctl tiling` does the same from a script; see
[Window control](window-control.md#tiling-browse-and-carry).

## With other features

- **Apps that change size** fade from what they showed before into their new
  contents, as they do for fullscreen and maximize.
- **Fullscreen and maximize** cover the tiles. The other tiles step back and
  fade away, and come forward again as the window returns to its tile.
- **[Decay](decay.md)** leaves a tiled workspace alone.
- **A different monitor size** scales the tiles. Those that no longer fit float.

## Configuration

```rune
tiling:
  gap 12
  max-tiles 4
end
```

| Setting | Accepts | Default | What it does |
|---|---|---|---|
| `gap` | 0 to 256 | `field.gap` | Space between tiles, and around them |
| `max-tiles` | 1 to 20 | 12 | The most tiles on a workspace |
| `min-width` | 1 to 10000 | 440 | A new tile never makes any tile narrower than this |
| `min-height` | 1 to 10000 | 300 | Or lower than this |
| `visible` | 0.0 to 1.0 | 0.15 | How much of a window must show for it to be tiled when you turn tiling on |
| `float-size` | 0.1 to 1.0 | 0.6 | How much of the monitor's width and height a window that opened as a tile gets when it first floats |
| `lock-view` | `true`, `false` | `true` | Whether the view stays on the tiles |
| `hide-covered` | `true`, `false` | `true` | Whether tiles fade away behind a maximized or fullscreen window |
| `covered-scale` | 0.2 to 1.0 | 0.9 | How small they get as they do, and a window you drop behind; `1` only fades them |
| `behind-sign` | `true`, `false` | `true` | Whether a sign counts the windows behind the tiles |
| `edge-distance` | 0 to 400 | 24 | How close to the edge of the monitor a tile takes that whole side, in screen pixels |
| `outline-width` | 0 to 16 | 3 | Outline of where a dragged tile goes |
| `outline-colour` | hex colour | focused border | Its colour |
| `outline-fill` | 0.0 to 1.0 | 0.15 | How strongly it is filled in |
| `handle-length` | 0 to 1000 | 48 | Length of the handle in a gap; `0` hides it |
| `handle-width` | 1 to 64 | 4 | Its width |
| `handle-colour` | hex colour | focused border | Its colour |
| `duration-ms` | 0 to 2000 | 220 | How long windows take to move into place |
| `motion`, `curve`, `damping-ratio`, `stiffness` | | `ease-out-cubic` | How they move, as for [every animation](animations.md#your-own-curves) |

An app that needs more room than `min-width` and `min-height` gets it. With
`animations.enabled false`, everything moves at once.
