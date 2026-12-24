# Join

Put two windows side by side, or one above the other, and use them as one. They
move, resize, maximize and travel together, and share one divider.

A join is always exactly two windows, and you make every one yourself. You can
have as many joins as you like.

## Joining two windows

`Mod+J`, if you add the binds [below](#keys), starts from the focused window,
which gets an outline. Every window it can be joined to gets a letter, and the
rest is dimmed. Then pick the other window and the side it goes to:

- **Keyboard:** press its letter, then an arrow key.
- **Mouse and keyboard:** point at it, then press an arrow key.
- **Mouse:** press on it, drag a little toward a side, and let go. Dragging back
  to where you began picks no side. A finger on a touchscreen does the same.

`Backspace` goes back a step. `Esc`, a right-click or `Mod+J` again changes
nothing.

The focused window stays where it is, at its size. The other one comes to it and
takes over its height (left or right) or its width (above or below). The pair may
reach past the edge of the monitor; the view does not move.

You can join windows you can see enough of to pick. Pinned, maximized and
fullscreen windows cannot be joined, and neither can one that is already in a
join. If something cannot be done, a message in the middle of the monitor says
why.

## Using a pair

- **Moving** either window moves both, also to other workspaces and monitors.
- **The divider** between them can be dragged. It changes how they share the
  space, and the pair stays the same size.
- **Resizing** an outer edge changes only the window it belongs to, or both where
  the edge runs along both.
- **Swapping** exchanges the two. Each keeps its size.
- **Rotating** turns side by side into one above the other, and back.
- **Maximizing** either one gives the monitor to both, like in a tiling
  compositor. The divider, swapping and rotating still work. Restoring puts the
  pair back where it was, with whatever you changed.
- **Fullscreen** covers the monitor with one window. The pair is there again when
  it leaves fullscreen.
- **Pinning** either one pins both.

[Carry](carry.md), [Bring](bring.md) and [Decay](decay.md) treat a pair as one.
Alt+Tab still lists both windows, and focus moves between them as between any
others.

## Separating

`Mod+J` on either window separates them. Both stay where they are and get back
the size they had before they were joined. With `restore-size false`, they keep
the size they have in the pair. A maximized pair cannot be separated; restore it
first.

If one window closes, the other becomes an ordinary window in the same way. If
the pair was maximized, the window that is left fills the monitor.

## Keys

The actions have no default keys. These are the suggested ones:

```rune
"$var.mod+j" "join"
"$var.mod+r" "join-rotate"
"$var.mod+ctrl+r" "join-equalize"
"$var.mod+shift+o" "join-fit"
"$var.mod+shift+left" "join-swap left"
"$var.mod+shift+right" "join-swap right"
"$var.mod+shift+up" "join-swap up"
"$var.mod+shift+down" "join-swap down"
```

| Action | What it does |
|---|---|
| `join` | Choose a window to join, or separate the focused pair |
| `join-swap [DIRECTION]` | Exchange the two; with a direction, only toward the other window |
| `join-rotate` | Side by side, or one above the other |
| `join-equalize` | Share the space equally |
| `join-fit` | Move and zoom the view to show the whole pair |

All but `join` only work while the focused window is in a join, so a key can do
something else the rest of the time. `Mod+Shift+Arrow` swaps toward the other
window and otherwise still moves focus to another monitor.

`resize-window-DIRECTION` moves the divider when the direction runs along the
pair, and otherwise changes the size of both.

## Configuration

```rune
join:
  gap 12
  vim-keys true
  restore-size false
end
```

| Setting | Accepts | Default | What it does |
|---|---|---|---|
| `gap` | 0 to 256 | `field.gap` | Space between the two windows |
| `restore-size` | `true`, `false` | `true` | Give windows back their own sizes when they separate |
| `hint-letters` | at least two different letters | `asdfghjklqwertyuiopzxcvbnm` | Letters that name windows, the best ones first |
| `hint-size` | 6 to 96 | `font.size` | Text size of the letters |
| `vim-keys` | `true`, `false` | `false` | `H`, `J`, `K` and `L` pick a side too, and name no windows |
| `drag-distance` | 4 to 400 | 28 | How far to drag to pick a side, in screen pixels |
| `dim` | 0.0 to 1.0 | 0.62 | How much windows that cannot be picked are dimmed |
| `outline-width` | 0 to 16 | 3 | Outline of the windows being joined |
| `outline-colour` | hex colour | focused border | Its colour |
| `handle-length` | 0 to 1000 | 48 | Length of the handle on the divider; `0` hides it |
| `handle-width` | 1 to 64 | 4 | Its width |
| `handle-colour` | hex colour | focused border | Its colour |
| `duration-ms` | 0 to 2000 | 220 | How long windows take to move into place |

With `animations.enabled false`, everything moves at once.
