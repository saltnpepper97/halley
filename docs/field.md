# Field behavior and maximize

The Field is where the normal Halley workflow happens: launch freely, position
windows so they overlap naturally, and retrieve them spatially — one step with
directional focus, recently with `Alt+Tab`, and all at once with zoom to fit.
[Keybind triggers and actions](keybinds.md) owns the action reference and the README opens with the
same loop; this document owns the shared spatial policy.

Each monitor has numbered [workspaces](workspaces.md), and each workspace is a
separate Field with its own windows, position and zoom.

The `field:` section owns the shared spatial policy for the maximize
inset, camera zoom, close succession, and Halley's field-maximized state:

```rune
field:
  gap 20.0
  move-step 80
  resize-step 80
  min-window-width 96
  min-window-height 72
  close-restore-focus true
  close-restore-pan "if-offscreen"

  edge-pan:
    enabled true
    delay-ms 150
    speed 1400.0
    ramp-ms 500
  end

  key-move:
    follow true
    glide true
    delay-ms 200
    speed 1400.0
    ramp-ms 120
  end

  zoom-fit:
    margin 48.0
    min 0.1
  end

  pins:
    corner "top-right"
    colour "#e8773a"
    background-colour "auto"
    size 1.0
    hidden-corner "bottom-left"
    hidden-margin 12
  end

  zoom:
    enabled true
    step 1.10
    min 0.35
    smooth-rate 12.5
  end
end
```

`gap` is measured in logical output pixels. It is the inset between a
field-maximized window border and the usable monitor work area. Windows on the
Field can overlap each other freely.

`move-step` and `resize-step` are how far one `window-move` or
`resize-window-DIRECTION` goes, in Field units from 1 to 2000. A distance given to
`window-move` or `halleyctl window move` replaces `move-step`. `min-window-width` and
`min-window-height` are the smallest size Halley asks a window to take when you
resize it, by mouse or keyboard; an app may stay larger.

`edge-pan` scrolls the Field while you drag a window against the edge of a
monitor. The window has to press there for `delay-ms` first, and `speed` is in
screen pixels per second. It takes `ramp-ms` to get that fast. `enabled false`
keeps the view still.

`key-move` is for moving a window with the keyboard. A press goes one
`move-step`. Once you have held the key for `delay-ms`, the window glides at
`speed` until you let go, and `ramp-ms` is how long it takes to get going and to
stop. With `glide false`, holding the key repeats the step instead. When the
window reaches the edge of the monitor, the view goes along with it, unless
`follow` is `false`. Where the view cannot move, such as on a tiled workspace, a
gliding window stops at the edge.

`zoom-fit` belongs to [zoom to fit](zoom-fit.md).

## Pinning

`Mod+P` (`toggle-focused-pin`) pins the focused window to its monitor, with its
dialogs, and pressing it again lets it go. A pinned window stays where it is on
the screen while you pan, zoom and switch workspaces, above every other window,
also a maximized one. You can still move and resize it, maximize
it or make it fullscreen. It never decays and is never a tile.

It belongs to one monitor. Sending it to another works as for any window, and
if that monitor goes away the window comes along to one that is left. Unpinned,
it is an ordinary window on the workspace that is showing, in the same place on
the screen. Pins last until you log out. `halleyctl window list` and `window info`
report them, with their place on the monitor as the position.

### Hiding pins

`Mod+Shift+P` (`toggle-pins-hidden`) hides the pinned windows of the monitor you
are on, and shows them again. While they are hidden, a small sign in a corner
says how many there are. Clicking it shows them, and so does focusing one of
them, from a taskbar or [Browse](browse.md), which still lists them. There is
no sign when nothing is hidden. How they fade away and come back is set in
[`animations.pins`](animations.md).

A fullscreen window hides the pins by itself, without a sign. `Mod+Shift+P`
shows them above it and hides them again. When you leave fullscreen, they are
shown or hidden as they were before.

`hidden-corner` is where the sign goes: `top-left`, `top-right`, `bottom-left`
or `bottom-right`. `hidden-margin` is its distance from the edges, 0 to 512, clear
of panels. The icons for windows that [want attention](workspaces.md#when-an-app-wants-attention)
stand beside it.

### The badge

The badge uses the original Halley pin artwork. `corner` accepts `top-left`
or `top-right`; `colour` and `background-colour` accept `auto`, `light`,
`dark`, or a hex colour; and `size` is clamped from 0.5 through 3.0. The
colours and the size count for the sign too. A
server-decorated window moves the badge into its titlebar opposite the window
controls, reserving that space from the title and app icon. Fullscreen hides
the window badge with the rest of the compositor chrome.

Camera zoom is always smooth and never magnifies beyond native scale 1.0.
`min` is clamped from 0.05 through 1.0, `step` from 1.001 through 8.0, and
`smooth-rate` from 0.1 through 120.0. `field.zoom.max`, `smooth`, `filter`, and `sharpen` are deliberately
unsupported and produce a configuration verification error.
The transient live-scale display is configured separately under
[`overlays.zoom-indicator`](overlays.md#zoom-indicator).

Field panning uses elapsed-time easing, so its settling speed and gesture-fling
distance stay consistent across output refresh rates. `field.zoom.smooth-rate`
also controls pan follow speed; `input.gestures.pan-decay-rate` controls gesture
momentum friction. Window contents and compositor decorations share a rounded
camera translation, keeping their placement stable as motion slows while
preserving sharp pixels at rest. Existing configurations need no new settings.

## Field maximize

The default `$var.mod+m` binding runs `maximize-focused`. The older name
`toggle-maximize` selects the same action. Pressing the action again reverses it.

Field maximize is separate from fullscreen:

- it fills the layer-shell non-exclusive work area, inset by `field.gap`, so
  panels remain visible;
- it preserves the target's stack slot and every bystander's stack slot;
- other windows remain visible in front or behind according to that
  existing order;
- it keeps the output camera center fixed, eases its scale to native 1.0, and
  locks pan and zoom only on that monitor until exit;
- it sets the client's Wayland/X11 maximized state, so decoration buttons and
  titlebar double-clicks remain synchronized with the compositor;
- its presentation transform is shared by rendering, hit testing, popups,
  screenshots, and screencasts. xdg-popup constraints use that inverse, not
  the parked field camera, so menus stay on the pointer.

Each output has an independent maximize session. Maximizing a different window
on the same output retargets without restoring and reapplying the camera.
Mod+left drag ends field maximize and continues with the same cursor-relative
grab point. Resize is blocked while maximized. Closing,
unmapping, or entering fullscreen ends field maximize cleanly.
Alt+Tab preserves maximize when its selected target already fits onscreen and
exits it only for a reveal that needs panning; see the canonical
[Alt+Tab visibility policy](alt-tab.md#alttab-visibility-and-presentation-policy).

The transition crossfades the outgoing and incoming window textures, using
the same configurable spring/easing controls as fullscreen. Its default keeps
the original ease-in-out cubic feel:

```rune
animations:
  maximize:
    enabled true
    motion "easing"
    duration-ms 240
    curve "ease-in-out-cubic"
  end
end
```

For spring motion, set `motion "spring"` with `damping-ratio` and `stiffness`.
See [Animations](animations.md) for every curve and motion knob.

## Focus after close

When `close-restore-focus` is true, closing a dialog first returns keyboard
focus to its nearest surviving, focusable parent. This includes native, portal,
and X11 dialogs; unavailable parents are skipped. If no eligible
parent survives, Halley selects the most recently focused surviving window on
the same output, then falls back to the global MRU window. Closing a background
window leaves the current focus alone. When `close-restore-focus` is false, closing the focused
window clears focus instead of selecting a successor.

`close-restore-pan` controls the camera when a successor is focused:

- `"never"` changes focus without moving the camera.
- `"if-offscreen"` is the default. A fully offscreen successor is moved into
  view by the minimum required pan; a partly clipped window does not move.
- `"always"` centers the successor.

Closing a field-maximized target
first restores its exact pre-maximize camera, then applies the successor
policy. Closing a window stacked above a maximized window leaves that
maximize session intact.
