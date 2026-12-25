# Decay

Decay quietens the windows you are not using while you type in one. They shrink
into cards that show their app icon, and the window you are working in stays as
it is.

It only changes how windows look. Nothing moves, resizes, closes, pauses or
changes order, and apps are not told about it.

It is off unless you turn it on:

```rune
decay:
  enabled true
end
```

## When it happens

The wait starts with the first key you type after last using the mouse. After 45
seconds, if you typed at least four keys in that time, the other windows decay.
You don't have to keep typing: they also decay while you wait for a command or
an answer to finish.

A quick search does not trigger it, because using the mouse starts the wait
again. Reading for a long time does not count either, because the wait only
starts once you type.

Key bindings, modifier keys, held keys and typing into a launcher or panel do not
count.

Two windows stay as they are: the one you are in and the one you used before it.
Everything else visible on that monitor decays. Other monitors are left alone.

- A window and its dialogs count as one.
- Pinned windows stay, without taking the place of another window.
- Fullscreen windows stay, and nothing decays while you are in a fullscreen or
  maximized window.
- Nothing decays on a [tiled](tiling.md) workspace.
- With two windows or fewer, nothing changes.

## Bringing windows back

Move the mouse, click, scroll, touch the screen, or focus something else. Moving
or resizing the focused window, switching workspace or monitor, and moving around
the Field do it too. The windows come back at once, even halfway through decaying.

Clicking a card focuses that window. The click is not passed on to the app,
because you could not see what was under it.

## Configuration

```rune
decay:
  enabled true
  delay-seconds 45
  min-keys 4
  keep-windows 2
  focused-scale 1.0
  decayed-scale 0.62
  duration-ms 1500
  restore-duration-ms 205
  bounce true
  bounce-duration-ms 264
  background-colour "#14161a"
  background-opacity 0.88
  icon-size 64
end
```

| Setting | Accepts | What it does |
|---|---|---|
| `enabled` | `true`, `false` | Turns Decay on or off |
| `delay-seconds` | 1 to 86400 | How long to wait; `300` is five minutes |
| `min-keys` | 1 to 1000 | Keys to type during the wait |
| `keep-windows` | 1 to 20 | Windows left alone, counting the focused one |
| `focused-scale` | 1.0 to 1.08 | Size of the focused window; above `1.0` it grows |
| `decayed-scale` | 0.2 to 1.0 | Size of the cards |
| `duration-ms` | 0 to 10000 | How long windows take to decay |
| `restore-duration-ms` | 0 to 2000 | How long they take to come back |
| `bounce` | `true`, `false` | Whether they overshoot slightly as they come back |
| `bounce-duration-ms` | 0 to 2000 | How long coming back takes with the bounce |
| `background-colour` | hex colour | The card behind the icon |
| `background-opacity` | 0.0 to 1.0 | How solid the card is |
| `icon-size` | 16 to 256 | Icon size in logical pixels at 100% zoom |

With `focused-scale` above `1.0`, the focused window only grows into free space.
It never goes past the edge of the monitor or under a panel.

The `decay-bounce-toggle` action turns the bounce on or off until the
configuration is next loaded. It has no default key:

```rune
"$var.mod+ctrl+b" "decay-bounce-toggle"
```

With `animations.enabled false`, windows decay and come back without animating.
