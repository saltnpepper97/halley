# Scripts and bars

`halleyctl` is how scripts, bars and launchers talk to Halley. Its commands
answer in JSON with `--json`, and `halleyctl events` prints changes as they
happen.

Bars that speak the usual Wayland protocols, such as Waybar and Quickshell, get
workspaces and windows from those and need none of this.

## Shell completions

If your package of Halley installs the completions, they work already. In Bash
that needs the `bash-completion` package.

Otherwise, run `halleyctl completions bash`, `halleyctl completions zsh` or
`halleyctl completions fish` to print a script for your shell. The scripts
complete commands, options and fixed choices such as directions and event
topics. They work without a running Halley session. Supply your own window
IDs, workspace names and monitor names.

### Bash

For this session, run:

```bash
source <(halleyctl completions bash)
```

For future sessions, add that line to `~/.bashrc`. If you use bash-completion,
you can instead save the script where it will load on demand:

```bash
dir="${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions"
mkdir -p "$dir"
halleyctl completions bash > "$dir/halleyctl"
```

### Zsh

Save the script as an autoloadable completion function:

```zsh
mkdir -p ~/.zfunc
halleyctl completions zsh > ~/.zfunc/_halleyctl
```

In `~/.zshrc`, put the directory on `fpath` before initializing completion.
If your shell already calls `compinit`, add only the first line before it.

```zsh
fpath=(~/.zfunc $fpath)
autoload -Uz compinit
compinit
```

For the current session, after `compinit`, run
`source <(halleyctl completions zsh)`.

### Fish

Fish loads the saved script automatically:

```fish
mkdir -p "$__fish_config_dir/completions"
halleyctl completions fish > "$__fish_config_dir/completions/halleyctl.fish"
```

For this session alone, run `halleyctl completions fish | source`.

After upgrading Halley, regenerate any saved script and open a new shell.
Try typing `halleyctl capture region --r` and pressing Tab to complete
`--rect`.

## Asking once

```sh
halleyctl window list --json
halleyctl window info focused --json
halleyctl outputs --json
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

### The monitor in use

`halleyctl outputs --json` says with `focused` which monitor is in use. New windows
open there. A bar can follow it: when another one is used, both send an
`output-changed`.

```sh
halleyctl events outputs | jq --unbuffered -r \
  '(.outputs // [.output])[]? | select(.focused) | .name'
```

### Windows by last use

`last_focus` of a window grows with every window you use, so sorting by it gives the
order of Alt+Tab. It is only for comparing, and `null` for a window that never had
the focus.

```sh
halleyctl window list --json | jq -r \
  '[.[].windows[]] | sort_by(.last_focus // 0) | reverse[] | .title'
```

## Following changes

```sh
halleyctl events workspaces windows
```

This prints one JSON object a line until Halley stops. `event` says what each one
is. The first is a `snapshot` with `outputs`, `windows`, `workspaces`, `screens`
and `config_path`, whatever topics you chose, so there is nothing to ask for first.

| Topic | Events |
|---|---|
| `workspaces` | `workspaces-changed`, with every workspace |
| `windows` | `window-added`, `window-changed` with the whole window, `window-removed` with its `id` |
| `outputs` | `output-added`, `output-changed`, `output-removed` with its `name` |
| `config` | `config-reloaded`, with whether it was `accepted` |
| `geometry` | `window-geometry-changed`, with every step of a move |
| `screen` | `screen-changed`, with what one monitor shows, at every step |
| `overview` | `overview-changed`, with where the desktop of a monitor goes in the [overview](overview.md) |

Without a topic you get all of them except `geometry`, `screen` and `overview`. `sequence` goes up by one
with every event.

For example, the workspace a monitor shows:

```sh
halleyctl events workspaces | jq --unbuffered -r \
  '.workspaces[] | select(.showing) | "\(.output) \(.name // .number)"'
```

Read the lines as they come. Halley drops a reader that falls too far behind, and
the command then ends with an error. Start it again for a new snapshot.

### What is on screen

`halleyctl events screen` follows what each monitor shows, for bars and shells
that make room for windows or draw next to them. Each event is about one monitor
and has everything on it, so a pan is one event a frame, however many windows
move:

```json
{"event":"screen-changed","sequence":1,"screen":{
  "output":"DP-1","workspace":1,
  "view":{"x":-640.0,"y":-360.0,"width":2560.0,"height":1440.0,"zoom":0.5},
  "windows":[{"id":7,"x":320,"y":180,"width":640,"height":360}]}}
```

- `windows` are those with any part on the monitor, from the bottom one to the top
  one. `x` and `y` are the top left corner from that of the monitor, in logical
  pixels, and titlebars and borders are included. Pinned, maximized and
  fullscreen windows are where you see them, whatever the view is.
- `view` is the part of the Field the monitor shows, and `zoom` is 1 when it is
  not zoomed out. A place in the Field is on screen at `(place - view) * zoom`.

Windows on other workspaces, carried ones, and those behind the tiles are left
out. [Decay](decay.md) does not show here, since it changes no window's place.
`halleyctl window list --json` has the same rectangle as `screen`, or `null`.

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
