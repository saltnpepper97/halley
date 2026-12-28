pub const HELP: &str = "\
Usage: halleyctl <command>

Commands:
  outputs        List connected monitors, with their modes and positions [--json]
  reload         Reload the selected configuration immediately
  basics         Show Halley's one-time basics card again
  capture        Capture a screen, window, or region
  dpms           Control tty output power state
  window         List, inspect, focus, move, resize, pin or close windows
  workspace      List or switch workspaces, or move a window to one
  tiling         Tile the windows you see, and change the tiles
  browse         Browse windows out of sight, bring one here or send it back
  carry          Pick up windows and put them down somewhere else
  pins           Show or hide the pinned windows
  zoom           Zoom the selected Field: in|out|reset|fit
  overview       See every window at once: open|close|toggle|frame
  pan            Pan the selected Field: left|right|up|down
  monitor        Focus a monitor or transfer the selected Field window
  events         Print changes as they happen, one JSON object a line
  portal         Inspect the desktop portal backend
  config         Edit or verify the selected configuration
  completions    Print a shell completion script for bash, zsh or fish
  quit           Open Halley's exit confirmation

Retrieval in the compositor:
  Mod+Arrow      nearby spatial navigation
  Alt+Tab        recent-work navigation
  Mod+O          zoom out to see everything

Options:
  -h, --help     Print this message
  -V, --version  Print the halleyctl version
";

pub const BASICS_HELP: &str = "\
Usage:
  halleyctl basics

Shows Halley's basics card again on the selected monitor. The card is offered
automatically once to a freshly generated configuration's first native session;
the card is dismissed with Enter, Escape, or a click.
";

pub const CAPTURE_HELP: &str = "\
Usage:
  halleyctl capture menu [-o OUTPUT] [--silent]
  halleyctl capture region [-o OUTPUT] [--rect X Y WIDTH HEIGHT] [--silent]
  halleyctl capture screen [-o OUTPUT] [--silent]
  halleyctl capture window WINDOW_ID [--silent]

Modes:
  menu    Open all capture choices.
  screen  Capture OUTPUT immediately with -o; otherwise choose a screen.
  window  Capture WINDOW_ID immediately. Find IDs with: halleyctl window list
  region  Capture immediately with --rect; otherwise select a region.
          With -o, selection stays on that display.

--rect requires -o and uses logical pixels from the display's top-left.
X/Y must be nonnegative, WIDTH/HEIGHT positive, and the rectangle must fit.

Saved captures show a preview notification; --silent suppresses it.
The command waits until the capture is saved or cancelled.
";

pub const CONFIG_HELP: &str = "\
Usage:
  halleyctl config edit
  halleyctl config edit -c PATH
  halleyctl config edit --config PATH
  halleyctl config verify
  halleyctl config verify -c PATH
  halleyctl config verify --config PATH

`edit` uses $VISUAL, then $EDITOR, and falls back to vi.
";

pub const WINDOW_HELP: &str = "\
Usage:
  halleyctl window list [-o OUTPUT] [--json]
  halleyctl window info [SELECTOR] [-o OUTPUT] [--json]
  halleyctl window focus [SELECTOR] [-o OUTPUT]
  halleyctl window move left|right|up|down [SELECTOR] [-o OUTPUT] [--distance UNITS]
  halleyctl window move to X Y [SELECTOR] [-o OUTPUT]
  halleyctl window close [SELECTOR] [-o OUTPUT]
  halleyctl window focus left|right|up|down
  halleyctl window resize left|right|up|down [SELECTOR] [-o OUTPUT]
  halleyctl window fullscreen|maximize|pin [on|off|toggle] [SELECTOR] [-o OUTPUT]

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID

Movement:
  Without --distance: move 80 Field units.
  With --distance: move UNITS along the axis.
  UNITS must be a whole number in 1..=2147483647; --distance=UNITS also works.
  Field units are logical coordinates at native zoom, not physical pixels.
  to X Y: exact Field placement.
  X/Y are the client top-left. Negative values work.
  Windows may overlap each other; pinned ones move on their monitor.
  Window movement uses animations.window-move; no animation flag is needed.
  Fullscreen, maximized, or currently grabbed windows cannot move.

Markers:
  * focused window
  + latest window
  - other window
";

pub const TILING_HELP: &str = "\
Usage:
  halleyctl tiling on|off|toggle [-o OUTPUT]
  halleyctl tiling tile|float [SELECTOR] [-o OUTPUT]
  halleyctl tiling move left|right|up|down [SELECTOR] [-o OUTPUT]
  halleyctl tiling rotate|even [-o OUTPUT]
  halleyctl tiling drop-behind|fetch-behind [-o OUTPUT]

on       Tile the windows you see on the workspace that is showing.
tile     Give a window a tile, if there is room for another.
float    Let a tile float again.
move     Trade places with the tile on that side, or take that whole side.
rotate   Turn the split around the focused tile by a quarter.
even     Give all tiles equal shares.
drop-behind   Drop the focused window behind the tiles.
fetch-behind  Get the last one back.

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID
";

pub const BROWSE_HELP: &str = "\
Usage:
  halleyctl browse open|close|toggle [-o OUTPUT]
  halleyctl browse bring SELECTOR [-o OUTPUT]
  halleyctl browse send-back [SELECTOR]

bring gets a window from wherever it is to the selected monitor, or to OUTPUT.
Your view stays where it is. send-back puts a brought window back where it was:
the focused one, unless you name another.

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID
";

pub const CARRY_HELP: &str = "\
Usage:
  halleyctl carry pick-up [SELECTOR]
  halleyctl carry put-down [SELECTOR|all]
  halleyctl carry drawer

pick-up takes the focused window unless SELECTOR names another. put-down puts
one down on the selected monitor: the one picked up last, unless SELECTOR names
another. A hidden drawer opens first, so that takes a moment. drawer opens it and
selects in it with the keyboard, or hides it.

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID
";

pub const PINS_HELP: &str = "\
Usage:
  halleyctl pins show|hide|toggle [-o OUTPUT]

Pin a window with: halleyctl window pin
";

pub const ZOOM_HELP: &str = "\
Usage:
  halleyctl zoom in|out|reset [-o OUTPUT]
  halleyctl zoom fit

fit zooms every monitor out to show all its windows, or goes back.
";

pub const OVERVIEW_HELP: &str = "\
Usage:
  halleyctl overview open|close|toggle
  halleyctl overview frame

open zooms out to show all windows, like Mod+O. While a shell runs `frame`, the
desktop also shrinks into a frame with room around it for the shell's cards.

frame reads the room to keep free from standard input, in logical pixels, one
JSON object a line, and each line replaces the one before:
  {\"margins\":{\"top\":96,\"right\":408,\"bottom\":96,\"left\":408},
   \"outputs\":{\"DP-2\":{\"left\":300,\"right\":300}}}

It lasts until the input ends or the command is stopped.
";

pub const EVENTS_HELP: &str = "\
Usage:
  halleyctl events [TOPIC...]

Prints one JSON object a line until Halley stops or the reader goes away. The
first is a `snapshot` of everything, and each one after it is a change.

Topics:
  workspaces, windows, outputs, config, geometry, screen, overview

Without a topic, all of them but overview, and geometry and screen, which change
with every frame while something moves.
";

pub const WORKSPACE_HELP: &str = "\
Usage:
  halleyctl workspace list [-o OUTPUT] [--json]
  halleyctl workspace switch NUMBER|NAME [-o OUTPUT]
  halleyctl workspace move NUMBER|NAME [SELECTOR] [-o OUTPUT]

Every monitor has its own workspaces, numbered from 1. Names come from the
config and work in place of the number. Without -o, switch acts on the selected monitor. move takes the focused window unless SELECTOR names
another, and keeps it on its monitor.

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID

Markers:
  * showing
  ! wants attention
";

pub const MONITOR_HELP: &str = "\
Usage:
  halleyctl monitor focus left|right|up|down|OUTPUT
  halleyctl monitor transfer left|right|up|down
";

pub const PORTAL_HELP: &str = "\
Usage:
  halleyctl portal status [--json]
  halleyctl portal version [--json]
";

pub const DPMS_HELP: &str = "\
Usage:
  halleyctl dpms off|on|toggle [-o OUTPUT]
";

pub const COMPLETIONS_HELP: &str = "\
Usage:
  halleyctl completions bash|zsh|fish

Print a shell completion script to standard output. For example, in Bash:
  source <(halleyctl completions bash)
";
