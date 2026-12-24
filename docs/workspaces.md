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
end
```

- `count` is how many workspaces each monitor has, from 1 to 10. Lowering it
  moves the windows on the ones that go away to the last one left.
- `names` are their [names](#names).
- `follow-moved-window true` takes you along when you send a window to another
  workspace.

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

[Alt+Tab](alt-tab.md), [zoom to fit](zoom-fit.md),
directional focus and Trail see the workspaces that are showing, one on each
monitor. Trail remembers windows on the others and offers them again once their
workspace shows.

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

## When a monitor is disabled

Disabling a monitor moves its windows to the same-numbered workspaces of a
remaining one, or to its last one if it has fewer. They go back when it returns, except any you moved elsewhere in
the meantime. A maximized window returns to its normal size when it changes
monitor.

This happens when a display tool such as `wlr-randr` or `kanshi` turns an
output off. Halley does not yet detect a cable being pulled from a running
session.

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
[selector](window-control.md#selectors) names another. Programs can use the same
operations, and subscribe to changes, through [`halley-api`](api.md).
