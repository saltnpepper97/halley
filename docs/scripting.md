# Scripts and bars

`halleyctl` is how scripts, bars and launchers talk to Halley. Its commands
answer in JSON with `--json`, and `halleyctl events` prints changes as they
happen.

Bars that speak the usual Wayland protocols, such as Waybar and Quickshell, get
workspaces and windows from those and need none of this.

## Asking once

```sh
halleyctl window list --json
halleyctl window info focused --json
halleyctl workspace list --json
```

[Window control](window-control.md) has the commands for windows and
[Workspaces](workspaces.md) those for workspaces.

## Doing something

Whatever a key does, `halleyctl` does too, so a script can set up a desk:

```sh
halleyctl workspace switch 2
halleyctl browse bring app:firefox
halleyctl tiling on
```

A command that asks for what is already so succeeds. One that could do nothing
says why and ends with an error.

## Following changes

```sh
halleyctl events workspaces windows
```

This prints one JSON object a line until Halley stops. `event` says what each one
is. The first is a `snapshot` with `outputs`, `windows`, `workspaces` and
`config_path`, whatever topics you chose, so there is nothing to ask for first.

| Topic | Events |
|---|---|
| `workspaces` | `workspaces-changed`, with every workspace |
| `windows` | `window-added`, `window-changed` with the whole window, `window-removed` with its `id` |
| `outputs` | `output-added`, `output-changed`, `output-removed` with its `name` |
| `config` | `config-reloaded`, with whether it was `accepted` |
| `geometry` | `window-geometry-changed`, with every step of a move |

Without a topic you get all of them except `geometry`. `sequence` goes up by one
with every event.

For example, the workspace a monitor shows:

```sh
halleyctl events workspaces | jq --unbuffered -r \
  '.workspaces[] | select(.showing) | "\(.output) \(.name // .number)"'
```

Read the lines as they come. Halley drops a reader that falls too far behind, and
the command then ends with an error. Start it again for a new snapshot.

## Screenshots

```sh
halleyctl capture screen -o DP-1
halleyctl capture window 123
halleyctl capture region -o DP-1 --rect 100 50 800 600
```

These capture at once, without asking, and print the path once the file is
written. Window IDs come from `halleyctl window list --json`. A rectangle is in
logical pixels from the monitor's top left corner and has to fit on it. On a
scaled monitor the image has more pixels: 100 by 80 at 150% is 150 by 120.

Without a monitor, a window or a rectangle, Halley lets you choose. `--silent`
leaves out the notice that the image was saved.
