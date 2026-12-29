# Carry

Pick windows up, go somewhere else, and put them down there. While you carry
them they sit in a drawer at one side of the monitor as small live pictures.
Use it to take something with you to another monitor, workspace or part of the
Field, or to clear some space for a moment.

Carried windows are only drawn smaller. Their apps keep running at their real
size and are not told anything.

## Picking up

- `Mod+C` picks up the focused window, if you add the binds [below](#keys).
- The low line button in Halley's own titlebars picks up that window. Apps that
  draw their own titlebar do not have it.

A window's dialogs come with it. Pinned windows stay where they are. Only you can
pick windows up: an app that asks to be minimized is still refused.

The drawer holds 12 windows. When it is full it shakes, and nothing is picked
up. A second column starts when the first is full, or a second row at the top and
bottom, and then thumbnails shrink to fit.

## Going somewhere

The drawer stays in place while you pan, zoom and switch workspaces. There is one
for all monitors, and it is on the one you are using: focus another monitor and
it goes there, open or hidden as you left it, unless a
[fullscreen window](#the-handle) is there. Alt+Tab, zoom to fit and Decay leave
carried windows alone.

## Putting down

With the mouse:

- **Click** a thumbnail to put the window down in the middle of what you see.
- **Drag** it out to put it exactly where you want. Let go over the drawer to
  keep carrying it.
- **Right-click** it to send it back to the workspace and place it came from. If
  it was maximized or fullscreen, it is again.

With the keyboard, open the drawer to select in it:

| Key | What it does |
|---|---|
| Arrows | Select another window |
| `Enter` | Put the selected window down here |
| `Ctrl+Enter` | Put everything down, spread out so every titlebar shows |
| `Backspace` | Send the selected window back where it came from |
| `Mod+Q` | Close the selected window |
| `Esc` | Go back to work and leave the drawer open |

If the drawer is hidden when you use `carry-drop` or `carry-scatter`, it opens
first so you see where the windows come from. It stays open for a moment in case
you want more out, then hides again. Pressing the key again while it is still
moving brings the windows out sooner.

A fullscreen or maximized window stays as it is, and what you put down lands on
top of it. Over a fullscreen one a hidden drawer does not open first, so the window
comes out at once.

## Closing

The thumbnail under the mouse, or selected with the keyboard, has a close button
in its top right corner. Your key for closing the focused window (`Mod+Q`) closes
the selected thumbnail instead while you select in the drawer. Resting the mouse
on one does not change what that key closes.

The window stays in the drawer until its app has closed it. If the app opens a
dialog first, such as to ask about unsaved changes, the thumbnail gets the
attention colour: put the window down to answer. Very small thumbnails have no
button.

## The handle

A thin line at the edge of every monitor shows that you are carrying something.
Click it, or pull it, to hide or open the drawer there. Hovering never opens it. With
nothing in the drawer there is no handle.

The drawer is open or hidden on all monitors alike, and stays that way until you change
it. Maximized windows make no difference.

A fullscreen window hides the drawer on its own monitor only, as it does with
[pinned windows](field.md#pinning). You can open it over the fullscreen window and hide
it again, which changes nothing on the other monitors. When you leave fullscreen, or
switch to another window there, the drawer is as open or hidden as on the others. Over a
fullscreen window the handle only shows when the mouse is near that edge.

While [Browse](browse.md) is open it shows your carried windows, and the drawer steps
aside.

The handle lights up when a carried window wants your attention, and its
thumbnail gets the [attention colour](decorations.md). With
`handle false` it only appears for that, for a few seconds.

## Launching something you are carrying

If you launch an app that is already in the drawer and it asks to be shown, the
drawer opens and the window comes out on the monitor you are using. This needs
the launcher to pass on an activation token, which shows that you asked for it.
Without one, only the handle lights up. An app that opens a new window instead
just opens one.

## Keys

These are the default keys. `carry-scatter` has none:

```rune
"$var.mod+c" "carry"
"$var.mod+shift+c" "carry-drop"
"$var.mod+ctrl+c" "carry-drawer"
```

| Action | What it does |
|---|---|
| `carry` | Pick up the focused window |
| `carry-drop` | Put down the window picked up last |
| `carry-drawer` | Open the drawer and select in it; press again to hide it |
| `carry-scatter` | Put everything down, spread out |

`halleyctl carry pick-up` and `put-down` do the same from a script; see
[Window control](window-control.md#tiling-browse-and-carry).

## Configuration

```rune
carry:
  side "right"
  max-windows 12
  handle true
end
```

| Setting | Accepts | Default | What it does |
|---|---|---|---|
| `side` | `"left"`, `"right"`, `"top"`, `"bottom"` | `"right"` | Where the drawer is |
| `max-windows` | 1 to 24 | 12 | Windows you can carry at once |
| `max-width` | 0.05 to 0.5 | 0.2 | Widest the drawer gets, as a share of the monitor; at the top and bottom, how high |
| `thumbnail-width` | 48 to 1024 | 260 | Largest width of a thumbnail |
| `gap` | 0 to 128 | 14 | Space around thumbnails |
| `radius` | 0 to 64 | 8 | Corner radius of thumbnails |
| `border-width` | 0 to 16 | 3 | Border of thumbnails |
| `border-colour` | hex colour | unfocused border | Its colour |
| `active-border-colour` | hex colour | focused border | Its colour under the mouse or selected |
| `close-button` | `true`, `false` | `true` | Whether the thumbnail in use has a close button |
| `close-button-size` | 12 to 64 | 22 | Its size |
| `close-button-hover-colour` | hex colour | error colour of [overlays](overlays.md) | Its colour under the mouse |
| `handle` | `true`, `false` | `true` | Whether the handle is shown |
| `handle-width` | 1 to 32 | 4 | Thickness of the handle |
| `handle-length` | 8 to 1024 | 72 | Length of the handle |
| `handle-colour` | hex colour | unfocused border | Colour of the handle |
| `handle-opacity` | 0.0 to 1.0 | 0.4 | How solid it is normally |
| `handle-active-opacity` | 0.0 to 1.0 | 0.95 | How solid it is near the mouse or wanting attention |
| `handle-reach` | 1 to 512 | 48 | How near the mouse has to be |
| `attention-seconds` | 1 to 600 | 6 | How long a handle that is off shows for attention |
| `duration-ms` | 0 to 2000 | 280 | How long windows take to move in, out and around |
| `open-duration-ms` | 0 to 2000 | 140 | How long the drawer takes to open and hide |
| `motion`, `curve`, `damping-ratio`, `stiffness` | | `ease-out-cubic` | How they move, as for [every animation](animations.md#your-own-curves) |
| `launch-pause-ms` | 0 to 5000 | 260 | How long a drawer that was hidden shows the windows leaving it before they come out |
| `linger-ms` | 0 to 30000 | 1500 | How long a drawer that opened by itself stays open after a window came out |
| `scatter-gap` | 0 to 256 | 10 | Extra space between windows put down together |

The drawer stays clear of bars and panels on its side. To put it on another side of
one monitor, set `carry-side` in its
`view.output` block. The block can have only a name and this:

```rune
view:
  output:
    name "DP-1"
    carry-side "bottom"
  end
end
```

`decorations.titlebars.show-carry-button false` hides the titlebar button. With
`animations.enabled false`, windows move at once.
