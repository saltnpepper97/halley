# Animation configuration

`animations.enabled` is the master switch. Each animation also has its own
`enabled` field, so an individual effect can be disabled without changing the
others.

## Your own curves

Name a curve once under `animations.curves` and use it for any `curve`, also
those in `tiling:`, `browse:` and `carry:`:

```rune
animations:
  curves:
    bouncy [0.34, 1.56, 0.64, 1.0]
  end

  window-move:
    duration-ms 300
    curve "bouncy"
  end

  window-resize:
    curve [0.2, 0.8, 0.2, 1.0]
  end
end
```

The four numbers are the two control points `x1, y1, x2, y2`, the same as in CSS
and Hyprland, and [cubic-bezier.com](https://cubic-bezier.com) draws them. `x` is
time and stays from 0 to 1. A `y` above 1 goes past the end and comes back. The
names of built-in curves are taken.

Everything that takes a `curve` also takes `motion "spring"` with
`damping-ratio` and `stiffness`. A spring takes as long as it needs, so
`duration-ms` does not apply to it. [Decay](decay.md) has several parts that
belong together, so only its durations can be set.

## Moving and resizing

Ordinary CLI and keyboard window movement has an independent block. Fresh
bootstrap and both shipped examples include these settings. Existing configs
that omit the block get the same defaults in memory without rewriting the file:

```rune
animations:
  window-move:
    enabled true
    motion "easing"
    duration-ms 250
    curve "ease-out-cubic"
  end
end
```

The existing `halleyctl window move DIRECTION` commands use this automatically;
no animation flag is needed. `window move to X Y` uses it for exact placement.
Repeated commands retarget from the currently presented position; spring motion
also retains velocity. Motion lives in Field coordinates, so it follows camera
panning and zoom. Contents, shadows, decorations, popups and mouse hit regions
use the same moving presentation. Pointer move/resize takes over from the
current visible position and then tracks the pointer directly.

Use `motion "spring"` with `damping-ratio` and `stiffness` for a spring response,
just like fullscreen below. Disabling `animations.enabled`, disabling
`window-move.enabled`, or choosing an easing duration of zero makes new moves
immediate. Reloaded settings apply to subsequent moves. Fullscreen and maximize transitions keep their own animation settings.

Resizing a floating window with the keyboard uses `animations.window-resize`,
which takes the same settings and lasts 200 ms by default. The window starts
moving at once, and its app catches up on the way. Tiles use
[`tiling.duration-ms`](tiling.md#configuration) instead.

Interactive pointer resize has its own `animations.smooth-resize` block. It is
enabled by default with a 90 ms response duration: lower values track the
pointer more tightly, while higher values soften rapid changes. Halley advances
the filtered size on its interaction timer for both Wayland and XWayland and
stops at the currently presented size as soon as the button is released.

Fullscreen defaults to a critically damped spring:

```rune
animations:
  fullscreen:
    enabled true
    motion "spring"
    damping-ratio 1.0
    stiffness 800.0
  end
end
```

Spring motion accepts `damping-ratio` and `stiffness`. Lower damping ratios
allow overshoot and higher stiffness moves faster. Halley keeps the settling
threshold internal.

An animation can use duration-based easing instead:

```rune
animations:
  fullscreen:
    enabled true
    motion "easing"
    duration-ms 250
    curve "ease-out-cubic"
  end
end
```

Available curves are `linear`, `ease-in-out-cubic`, `ease-out-quad`,
`ease-out-cubic`, `ease-out-expo`, `settle` and `elastic`. The last two go past
the end before settling, `settle` only slightly. You can also use
[your own](#your-own-curves). `duration-ms` is always the complete timeline from the first
animated frame through the settled final frame. Curves redistribute progress
inside that time: ease-out curves cover more distance near the beginning,
`ease-in-out-cubic` accelerates and then decelerates symmetrically, and
`linear` advances at a constant rate.

Window opening separates visual style from motion:

- `type "rise"`, the default, brings the window up slightly into its place while
  it fades in. It starts at `scale` of its size, 0.96 by default, and `distance`
  screen pixels lower, 14 by default.
- `type "unfold"` opens the window from a line across its middle. Its contents
  stay in place and are never stretched.
- `type "center-out"` scales the window outward from its final center.
- `type "fade"` keeps the final geometry and animates opacity.
- `type "launch"` moves from a meaningful origin to the final geometry along
  a restrained arc. It starts at 80% scale and low opacity, briefly reaches
  102%, then settles at full size.

The launch origin is the activating launcher's visual center when the client
uses `xdg-activation`. Otherwise Halley uses the cursor on the target output,
the focused window center, then the output center. Travel is capped so a new
window cannot fly across an entire display. A 220 ms `ease-out-cubic` motion is
the recommended starting point:

```rune
animations:
  window-open:
    enabled true
    type "launch"
    duration-ms 220
    curve "ease-out-cubic"
  end
end
```

Every type can use any easing curve through `duration-ms` and `curve`, or
select `motion "spring"` and use the same spring fields. Changing the type
never selects a different curve or duration implicitly. Launch applies the
selected curve once to spatial travel; its opacity and 80% -> 102% -> 100%
scale choreography remain anchored to elapsed time so they finish exactly at
`duration-ms`.

Once a client actually unmaps, window closing freezes its last visible frame,
removes the real window from input, then animates the inert snapshot. A close
request alone does not freeze the client because applications may show and
cancel their own confirmation first:

```rune
animations:
  window-close:
    enabled true
    type "sink"
    duration-ms 140
    curve "ease-out-cubic"
  end
end
```

`type "sink"`, the default, is `rise` backward, with a `scale` and `distance` of
its own. `type "fold"` closes the window into a line, like `unfold` backward.
`type "shrink"` collapses the snapshot into its center without fading.
`type "fade"` keeps the final geometry and fades to transparent.
`type "retract"` is the close counterpart to `launch`: it follows the launch
arc backward, returns from 100% through the same 102%/80% scale choreography,
and reduces opacity toward the launch state. Halley remembers the window's
actual launch origin for its lifetime; if none was recorded, retract uses the
same cursor, focused-window, then output-center fallback chain as launch.
Travel remains capped at 320 pixels.

The intended open/close pairs are `rise`/`sink`, `unfold`/`fold`,
`center-out`/`shrink`, `fade`/`fade`, and `launch`/`retract`. Closing snapshots preserve the window's current opening opacity and
track camera motion while they finish. Layer-shell surfaces and X11
override-redirect popups are not window-close animation targets.

An optional `custom-shader` path on `window-open` or `window-close` replaces
the type's scale and fade with a user fragment shader. Launch and retract
still travel. This is an advanced feature; see `docs/window-shaders.md`.

Maximizing during a fullscreen exit takes over at the current animated window
rectangle and retains the original windowed restore placement.

Field maximize uses the same motion controls and live texture crossfade as
fullscreen. Its default remains the original 240 ms ease-in-out cubic motion:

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

Set `motion "spring"` to use `damping-ratio` and `stiffness`, exactly as for
fullscreen. Reversing a transition keeps the current visual position and
velocity instead of restarting it.

`animations.enabled` and `animations.maximize.enabled` both gate the motion.
Disabling it keeps the maximize state and camera ownership but applies the
endpoints immediately. A zero easing duration also snaps directly to the
endpoint.

Switching [workspaces](workspaces.md) slides the old one out and the new one in.
`animations.workspace` accepts the same easing and spring settings; turning it
off makes the switch immediate:

```rune
animations:
  workspace:
    enabled true
    duration-ms 220
    curve "ease-out-cubic"
  end
end
```

Pinned windows fade when they are hidden and when they come back, and slide
`distance` pixels, 0 to 2000, towards the nearest edge of the monitor:

```rune
animations:
  pins:
    enabled true
    duration-ms 180
    curve "ease-out-cubic"
    distance 60
  end
end
```

Halley's own notices and cards fade in and out over
`animations.overlay.duration-ms`. The Alt+Tab rail has a time for opening, for
moving to the next window and for closing, and one `curve` or spring for all
three. All times take 0 to 2000 milliseconds, and
turning a block off, like a time of zero, makes the change immediate:

```rune
animations:
  overlay:
    enabled true
    duration-ms 180
  end

  alt-tab:
    enabled true
    open-duration-ms 140
    step-duration-ms 130
    close-duration-ms 120
  end
end
```
