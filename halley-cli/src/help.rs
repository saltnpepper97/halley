pub const HELP: &str = "\
Usage: halleyctl <command>

Commands:
  outputs        List connected monitors and their current mode/position
  reload         Reload the selected configuration immediately
  basics         Show Halley's one-time basics card again
  capture        Capture a screen, window, or region
  dpms           Control tty output power state
  window         List, inspect, focus, move, or close windows
  bearings       Show, hide, toggle, or inspect Bearings (offscreen spatial retrieval)
  trail          Navigate or inspect this monitor's recent-work focus history
  workspace      List or switch workspaces, or move a window to one
  pan            Pan the selected Field: left|right|up|down
  monitor        Focus a monitor or transfer the selected Field window
  portal         Inspect the desktop portal backend
  config         Edit or verify the selected configuration
  quit           Open Halley's exit confirmation

Retrieval in the compositor:
  Mod+Arrow      nearby spatial navigation
  Alt+Tab        recent-work navigation
  Bearings       retrieval for offscreen spatial work
  Mod+O          zoom out to see everything
  Lift           direct search by application, window, or action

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

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID

Movement:
  Without --distance: move 80 Field units.
  With --distance: move UNITS along the axis.
  UNITS must be a whole number in 1..=2147483647; --distance=UNITS also works.
  Field units are logical coordinates at native zoom, not physical pixels.
  to X Y: exact Field placement.
  X/Y are the client top-left. Negative values work.
  Windows may overlap each other; pinned windows cannot move.
  Window movement uses animations.window-move; no animation flag is needed.
  Fullscreen, maximized, or currently grabbed windows cannot move.

Markers:
  * focused window
  + latest window
  - other window
";

pub const BEARINGS_HELP: &str = "\
Usage:
  halleyctl bearings show
  halleyctl bearings hide
  halleyctl bearings toggle
  halleyctl bearings status

Bearings is Halley's retrieval overlay for offscreen spatial work on each
monitor. Nearby spatial navigation stays on Mod+Arrow, recent-work navigation on
Alt+Tab, zooming out to see everything on Mod+O, and direct search on
Halley Lift.
";

pub const TRAIL_HELP: &str = "\
Usage:
  halleyctl trail prev [-o OUTPUT]
  halleyctl trail next [-o OUTPUT]
  halleyctl trail list [-o OUTPUT] [--json]
  halleyctl trail goto INDEX|SELECTOR [-o OUTPUT]

Trail walks each monitor's recent Field focus history: prev and next move through
it, list prints it, and goto selects an entry directly. It exposes the same
recent work that Alt+Tab cycles as a carousel, with explicit backward/forward
control and scripting.

Selectors:
  focused, latest, ID, id:ID, title:TEXT, app:APP_ID
";

pub const WORKSPACE_HELP: &str = "\
Usage:
  halleyctl workspace list [-o OUTPUT] [--json]
  halleyctl workspace switch NUMBER [-o OUTPUT]
  halleyctl workspace move NUMBER [SELECTOR] [-o OUTPUT]

Every monitor has its own workspaces, numbered from 1. Without -o, switch acts
on the selected monitor. move takes the focused window unless SELECTOR names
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
