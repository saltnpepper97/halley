# Browse

See every window that is out of sight, then bring some to where you are or go to
one. Bringing does not move your view, and when you are done with the window, one
key sends it back where it was.

[Carry](carry.md) is for taking windows with you. Browse is for finding them and
having them come to you.

## Choosing

`Mod+B` dims the monitor and shows the
windows you cannot see from here as live pictures:

- windows out of view or covered by others, even the focused one if you panned or
  zoomed away from it
- windows on other workspaces, with the workspace's number
- windows on other monitors, with the monitor's name
- windows you are [carrying](carry.md), in the drawer, which opens while you browse

Each one flies in from where it is. The one you used last comes first and is
already selected, so `Mod+B`, `Enter` brings it straight here.

Carried windows are chosen in the drawer itself: the arrows and `Tab` go on into
it, and clicking, marking and searching work there too. The ones the search does
not match fade. Only what you bring leaves the drawer, and afterwards it is as
open or hidden as before.

| Key | What it does |
|---|---|
| Letters | Show only windows with that in their title or app name |
| Arrows, `Tab` | Select another window |
| `Enter` | Bring the selected window, or all marked ones |
| `Space` | Mark or unmark the selected window, to bring several together |
| `Shift+Enter` | Go to the window instead, if only one is chosen |
| `Esc` | Leave everything as it was |

Marking is only for several windows: with one, `Enter` or a click is enough. The
bar at the bottom counts the marked ones and shows the keys that do something
right now.

The search is edited like any other text field. Holding a key repeats it, at
`input.repeat-delay` and `input.repeat-rate`.

| Key | What it does |
|---|---|
| `Backspace`, `Delete` | Delete a letter; with `Ctrl`, a word |
| `Ctrl+A` | Select all of it |
| `Home`, `End` | Go to the beginning or the end; with `Shift`, selecting |
| `Ctrl+Left`, `Ctrl+Right` | Go a word back or on; with `Shift`, selecting |
| `Shift+Left`, `Shift+Right` | Select a letter |
| `Ctrl+U` | Delete everything before the caret |

The search at the top grows a little while you type and counts what is left. What
matches stands out in the titles, and an app's name is added when it is the name
that matches. When nothing does, a card in the middle says so.

Since `Space` marks, type words without spaces: `newtab` finds "New Tab".

With the mouse, click a window to bring it along with any marked ones,
right-click to mark it, and click beside the pictures to bring nothing. In a game
that hides and holds the mouse, the cursor shows while you browse, and the game
has it back where it was if you leave without choosing.

## Landing

A window lands beside the one you are using if there is room, or else near the
middle. Its dialogs come with it. A window that was maximized or fullscreen
comes as an ordinary one.

If you are using a fullscreen or maximized window, it stays that way, and what
you bring lands on top of it.

[Pinned](field.md#pinning) windows belong to their monitor, so choosing one goes
to it instead. A pinned window marked with others is left where it is. Ones that
are hidden are listed too, and going to one shows them.

## Sending back

`Mod+Shift+B` sends the focused window back to the exact workspace and place it
came from. If it was maximized or fullscreen, it is again. If the focused window
was not brought, the one you brought last goes back. If there is none, nothing
happens.

A brought window is an ordinary window and stays as long as you like. It forgets
where it came from when you:

- move it well away from where it landed, by default more than half its own width
  or height
- send it to another workspace or monitor
- carry it

Resizing it, using it or moving it a little does not count, and neither does
taking a [tile](tiling.md).

## Keys

These are the default keys:

```rune
"$var.mod+b" "browse"
"$var.mod+shift+b" "bring-back"
```

| Action | What it does |
|---|---|
| `browse` | Browse windows out of sight; press again to leave |
| `bring-back` | Send a brought window back |

`halleyctl browse bring app:firefox` brings a window without opening the mosaic; see
[Window control](window-control.md#tiling-browse-and-carry).

## Configuration

```rune
browse:
  gap 28
  max-height 0.42
  forget-distance 0.5
end
```

| Setting | Accepts | Default | What it does |
|---|---|---|---|
| `gap` | 0 to 256 | 28 | Space between pictures |
| `margin` | 0.0 to 0.4 | 0.06 | Share of the monitor left free on every side |
| `max-height` | 0.05 to 1.0 | 0.42 | Most of the monitor's height one picture may take |
| `radius` | 0 to 64 | 10 | Corner radius of pictures |
| `border-width` | 0 to 16 | 3 | Border of pictures |
| `border-colour` | hex colour | unfocused border | Its colour |
| `active-border-colour` | hex colour | focused border | Its colour when selected |
| `marked-border-colour` | hex colour | focused border | Its colour when marked |
| `titles` | `true`, `false` | `true` | Show titles under pictures |
| `hints` | `true`, `false` | `true` | Show the keys at the bottom |
| `in-view` | 0.0 to 1.0 | 0.35 | A window is left out when at least this share of it already shows |
| `landing-gap` | 0 to 512 | 16 | Space between a brought window and the one beside it |
| `forget-distance` | 0.0 to 100.0 | 0.5 | How far a brought window can be moved before it forgets where it came from, as a share of its own size |
| `search-width` | 120 to 4000 | 460 | Width of the search; a long search makes it wider |
| `search-text-size` | 6 to 96 | a quarter over `font.size` | Size of its text |
| `search-grow` | 1.0 to 1.5 | 1.06 | How large it gets while you type; `1.0` keeps it still |
| `search-grow-ms` | 0 to 10000 | 500 | How long it stays that large after the last letter |
| `highlight-colour` | hex colour | palette accent | What matches in titles |
| `unmatched-opacity` | 0.0 to 1.0 | 0.25 | How solid carried windows stay in the drawer when the search does not match them |
| `duration-ms` | 0 to 2000 | 260 | How long windows take to move |
| `motion`, `curve`, `damping-ratio`, `stiffness` | | `ease-out-cubic` | How they move, as for [every animation](animations.md#your-own-curves) |

The search and the cards take their colours from [`overlays`](overlays.md), so they
follow its light or dark background. The dimming behind the pictures is
`overlays.backdrop`. With
`animations.enabled false`, everything moves at once.
