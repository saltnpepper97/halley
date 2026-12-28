# Overview

With a desktop shell that supports it, `Mod+O` shows an overview. Halley zooms out to
show every window, as [zoom to fit](zoom-fit.md) does, and shrinks the whole desktop
into a frame. The shell puts its cards in the space around it.

Without such a shell, or once it stops, `Mod+O` is zoom to fit and nothing else.

## In the overview

- Click a window to go to it.
- Click an empty part of the desktop or the space around it, press `Mod+O` again, or
  press Escape to go back.
- Switching [workspaces](workspaces.md) stays in the overview.
- It also opens over maximized, fullscreen and [tiled](tiling.md) windows, which stay as
  they are. The panels of a monitor show over a fullscreen window meanwhile.
- Windows cannot be moved in it, and the mouse does not reach them. Panels work as usual.
- Going to a window in another way, such as from a bar, closes it.

## Settings

```rune
overview:
  background-colour "#141416"
  radius 16
  every-monitor false
  min-scale 0.3
  duration-ms 300
  curve "ease-out-cubic"
end
```

| Setting | Values | Default | |
|---|---|---|---|
| `background-colour` | a colour | `"#141416"` | The space around the desktop |
| `radius` | 0 to 200 | 16 | How round its corners are |
| `every-monitor` | `true`, `false` | `false` | Shrink every monitor, not only the one in use. The others zoom to fit |
| `min-scale` | 0.1 to 1.0 | 0.3 | The smallest the desktop gets, however much room a shell asks for |
| `duration-ms` | 0 to 2000 | 300 | How long opening and closing takes |
| `curve` | see [Animations](animations.md) | `"ease-out-cubic"` | How it moves |

With `animations.enabled false` it opens and closes at once.

## For shells

Keep this running for as long as the shell does, and write the room its cards need to its
input, in logical pixels:

```sh
halleyctl overview frame
```

```json
{"margins":{"top":96,"right":408,"bottom":96,"left":408},"outputs":{"DP-2":{"left":300,"right":300}}}
```

`outputs` gives monitors margins of their own, and a side left out is 0. Each line replaces
the one before, also while the overview is open. The desktop keeps its proportions and sits
in the middle of what is left. If several shells ask, the newest counts, so a shell that
reloads can ask again before the old one has stopped. The overview closes about a second
after the last one is gone.

`halleyctl overview open`, `close` and `toggle` do what the key does.

`halleyctl events overview` says what each monitor does, first as it is and then with every
change:

```json
{"event":"overview-changed","sequence":3,"overview":{"output":"DP-1","state":"opening",
 "frame":{"x":408,"y":230,"width":1744,"height":981},"duration_ms":300,
 "curve":[0.3333333333333333,1.0,0.6666666666666666,1.0]}}
```

- `state` is `closed`, `opening`, `open` or `closing`.
- `frame` is where the desktop is going, or is once at rest, from the top left corner of the
  monitor. When closing or closed it is the whole monitor.
- `duration_ms` is how long it takes from when it set off, and 0 is at once. If it turns back
  or the margins change midway, another event has the new place and the time from there.
- `curve` has the control points as for `cubic-bezier` in CSS, or `null` if the settings use
  a spring.

The snapshot does not have this, and it is only sent when `overview` is asked for by name.
In the overview, `halleyctl events screen` has windows where they show in the frame.
Panels on the `top` and `overlay` layers keep their size and place. Those on `bottom` and
`background`, such as wallpapers, shrink with the desktop.
