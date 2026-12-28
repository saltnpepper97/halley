# Workspaces

Every monitor has its own workspaces, numbered from 1 to 10. They always exist:
nothing creates or deletes one, and you can [name](#names) them. Switching on one monitor leaves the
others alone.

Each workspace is its own [Field](field.md), with its own windows, position and
zoom. It comes back exactly as you left it.

## Keys

| Keybind | Action | What it does |
|---|---|---|
| `Super+1` … `Super+9`, `Super+0` | `workspace-1` … `workspace-10` | Show that workspace on the current monitor |
| `Super+Shift+1` … `Super+Shift+9`, `Super+Shift+0` | `move-to-workspace-1` … `move-to-workspace-10` | Send the focused window there |

Press the key of the workspace you are on to go back to the one before. `Super+3`
and then `Super+3` again is enough to look something up and return.
`back-and-forth false` turns that off. Bars and `halleyctl` never go back by
themselves.

Sending a window leaves you where you are. Its dialogs go with it, and it keeps
its place on the screen.

Switching waits its turn: nothing happens while the session is locked, during a
drag, or while choosing what to capture.

## Configuration

```rune
workspaces:
  count 10
  names []
  follow-moved-window false
  back-and-forth true
end
```

- `count` is how many workspaces each monitor has, from 1 to 10. Lowering it
  moves the windows on the ones that go away to the last one left.
- `names` are their [names](#names).
- `follow-moved-window true` takes you along when you send a window to another
  workspace.
- `back-and-forth` is whether the key of the workspace you are on goes back to the
  one before.

### Names

```rune
workspaces:
  count 5
  names ["web", "code", "chat"]
end
```

Names go to the workspaces in order from the first one. Here 4 and 5 keep their
numbers. Use `""` to skip one: `["web", "", "chat"]`.

A name is a label for a number. `Super+1` still shows the first workspace, and
the order never changes. Taskbars show the name, and so does
[Browse](browse.md). It also works in place of the number:

```rune
keybinds:
  "$var.mod+w" "workspace-web"
  "$var.mod+shift+w" "move-to-workspace-web"
end

rules:
  window-rule:
    app-id "discord"
    open-on-workspace "chat"
  end
end
```

Capitals do not matter there. A name can have spaces but cannot be a number, and
a monitor cannot have the same name twice. Changes apply as soon as you save the
config.

### One monitor

A `view.output` block can give a monitor its own number of workspaces, its own
names, or both. It can have only a name and one of these:

```rune
view:
  output:
    name "DP-2"
    workspaces 3
    workspace-names ["music", "chat"]
  end
end
```

What it leaves out comes from `workspaces:`. A key for a workspace that the
current monitor does not have says so and does nothing.

### Animation

The slide between workspaces has its own block:

```rune
animations:
  workspace:
    enabled true
    duration-ms 220
    curve "ease-out-cubic"
  end
end
```

A higher number comes in from the right and a lower one from the left. The
wallpaper and panels stay still. It accepts the same easing and spring settings
as the [other animations](animations.md).

## Where windows open

A new window opens on the workspace you are looking at. A dialog opens on its
parent's workspace. A [window rule](window-rules.md) can send an app to one:

```rune
rules:
  window-rule:
    app-id "discord"
    open-on-workspace 3
  end
end
```

Such a window opens there without taking you along. Combine it with
`open-on-output` to choose the monitor too. If the name is only on another
monitor, the window opens on the workspace you are looking at.

## What covers only the visible workspaces

[Alt+Tab](alt-tab.md), [zoom to fit](zoom-fit.md) and
directional focus see the workspaces that are showing, one on each monitor.

## Fullscreen and maximized windows

Switching away pauses a fullscreen game without taking it out of fullscreen,
and coming back resumes it. Any other fullscreen or maximized window also comes
back as it was. An app that asks to enter or leave fullscreen while its
workspace is hidden gets its wish when you return.

If two fullscreen windows end up on one workspace, one is shown and the other
is paused behind it.

## When an app wants attention

An app on a hidden workspace that asks for attention does not pull you there.
Its workspace is marked urgent for taskbars instead, and the window has the
[attention colour](decorations.md), both until you focus it.
Clicking the window in a taskbar does take you to it.

A window you cannot see gets a small icon in a corner of the monitor you are
using, beside the signs for [hidden pins](field.md#hiding-pins) and for windows
[behind the tiles](tiling.md#windows-behind-the-tiles). That goes for one
on another workspace, out of view, covered, or behind the tiles.

- **Left-click** it to go to the window.
- **Right-click** it to wave it away. It comes back only if the app asks again.
- **Rest the mouse on it** and it opens to show the window's title.

The first to ask comes first. A window and its dialogs share one icon.
There are none over a fullscreen window; they are there when you leave it.
Carried windows and hidden pins have signs of their own.

```rune
attention:
  enabled true
  max-icons 5
  gap 8
  hover-delay-ms 400
  title-length 40
  duration-ms 200
  motion "easing"
  curve "ease-out-cubic"
end
```

| Setting | Values | Default | What it does |
| --- | --- | --- | --- |
| `enabled` | true or false | true | Whether there are icons at all |
| `max-icons` | 1 to 20 | 5 | The most at once. A number says how many more there are |
| `gap` | 0 to 64 | 8 | Space between them |
| `hover-delay-ms` | 0 to 10000 | 400 | How long the mouse rests on one before it opens |
| `title-length` | 1 to 200 | 40 | The most letters of a title |
| `duration-ms`, `motion`, `curve` | as in [animations](animations.md) | 200, easing, ease-out-cubic | How they appear, move and open |

`field.pins.hidden-corner` sets the corner. From one on the right they line up
to the left. They are as large as the pin sign, so `field.pins.size` counts too.

## Plugging monitors in and out

You can do this at any time. When a monitor goes, its windows move to the
same-numbered workspaces of a remaining one, or to its last workspace if it has
fewer. When it returns they go back where they were, unless you moved them since.
A maximized window returns to its normal size when it changes monitor.

Disabling a monitor with a tool such as `wlr-randr` or `kanshi` does the same.

A monitor that comes gets its settings from its `view.output` block, and Halley
places all of them as if it had just started. Unplugging one leaves the others
where they are.

With the last monitor gone, everything waits as it was. If another one is plugged
in instead, the windows move there. If a display tool had turned the only
remaining monitor off, Halley turns it on again.

## Taskbars and scripts

Taskbars see and switch workspaces through
[`ext-workspace-v1`](ext-workspace-v1.md), which gives them each workspace's
name, order and a fixed id such as `DP-1:3`. In Waybar that is the
`ext/workspaces` module:

```json
"ext/workspaces": {
  "format": "{name}",
  "sort-by-coordinates": true,
  "on-click": "activate"
}
```

In Quickshell it is `WindowManager` in the `Quickshell.WindowManager` module.

From a terminal:

```sh
halleyctl workspace list [-o OUTPUT] [--json]
halleyctl workspace switch NUMBER|NAME [-o OUTPUT]
halleyctl workspace move NUMBER|NAME [SELECTOR] [-o OUTPUT]
```

`switch` acts on the current monitor unless you name one, and never takes focus
away from the monitor that has it. `move` takes the focused window unless a
[selector](window-control.md#selectors) names another. `halleyctl events
workspaces` prints every change, for [bars](scripting.md).
