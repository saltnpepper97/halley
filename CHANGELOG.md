# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

### Added
- Give titlebar buttons their own hover and pressed colours on focused and unfocused
  windows, with `button-hover-colour-focused` and the like under `titlebars:`. One
  colour can be hard to see on a light and a dark titlebar.
- Undo the last move, trade, flip or resize of tiles with `Mod+Z` (`tile-undo`), one
  change at a time. Existing configs need the key added.
- Add `tile-trade DIRECTION`, which trades places with the tile on that side whatever
  its size, as `tile-move` did. It has no key by default.
- Tell bars and launchers which monitor is in use, with `focused` in `halleyctl
  outputs --json` and `halleyctl events outputs`, and the order windows were used in,
  with `last_focus` in `halleyctl window list --json`. See `docs/scripting.md`.
- Show a small sign that counts the windows behind the tiles. Turning tiling on could
  put some there without a word. Click it to get the last one back, or rest the mouse
  on it to see which one that is. `behind-sign` under `tiling:` turns it off.
- Go back to the workspace before by pressing the key of the one you are on, such as
  `Mod+3` twice to look something up. `back-and-forth false` under `workspaces:`
  turns it off.
- Complete `halleyctl` commands with Tab in Bash, Zsh and Fish. The Nix package
  installs the scripts, and `halleyctl completions` prints them for any other
  setup. See `docs/scripting.md`.
- Add `halleyctl events screen`, which says what each monitor shows: the part of
  the Field, the zoom, and where every window is on screen. `halleyctl window
  list` has that place too. Until now they only had places in the Field. See
  `docs/scripting.md`.
- Close carried windows without putting them down: with a button on the thumbnail
  under the mouse, or with `Mod+Q` on the one selected with the keyboard.
  `close-button`, `close-button-size` and `close-button-hover-colour` under
  `carry:` change the button.
- Add `is-fixed-size` to the `match:` and `exclude:` groups of window rules. It
  tells apart windows with the same app ID and title, such as an app's floating
  overlay and its main window, so that only the overlay loses its border.
- Shape the highlight behind titlebar buttons with `button-gap` and `button-radius`
  under `titlebars:`, for example as a rounded square or a circle.
  `button-hover-opacity` and `button-pressed-opacity` set how strong it is, and 0
  turns it off. See `docs/decorations.md`.

### Changed
- Fill the whole slot of a titlebar button with its highlight, cut to the window's
  corner. It was rounded by a fifth of the titlebar's height whatever your `radius`,
  so on the outermost button it could stick out past the window's corner.
- Get the tiles back just as they were when you turn tiling off and on again with
  `Mod+G`. They were made anew each time. They still are if a window came or went, or
  you moved one meanwhile.
- Put a tile below, above or beside a bigger one with `Mod+Shift+Arrow`. It only ever
  traded places, so a small window took over the big tile. Now it trades places with
  what lines up with it, also with several tiles at once, and shares the space of a
  tile that does not. Which of several tiles it goes for no longer depends on the one
  used last.
- Replace `tile-rotate` with `tile-flip`, which stacks two tiles or puts them side by
  side, and back when used again. What rotating did depended on how the tiles got
  there, and it took four turns to get back. The old name and `halleyctl tiling
  rotate` now flip.
- Let a window glide while you hold a key such as `Mod+Shift+Left`, and take the view
  along at the edge of the monitor. It went step by step and out of sight. The new
  `key-move` under `field:` has the speed and turns either off.
- Scroll the Field sooner, faster and more smoothly when you drag a window against the
  edge of a monitor with `Mod+Shift`. It waited 450 ms and then crept at 240 pixels
  per second; now it waits 150 ms and speeds up to 1400. `ramp-ms` under `edge-pan:`
  is how long that takes.
- Put everything in the drawer down with `Ctrl+Enter` instead of `Shift+Enter`, which
  in Browse chooses just one window. In the drawer it now does that too.
- Edit the search of Browse like any other text. Once you type, the arrows move through
  what you typed and `Space` types a space, where it marked a window and cleared the
  search. `Down` goes to the windows, where the arrows select and `Space` marks, and
  `Up` from the top row goes back. `Tab` marks in both, and what you typed stays.
  The mouse can place the caret and select. `typing-border-opacity` under `browse:` is how far the selected
  window steps back meanwhile.
- Bring the selected window along with the marked ones when you press `Enter` in
  Browse, as a click does. It was left out unless it was marked too.
- Send only the focused window back with `Mod+Shift+B`. If it had not been brought,
  another one went instead, even from another workspace or monitor.
- Let a brought window go back however far you moved it. It forgot where it came
  from once it was moved more than half its size. `browse.forget-distance` is no
  longer read.
- Give apps such as Steam a tile even if it is smaller than the size they ask for.
  They floated instead. They still get that size while there is room, and are cut
  off at the edges of the tile otherwise.
- Allow up to 12 tiles on a workspace by default instead of 6. `min-width` and
  `min-height` still keep every tile big enough to work in.
- Give windows that opened as tiles a size of their own once they float. They kept
  the size of the tile, which could fill the monitor. The new `float-size` under
  `tiling:` sets how big they are.
- Turn tiling off when the last window of a workspace closes or goes somewhere
  else. An empty workspace gave no sign that it was still tiled.
- The carry drawer is now open or hidden on all monitors alike, and only you change
  that. It hid itself over maximized windows too, so it came and went between monitors.
  Only a fullscreen window still hides it, on its own monitor, as with pinned windows:
  you can open it there without changing the others, and it is as before when you leave
  fullscreen.
- Show carried windows among the others in Browse, marked as carried. They were chosen
  in the drawer, which opened beside the pictures and pushed everything off centre. The
  drawer now steps aside while you browse. `browse.unmatched-opacity` is no longer read.
- In the default config, fullscreen is `Mod+Shift+F` instead of `Mod+F`, which was
  right beside the key for tiling. `tile-flip` and `tile-even` have no key: theirs were
  easy to confuse with those to quit and reload. Nor has `center-last-focused`, so that
  `Mod+H` is free for those who use the keys of Vim. The actions still work, and
  existing configs keep their keys.

### Fixed
- On a tiled workspace, open new windows floating on top of a maximized window,
  or one that is still going fullscreen. They took a tile behind it, where they
  could not be seen but had the keyboard.
- Keep an app that starts bigger than its tile, such as Blender, inside the tile until
  it takes the right size. It covered other tiles for a moment as it opened.
- Tell apps that ask for a titlebar the size to open with, from window rules or for a
  tile. They were told too late and opened at a size of their own first.
- Turn a maximized window into a tile in one movement. It first shrank to its
  floating size and then grew again.
- Show the cursor when Browse opens over a game that hides and holds the mouse.
- Pull a carried tile out of the drawer at the size it will have where you put it down.
  It was as big as the tile until you let go.

### Removed
- Windows no longer fly in from the launcher. `type "launch"` and `"retract"` under
  `animations:` now do the same as `"rise"` and `"sink"`.

## [0.10.2] - 2026-12-25

### Added
- Plug monitors in and out while Halley runs. Windows of one that goes move to a
  remaining one and return with it, and with the last one gone everything waits.
  A GPU without monitors is used as soon as it gets one.
- Add `halleyctl tiling`, `browse` and `carry`, so scripts can tile the windows
  you see, bring a window here from wherever it is, and pick windows up and put
  them down.
- Add `halleyctl window fullscreen`, `maximize`, `pin`, `resize` and
  `focus left|right|up|down`, `halleyctl pins` and `halleyctl zoom`.
- Approve programs for the clipboard, screen capture and the other sensitive
  protocols in the config: the `HALLEY_ALLOW_` variables now also work in `env:`,
  for programs started after a reload.

### Changed
- Give the titlebar button that picks a window up the usual low line as its icon,
  instead of an arrow.
- `tiling.min-width` is now 440 instead of 480, so that six tiles fit on a
  1920x1080 monitor.

### Fixed
- Screenshots with current versions of `grim`, and other tools that let go of
  their capture source early, no longer fail.
- Apply a new monitor position in the config right away again. Since 0.10.0 it
  waited for a restart.

## [0.10.1] - 2026-12-25

### Added
- Show a small icon in a corner for every window you cannot see whose app asks
  for attention, beside the sign for hidden pins. A click goes to the window, a
  right-click waves the icon away, and resting the mouse on it shows the title.
  Set under `attention:`.

## [0.10.0] - 2026-12-24

### Added
- Add `input.focus-monitor-on-enter`: moving the mouse to another monitor
  focuses the window last used there. `focus-monitor-delay-ms` is how long it has
  to stay. Off by default.
- Give Browse (`Mod+B`), Tiling (`Mod+G`) and Carry (`Mod+C`) default keys, with
  the rest of their actions, and put the three on the basics card.
- Point out Browse, Tiling and Carry once each, at the moment they would first
  help, unless they were already used. `overlays.notifications.hints` turns this
  off, and `hint-duration-ms` is how long a hint stays.
- Add numbered workspaces: ten on every monitor, each its own Field with its
  own windows, position and zoom, coming back exactly as you left it.
  `Mod+1` to `Mod+0` switch the current monitor and leave the others alone, and
  `Mod+Shift+1` to `Mod+Shift+0` send the focused window without following it.
  The new `workspaces:` section sets how many there are, their names and whether
  to follow a sent window, `workspaces` and `workspace-names` in a `view.output`
  block set one monitor, `animations.workspace` controls the slide between them, and the
  `open-on-workspace` window rule sends an app to one. A fullscreen game pauses
  while its workspace is hidden and resumes when you return. An app asking for
  attention on a hidden workspace is marked urgent instead of pulling you
  there. Windows of a disabled monitor move to the same workspaces of another
  one and go back when it returns. A name works in place of the number in keys,
  window rules and scripts. Taskbars can list and switch workspaces
  through `ext-workspace-v1`, with a fixed id for each such as `DP-1:3`, and
  scripts with `halleyctl workspace`. See
  `docs/workspaces.md`.
- Add Decay: while you type in one window, the windows you are not using shrink
  into quiet cards showing their app icon, and using the mouse brings them back
  at once. It starts 45 seconds after you begin typing, keeps the focused and
  the previous window, and leaves pinned windows, tiled workspaces and other
  monitors alone. It is off by default; set `decay.enabled true` to use it. It
  only changes how windows look: nothing moves, resizes, closes or pauses. The new `decay:` section
  sets the wait, sizes, timings, colours and bounce, and the
  `decay-bounce-toggle` action switches the bounce. See `docs/decay.md`.
- Add Browse: see windows that are out of sight, bring them here or go to one.
  A mosaic of live pictures shows windows out of view, on other workspaces and
  monitors, with pinned ones marked. The drawer opens beside it, so carried
  windows can be picked there. Pick one, mark several with `Space`, or type to search: what
  matches is highlighted, and a card says when nothing does. A bar counts the
  marked ones and shows the keys that do something right now. They land beside
  the window you are using, or on top of a fullscreen or maximized one, which
  stays as it is. Another key sends a brought window back exactly where it was,
  until you move it well away or send it elsewhere. The new `browse:` section
  sets it up. See `docs/browse.md`.
- Add Carry: pick windows up into a drawer at any side of the monitor, travel to
  another monitor, workspace or part of the Field with them as small live
  pictures, and put them down there with a click, a drag or the keyboard. Right-click sends
  one back where it came from, and everything can be put down at once, spread
  out. A fullscreen or maximized window stays as it is, with what you put down on
  top. A new titlebar button picks a window up, launching an app you are
  carrying brings it out, and the drawer hides itself for maximized and
  fullscreen windows. The new `carry:` section,
  `carry-side` in a `view.output` block and
  `decorations.titlebars.show-carry-button` set it up. Apps still cannot
  minimize themselves. See `docs/carry.md`.
- Add Tiling: `Mod+G` lets the windows you see share the monitor without
  overlapping, and puts them and the zoom back as they were when you turn it off. It is a
  mode of one workspace, whose view then stays put. New windows take a tile while there is room to work in,
  and float on top after that. Drag a tile to trade places, split another or
  take a side of the monitor, and drag the gaps to resize. Tiles can also be
  rotated, evened out, moved and resized from the keyboard, any window can float,
  and one can be dropped behind the tiles (`Mod+X`) and got back as it was
  (`Mod+Shift+X`). Tiles step back and fade
  away behind a maximized or fullscreen window. The new `tiling:` section
  and the `tile` window rule set it up, and `halleyctl window list` says which
  windows are tiles. See `docs/tiling.md`.
- Add `Mod+Shift+P` (`toggle-pins-hidden`) to hide the pinned windows of a
  monitor and show them again. A small sign in a corner counts them meanwhile
  and brings them back with a click. `field.pins.hidden-corner` and
  `hidden-margin` place it, and `animations.pins` sets how they fade.
- Show which window wants your attention: its border and titlebar change colour
  until you focus it. `colour-attention` in `decorations.border` and
  `decorations.titlebars`, and `foreground-colour-attention`, set the colours.
- Add the `tile` keybind scope, for keys that only work on a tile, and
  `Mod+Alt+Arrow` for focusing another monitor from anywhere.
- Add `overlays.notifications.message-duration-ms`, for short answers in the
  middle of the monitor.
- Add settings for values that were fixed: `field.move-step`,
  `field.resize-step`, `field.min-window-width` and `field.min-window-height`,
  the `field.edge-pan` and `field.zoom-fit` blocks, `input.double-click-ms`,
  `input.drag-threshold`, and the `padding`, `icon-size`, `icon-gap`,
  `title-max-width` and `button-icon-size` of `decorations.titlebars`.
- Add `overlays.palette`, the colours behind `auto`, `light` and `dark` in all
  of Halley's own interface, and `overlays.backdrop`, what covers the desktop
  behind dialogs, the screenshot tools and Alt+Tab. The source picker and
  Alt+Tab now use the same backdrop strength as the rest, so they are slightly
  darker.
- Animate resizing a window with the keyboard, set up by the new
  `animations.window-resize` block. Contents of the old size fade into the new
  ones, as they do for fullscreen and maximize.
- Add your own animation curves, four numbers as in CSS and Hyprland, named under
  `animations.curves` or written in place. A `settle` curve is built in. Closing
  windows, notices, Alt+Tab, Tiling, Browse and Carry now take a curve or a spring
  like the other animations.
- Add `rise` and `unfold` for opening windows, and `sink` and `fold` for closing
  them.
- Add `animations.overlay` and `animations.alt-tab` for the timing of notices,
  cards and the Alt+Tab rail. They now also follow `animations.enabled`, which
  they ignored before.
- Add `halleyctl events`, which prints every change of windows, workspaces,
  monitors and the config as a line of JSON, for bars and scripts. See
  `docs/scripting.md`.
- Add `debug.disable-explicit-sync` as a session-wide graphics compatibility
  workaround. It defaults to `false` and requires restarting Halley; existing
  user configurations are not rewritten.

### Changed
- New default look: a brighter Halley orange (`#e8773a`) for the accent, focused
  borders and focused titlebars, quiet greys for everything else, and thinner,
  rounder borders. Maximizing now springs like fullscreen does. Colours, sizes and
  motions your config sets are unchanged.
- Pinned windows (`Mod+P`) belong to their monitor instead of a place on the
  Field. They stay put while you pan, zoom and switch workspaces, above every
  other window, and can now be moved and resized. A fullscreen window hides them
  until you ask for them. See `docs/field.md`.
- Alt+Tab lists the windows on the monitor you are using and shows only there.
  Browse finds the rest. `alt-tab.all-monitors true` lists every monitor again.
- Windows rise into place and sink away by default instead of growing out of and
  shrinking into their middle, quicker than before. Opening without a `curve` set
  now settles instead of moving evenly. `center-out` and `shrink` are still there.
- Report configuration mistakes instead of ignoring them. A value Halley cannot
  use, such as `blur flase`, an unknown choice or a malformed colour, is now an
  error everywhere, so a config that loaded with such a value before is
  rejected until it is fixed. Unknown or misspelt settings, key bindings that
  look like a mistyped action, numbers outside their limits, repeated settings
  and removed ones give a warning and still load. `halleyctl config verify`
  lists every error and warning at once, with its line.
- Log everything through one system. Warnings about keyboard layouts that failed
  to apply now reach the log instead of being lost, the session log no longer
  contains colour codes, and `halley.log` keeps two older files instead of five.
- Move the default zoom reset key from `Mod+Shift+0` to `Mod+Ctrl+0`, because
  `Mod+Shift+0` now sends a window to workspace 10. Existing configs keep
  their own keys.
- Call windows "windows" instead of "nodes" everywhere. `halleyctl node` is now
  `halleyctl window` and the `node-move` action is now `window-move`; the older
  names keep working. With `--json`, `list` now groups windows under `windows`
  instead of `nodes`.
- Share screens at the monitor's own refresh rate instead of at most 60 frames
  per second. A shared window uses the rate of the fastest connected monitor,
  and an app that asks for a lower rate gets that rate.
- Remove the built-in titlebar exception for the DankMaterialShell settings
  window. It is now treated like any other window.
- Give borders in Halley's own interface a meaning. Only cards that wait for an
  answer, errors and the selected Alt+Tab card have one by default, and errors
  use the error colour. `overlays.borders` now also takes `"meaningful"`, the new
  default; `true` still gives every card a border and `false` none.
- Put the key hints at the bottom of Alt+Tab on a card, so they can be read over
  the dimmed desktop.
- Say on which line the configuration is wrong and why in the notice shown when
  it cannot be loaded, instead of only naming a command to run.
- Start without the "Configuration successfully loaded" notice. Halley now
  shows a configuration notice at startup only when the configuration fails
  to load.
- Retire Halley Lift. `Mod+D` opens Fuzzel in new configs, the basics card says
  "Launch an app" for whichever common launcher is bound, and it is reopened with
  `halleyctl basics`. Existing configs keep their launcher; one that still
  binds `halley-lift` works only while Lift is installed. Halley no longer treats
  clicks outside Lift specially.
- Docs: describe behaviour rather than older Halley versions. The top-level
  `zoom:` section and `field.gap-px` are now listed with the other older
  spellings, which also notes that the current spelling wins when a config
  has both.
- Replace Apogee with zoom to fit (`Mod+O`). Instead of opening a separate
  overview screen, each monitor's Field zooms out until every window
  on it fits. Click a window to zoom back in on it, or press `Mod+O`
  again or Escape to return. Nothing moves, `Mod`-drag still moves windows
  while zoomed out, and panning or zooming by hand keeps the new view. Zoom to
  fit can look further out than `zoom.min`, down to 10%. Bindings to
  `apogee` and the `apogee-open`, `apogee-close` and `apogee-swipe-*` gestures keep
  working as older spellings of `zoom-fit`, `zoom-fit-open`, `zoom-fit-close`
  and `zoom-fit-swipe-*`. The `apogee:` config section is no longer read and
  can be deleted.
- Shut down cleanly when asked to terminate. `SIGTERM`, `SIGINT` and `SIGHUP`
  now end the session the same way as quitting, stopping its services and
  handing the display back, instead of killing Halley on the spot.
- Move windows exactly as far as asked with `window-move` and
  `halleyctl window move`. Nothing on the Field blocks or redirects a move.
- Refuse minimize requests from apps and taskbars. Apps that respect it hide
  their minimize button, and an X11 window that asks to start minimized opens
  normally.
- The basics card shows how to close a window in place of collapsing one.
- Write a short starter config on first run instead of the full 1,000-line
  file. It covers autostart, input, cursor, decorations, font,
  screenshots, animations and keybinds, and links each section to its page on
  the website. Everything it leaves out keeps the same default as before. The
  full file is now `examples/halley.reference.rune`, for copying options from.
  In new configs `Mod+Shift+Arrow` moves the window, floating or tiled, and
  `Mod+Alt+Arrow` focuses another monitor. Monitor transfer
  (`Mod+Alt+Shift+Arrow`) is no longer bound; add it from the reference if you
  use it. Existing configs are not changed.
- Make configs that leave a section out behave like the file Halley writes on
  first run. Pins default to Halley orange
  (`#e8773a`). Settings your config states are unchanged, and a test now fails
  if the generated config and the built-in defaults drift apart.
- List every older config key and keybind action spelling Halley still reads
  in one table each, and document them in `docs/older-spellings.md` and the
  keybinds reference, which now names every built-in action. Existing configs
  read exactly as before. Underscore word forms such as `pan_field left` now
  run their action instead of an unknown shell command, and an old section
  name such as `overlay:` now reaches every key in its section.
- Label the Halley basics card from the configured keybinds instead of fixed
  letters, so a rebound action shows its real chord, an unbound one reads "No
  shortcut", and the launcher row names the terminal binding when no launcher is
  bound. Orca reads the same labels.
- Rewrite the README around what Halley does, with a short essential keybinds
  table. The full default keybinds table moved to `docs/keybinds.md`.
- Update both official Smithay dependencies to the December 16 revision, which
  fixes a hardware cursor write past its buffer and several protocol bugs, and
  x11rb to 0.14. Adapt virtual-keyboard and text-input integration while
  preserving direct virtual-key delivery, independent modifier masks,
  configured hardware keyboard state, and session-lock input isolation.
- Internal: make the compositor pointer grab private, so a grab can only be
  started, updated or ended through methods that keep the grab cursor in step,
  and narrow session fields that only the session module uses. No behavior
  change.
- Internal: split the 1,130-line pointer button handler into named stages
  that run in the original order. No behavior change.
- Internal: pass the renderers that draw overlay cards, dialogs and badges as
  one draw context instead of three separate arguments, and share the text and
  card helpers that overlays each kept a copy of. No behavior change.
- Internal: end compositor pointer grabs through one helper that also clears
  the grab cursor, look up the seat keyboard and pointer through shared
  helpers, and name pointer button codes instead of writing raw evdev numbers.
  No behavior change.

### Removed
- Remove Bearings, the edge chips for offscreen windows, with `bearings:`,
  `bearings-show`, `bearings-toggle` and `halleyctl bearings`. [Browse](docs/browse.md)
  shows every window out of sight and fetches it. Existing configs keep loading.
- Remove nodes: windows no longer collapse into markers. This takes out
  `Mod+N` and the `toggle-state` action, the titlebar minimize button,
  automatic collapsing with its notice, landmark spacing and physics, the
  `node:`, `physics:` and `placement:` sections, the two old `decay:` delays, `field.close-restore-nodes`,
  `animations.node`, `effects.shadows.node`, and `halleyctl node collapse`,
  `restore` and `toggle`. Configs that still have the settings load normally,
  and a key bound to `toggle-state` does nothing.
- Remove clusters, with their tiling and stacking layouts. This takes out the
  `clusters:` settings, `autostart` cluster entries, the
  `cluster-participation` window rule, `halleyctl cluster`, `halleyctl stack`
  and `halleyctl tile`, and the default cluster keys. Configs that still have
  the settings load normally. Keys bound to `cluster-slot-N` now switch to
  workspace N; a key bound to any other cluster action does nothing.
- Remove the `halley-api` crate. Only `halleyctl` still used it, and scripts and
  bars are better served by `--json` and `halleyctl events`.
- Remove Trail, the walk through recent windows, because Alt+Tab does the same
  and shows where you are going. This takes out `trail:`, `trail-prev`,
  `trail-next` and `halleyctl trail`, and frees
  `Mod+,` and `Mod+.`. Configs that still have them load normally, and the keys do
  nothing.
- Remove Arrange (`Mod+A`), its `undo-arrange` action and the
  `animations.arrange` settings. Configs that still have them load normally: a
  key or gesture bound to either action does nothing.

### Fixed
- Build on systems with libdisplay-info 0.4, such as Arch Linux. Halley never
  used that library and no longer needs it.
- Alt+Tab cards no longer jump from one side to the other, most visibly with
  two windows, and tabbing quickly goes on from where they are.
- Blur what is really behind a window on a rotated monitor. Halley copied the
  screen without turning it, so blurred windows there showed the wrong part of it.
- Place monitors without an `offset-x` or `offset-y` side by side. They were
  all put at the same spot, which showed the pointer on every monitor at once
  and kept windows on the covered ones from being clicked, moved or resized.
- Stop passing a variable to newly launched programs once it is removed from
  `env:`, without restarting Halley.
- Apply `damping-ratio` and `stiffness` in `animations.fullscreen` even when
  `motion "spring"` is left out, since spring is its default.
- Stop touchpad scrolling in Chromium-based browsers from shooting far past
  where it should after the fingers lift. Halley no longer sends empty
  pointer frames when windows redraw, before dispatching input, or when
  checking whether a gesture should pan the Field. Chromium uses pointer
  frame timing to estimate scroll speed, so those empty frames could make
  a slow or paused scroll look like a fast flick.
- Wake the displays with the key or click that wakes the machine from
  sleep. That input could reach Halley just before the system reported the
  resume; it was dropped, and the displays stayed dark until the next input.
  Halley now keeps it and wakes the displays as soon as the resume arrives.
- Work around an amdgpu bug
  ([drm/amd#3504](https://gitlab.freedesktop.org/drm/amd/-/issues/3504))
  that left the second display dark and froze the desktop for about 25
  seconds when waking two displays from DPMS. Woken displays now come on
  one at a time, each after the previous one has shown an ordinary frame.
  This is a temporary workaround, to be removed once the driver is fixed.
- Make `halleyctl dpms off` (and `toggle`) keep the displays off when run
  from a terminal. It now waits, for one second at most, until no key is
  held: the release of the Enter that ran it used to arrive after the
  displays powered down and wake them straight back up, and the stall while
  they powered down made the terminal repeat Enter.
- Make compositor close requests such as Mod+Q dismiss secondary Steam windows
  immediately, matching their close button. Transfer input focus while Steam
  finishes closing, and reveal the window again if it does not close within
  two seconds. Steam's main window, games, and native Wayland
  close requests keep their existing behavior.
- Translate monitor layouts with negative offsets into a shared nonnegative
  desktop for XWayland, preserving the configured relative positions and gaps.
  Keep the original config offsets, retain the primary monitor in RandR, and
  move Field geometry and saved restore positions together during live layout
  changes. This addresses the coordinate mismatch investigated in #298; the
  reporter's game behavior still needs confirmation.
- Internal: wait for XWayland's asynchronous pointer release in the offscreen
  capture test before checking unrestricted motion, avoiding a timing-dependent
  test failure.
- Fix the split-config example, where a stray animation block inside
  `effects.shadows` broke the nesting of the node shadow settings.
- With fullscreen animations off, stop an X11 window or game from flashing its
  old buffer at the new position for a frame when entering or leaving
  fullscreen. It now switches in one step once it has repainted at the new size,
  or after 150 ms if it never does. Animated fullscreen is unchanged.
- Stop a non-ASCII character in a colour value from crashing
  `halleyctl config verify` and the compositor's live config reload. Every
  colour setting now shares one hex parser, so they all accept the same forms:
  `#rgb`, `#rgba`, `#rrggbb` and `#rrggbbaa`, with the `#` optional. Settings
  without transparency, such as borders and the wallpaper colour, still reject
  the alpha forms.
- Honor explicit-sync acquire points after an application destroys and recreates
  its synchronization object on the same surface. Previously, Halley could
  fall back to implicit synchronization and read a buffer before the client's
  rendering completed. Keep explicit and implicit waits separate and reject
  commits whose acquire wait cannot be registered. (#264)
- Retain replaced and destroyed explicit-sync client buffers until earlier GPU
  reads complete, so client reuse cannot race compositor rendering.
- Return a maximized window to maximize when it leaves its own fullscreen,
  such as a browser exiting fullscreen video, instead of dropping it back to
  its normal size in the Field. Leaving `Mod+F` still restores the normal
  window.
- Internal: nested test sessions ignore the host's keyboard and pointer, so
  moving the mouse over their windows can no longer change a test's result.
- Internal: fix an intermittent nested XWayland test that read a game window's
  frame in the instant after it left fullscreen, before the client's new size
  arrived, and then indexed outside the screen capture.

## [0.9.2] - 2026-11-02

- Remove the node of a collapsed X11 window that answers a close request by
  withdrawing instead of exiting, such as Steam keeping its window for the tray.

## [0.9.1] - 2026-11-01

- Use unmodified upstream Smithay and keep IME lock isolation, stale-composition rejection, and post-unlock recovery in Halley.

## [0.9.0] - 2026-11-01

### Added
- Extend window rules with composable matches and exclusions, transient,
  startup, focus and screencast conditions, output and initial placement,
  fullscreen and maximized states, border, shadow and corner controls, and
  separate built-in screenshot privacy rules. Existing rules remain
  first-match unless composition is enabled.
- Add portal screencast privacy rules for windows and layer surfaces, plus a
  local indicator for directly shared windows.
- Expose initial compositor accessibility information through AccessKit, and
  allow opt-in supervision of a trusted Orca executable across restarts.
- Support keyboard navigation through visible, shareable windows and monitors
  in the portal source selector.
- Animate ordinary CLI and keyboard window movement with independent
  `animations.window-move` easing or spring settings. Retarget repeated commands
  from the visible position, retain spring velocity, and hand pointer drags the
  current presented position. Keep rendering and mouse hit regions together
  through camera pan and zoom; collapsed markers keep their existing slide.
- Support exact Field placement with `halleyctl node move to X Y [SELECTOR]
  [-o OUTPUT]` and `Client::move_node_to`. Accept signed coordinates relative to
  the window's monitor Field origin and reject blocked destinations. Preserve
  directional syntax and distance behavior; advertise `node-move-to-v1` and
  append the request to private IPC, keeping public API version 1.
- Support authorized output capture through `ext-image-capture-source-v1` and
  `ext-image-copy-capture-v1` on native and nested backends. Copy native-size
  XRGB8888 SHM buffers with optional embedded cursors and full-frame damage,
  update constraints with the output, and stop capture on lock, suspend, or
  source/output loss. Reuse existing capture grants; DMA-BUF and cursor-only sessions are
  outside this first slice.
- Honor `commit-timing-v1` timestamps on native and nested backends using the
  presentation clock. Keep future commits blocked until their monotonic
  deadline without blocking input, rendering, or unrelated clients. Preserve
  FIFO and acquire-fence constraints, validate timestamps, and clean up pending
  work when surfaces or clients disappear, including synchronized children.
- Support `fifo-v1` frame-pacing barriers on native and nested backends.
  Release barriers with their rendered frame's progress, preserve independent
  GPU synchronization, and keep hidden or suspended surfaces progressing.
- Add a pinned Nix flake, development shell, overlay, and NixOS session module,
  including compositor, companion tools, portal integration, and configuration
  guidance. Lift remains separately packaged.
- Add Gaussian and box backdrop blur methods alongside the existing default
  Dual Kawase method, with live configuration reload and shared output scratch
  textures. Preserve existing blur activation, clipping, and region behavior.
- Capture explicit output, node, and region targets directly through the CLI
  and SDK without opening the selection overlay. Retain the selected output
  across rendering and layout changes; saved captures show the usual preview
  notification unless `--silent` is requested.
- Choose a movement distance with `halleyctl node move DIRECTION --distance UNITS`,
  `node-move DIRECTION UNITS` keybindings, or `Client::move_node_by`. Explicit
  distances move along the requested axis and stop at landmark obstructions
  without jumping sideways or tunneling through them. Existing commands and
  bindings retain their 80-Field-unit nearest-free placement. Advertise the
  optional `node-move-distance-v1` capability.
- Support focused surface-local cursor requests through `pointer-warp-v1`,
  following Field, fullscreen, and output-scale presentation. Reject stale
  serials, hidden or out-of-bounds targets, and compositor-owned interactions;
  preserve pointer locks, confinement, and ordinary implicit click grabs.
- Support standard `wlr-output-power-management-unstable-v1` on the native TTY
  backend through existing DPMS, retaining output layout and window placement.
  Approved tools can control individual displays and observe IPC and input-wake
  changes; unavailable outputs and paused-seat writes fail predictably.
- Add the `pan-field-always` pointer action, which pans the camera from a drag
  that begins anywhere (over windows, titlebars, collapsed nodes, and wallpaper
  layers) instead of only on empty field. It has no default binding, works on
  any pointer button, and leaves fullscreen windows, panels and overlays,
  pointer locks and confinements, and locked cameras (fullscreen, maximize, open
  cluster) to the client. Existing `pan-field` binds are unchanged. Contributed by
  [@Ketari-G](https://github.com/Ketari-G) in [#187](https://github.com/saltnpepper97/halley/pull/187).
- Support `xdg-dialog-v1` so applications can declare modal dialogs. Activating
  a parent focuses its eligible modal descendant; late modal hints and parent
  changes follow the same policy without stealing unrelated application focus.
  Destroyed dialog objects and removed modal hints stop redirecting focus.
- Provide the native `org.freedesktop.ScreenSaver` D-Bus idle-inhibition service
  used by GTK's portal fallback. Combine it with visible Wayland inhibitors,
  enforce cookie ownership, and release inhibitors when clients disconnect.
- Support `xdg-foreign-v2` surface export and import so portal dialogs, including
  Firefox's GTK Save As dialog, can declare their parent across application
  connections and stay above it under the parent-dialog stacking policy.
- Configure per-monitor display scaling with numeric `view.output.scale`
  multipliers, including fractional values and live reload. Scale applications,
  compositor UI, pointer coordinates, and native-resolution captures together;
  report the effective scale in `halleyctl outputs`. Bootstrap and examples
  include `scale 1.0`; existing configs keep that default when omitted. The
  private IPC protocol changed; rebuild companion tools with Halley.

### Changed
- Run Rust, Nix and headless XWayland checks on pull requests and by manual
  dispatch, avoiding duplicate runs when branch pushes and merges occur.
  Document the required checks and local test commands.
- Present live fullscreen endpoints with a transition timed from client
  acceptance, keeping the outgoing endpoint current while the new one arrives.
- Organize fullscreen, Wayland, and session code by responsibility, including
  separate capture, input, desktop, output, startup, and workspace modules.
- Separate replacement, closing-window, live-window, and stack scene stages;
  centralize capture privacy and share shell overlay assembly. Give screenshot
  jobs, capture geometry, and session startup state explicit owners, and share
  window presentation inputs between rendering and input. Separate desktop
  scene assembly, landmark physics, pointer grabs, frame timing, and Wayland
  global setup; give configuration reload its own state and narrow physics
  and window-capture inputs.
- Update private IPC to version 28 for shared-window capture indicators; rebuild
  companion tools with Halley. The public API remains version 1.
- Separate input dispatch from modal, pointer motion, button, and wheel handling while retaining event ownership and routing order.
- Add isolated two-output Alt+Tab integration tests covering native and XWayland
  apps and game windows, client/compositor/overlapping fullscreen ownership,
  preview cancellation, cross-monitor commit and return, and same-monitor
  controls. Verify client state, camera ownership, presented bounds and captured
  fullscreen pixels through the production keyboard and switcher paths.

### Fixed
- Restore the configured close-binding hint and two-press deletion for empty
  clusters after moving their last window to another monitor. Keep cluster
  activation and keyboard actions on the cluster's own monitor. Keep hints on
  every open empty cluster when focus or the pointer moves to another monitor,
  while restricting deletion confirmation to the selected monitor.
- Exempt pinned windows from automatic decay while preserving manual collapse;
  unpinning starts a fresh decay timer.
- Keep the native Wayland input method connected across screen lock. Suspend
  its keyboard grab and composition during the lock, isolate lock-screen
  input, and restore normal composition after unlock without restarting the
  IME. Unfinished composition is discarded at the lock boundary.
- Remove a visible seam between compositor titlebars and window content,
  including when backdrop blur is enabled.
- Use the Nix-provided sleep executable for the accessibility supervisor test,
  allowing it to run in Nix build environments. Contributed by
  [@pirate-boop](https://github.com/pirate-boop) in [#251](https://github.com/saltnpepper97/halley/pull/251).
- Fix builds without default features by routing XWayland window checks through
  the feature-independent compatibility layer.
- Export the configured cursor theme to XWayland and newly launched or session-activated applications, updating future launches after reload.
- Omit screencast-blocked windows and layer surfaces so monitor shares show the content behind them.
- Keep the rest of a monitor visible when a screencast-blocked window uses backdrop blur.
- Keep pointer-lock release hints and restored drag anchors within the output
  layout. Confine captured cursors to the visible part of partially offscreen
  windows, and release confinement when its effective visible region is empty.
  Preserve relative-only input while locked and normal cursor-warp validation.
- Transfer an unfinished fullscreen exit directly into maximize, including
  after the client has acknowledged windowed state, so the two animations
  cannot compete or delay the maximized presentation.
- Update the selected monitor before Alt+Tab changes window focus. This keeps
  fullscreen games on their own monitor when they react to cross-monitor
  keyboard navigation without physical mouse movement.
- Preserve XWayland node restore animations when iconification replaces the
  underlying surface. Start the opening timeline when the restored buffer is
  ready, and cancel interrupted restores before collapsing again.
- Stabilize XWayland fullscreen and game mode changes. Keep client state,
  geometry, and frame extents consistent; acknowledge unchanged targets; and
  retain live game frames through the configured fullscreen animation. Honor
  game-menu mode changes after compositor toggles. Mod+F negotiates real
  fullscreen and windowed state, restoring ordinary window controls, requested
  decorations, and configured rounding. Fit oversized shortcut restores inside
  the work area. Games retain ownership of their saved display mode and may
  request fullscreen again. Keep repeated X11 minimize requests iconic.
  Retain games on other monitors, and accept windowed sizes during exit while
  centering them on the restored frame. This addresses stuck snapshots,
  persistent black margins, and corner-anchored restores without game-specific
  rules or new settings.
- Hide minimized X11 frames and preserve their window identity and fullscreen
  presentation when XWayland replaces the underlying surface on restore. Keep
  minimized windows minimized through client unmap/remap cycles.
- Raise fully onscreen Alt+Tab targets in place without exiting fullscreen or
  maximize. Reveal partially or fully offscreen targets with minimal camera
  movement, releasing ordinary fullscreen/maximize only on the destination
  monitor and retaining fullscreen games' park behavior. Count decorated bounds
  and preserve exact-edge targets without adding an unnecessary padding pan.
- Preserve resized window dimensions when a client redundantly exits fullscreen
  while already windowed. Acknowledge the request with the existing configure,
  preventing GTK4 titlebar drags, including Zathura, from restoring the initial
  size after keyboard or corner resizing. Keep pending resize targets intact.
- Deliver a physical key before its resulting modifier update, following
  Wayland event order. Keep Caps Lock and Num Lock consistent in XWayland
  clients while preserving independent virtual-keyboard modifier requests,
  focus changes and keyboard configuration reloads.
- Preserve Caps Lock alongside Num Lock when keyboard layout, variant, model or
  options change. Restore client modifiers and backend indicators after reload,
  including when no window has keyboard focus.
- Keep keys held until the last physical keyboard releases them. Ignore extra
  presses and partial releases before modifier, repeat and shortcut handling,
  preventing lost Shift/Ctrl/Alt/Super state and premature Alt+Tab commits.
- Synchronize Caps Lock, Num Lock and XKB-defined Scroll Lock indicators across
  physical keyboards. Initialize indicators on keyboard hotplug and restore
  them after VT activation, system resume and keymap reload. Advertise restored
  Num Lock modifiers to clients after a keymap change.
- Render stationary landmarks below fullscreen and maximized windows even when
  their saved stack slot is above the remaining live windows. Keep covered
  nodes from intercepting pointer input and restore their Field depth on exit.
- Keep nearby collapsed nodes in place when any native Wayland or XWayland
  window enters fullscreen or maximize. Exclude presentation-owned geometry
  from Field landmark placement and collision checks, including pending
  handoffs; ordinary Field window movement and resizing retain their clearance.
- Start keyboard resizing at a moving window's visible position, matching pointer
  resizing, instead of snapping to the movement endpoint. Preserve the settled
  position for native Wayland and XWayland clients.
- Preserve fullscreen for every application when Alt+Tab, Apogee, or centered
  navigation selects a window on another monitor. Filter fullscreen changes to
  the destination monitor before app/game policy; keep same-monitor ordinary-app
  exit and game parking behavior unchanged.
- Keep fullscreen games presenting on their own monitor when Alt+Tab or Apogee
  selects a window on another monitor. Resume a parked game when hover focus
  returns from another monitor, while retaining click-to-resume for same-monitor
  navigation. Preserve fullscreen protocol state and client size throughout.
- Keep the shrinking fullscreen window attached to its live Field destination
  while Alt+Tab or Apogee pans toward another window, preventing a final jump
  from the old screen position when the fullscreen return finishes.
- Exit fullscreen for ordinary applications when Alt+Tab, Apogee, or explicit
  centered navigation selects another window. Restore normal placement and
  release overlapping client/compositor fullscreen ownership, including browser
  video. Keep the parked fullscreen behavior for identified games across both
  Wayland and XWayland, with automatic game hints and optional `game true/false`
  window-rule overrides. Previewing or cancelling navigation leaves fullscreen
  intact, and maximize keeps its existing behavior.
- Preserve opaque XRGB client pixels in rounded windows. Correct the Smithay
  shader-definition markers so unused XRGB bytes are ignored rather than blended
  as alpha, preventing desktop colours from washing out window content.
- Keep Firefox client-side corners square in settled fullscreen while retaining
  windowed corner policy. Give startup maximize requests a bounded windowed
  fallback, honor explicit initial-size rules, and defer the initial configure
  until the client's first surface commit.
- Reuse fullscreen captures while the rendered surface tree remains unchanged;
  invalidate them for child, viewport, buffer, and geometry updates. Do not
  require opaque-region hints as evidence that a resized buffer is painted.
- Finalize portal DMA-BUF negotiation with bounded MemFd recovery, and cancel
  a pending source chooser when its session closes so later captures can start.
- Preserve configured Ctrl+Alt function-key shortcuts with extra modifiers;
  only the unmodified VT-switch combination is reserved for TTY switching.
- Accept fractional display-scale requests from output-management tools using
  the same range and rounding as monitor configuration. Retain complete
  transaction validation and the nested backend's host-controlled settings.
- Fit Field arrange/restore snapshots to the animated client rectangle instead
  of extending their edge pixels, removing smeared toolbar and content bands.
  Shorten the layout crossfade to reduce overlapping text during motion, keep
  client repaint callbacks flowing through the blend, and preserve XWayland's
  arranged position when its resized buffer arrives.
- Keep both client images within the same animated bounds during fullscreen
  and maximize transitions, removing the smaller image's visible interior
  edge. Smooth reduced-size detail and begin the crossfade when the new
  client buffer is accepted.
- Make `halleyctl --version` report only its own version without connecting to
  the compositor. Report the compositor and Halley API versions together in
  `halley --version`.
- Bound pending XWayland repaint coverage by the current buffer size instead
  of accumulating damage history across commits. Keep exact coverage checks,
  and release tracking storage once repaint completes or the buffer changes.
- Release cached XWayland fullscreen transition textures when pointer confinement
  forces the presentation to finish, including when its output is unavailable.
- Move fullscreen transactions and their saved windowed placements to an enabled
  fallback when their output is disabled. Retire old-output animation snapshots
  and reconfigure native and XWayland clients for the new output.
- Let compositor fullscreen settle when an acknowledged client keeps its
  existing size. Bound the resize wait, retry idle clients from frame processing,
  and retain configure-serial and complete surface-tree validation.
- Keep the native compositor responsive while a rendered output frame needs
  GPU synchronization before scanout. Retain one frame per output and check
  completion asynchronously instead of blocking or submitting after a failed
  wait; discard retained frames across output and session-lock changes.
- Reject a client connection with a server error if a required buffer-readiness
  monitor cannot be created or registered. Keep the unfinished commit out of
  rendering without leaving a live client permanently blocked; already-ready
  buffers and successful implicit/explicit synchronization are unchanged.
- Wait for GPU capture completion when a native render fence cannot be exported,
  using asynchronous readiness checks instead of reporting an unfinished frame
  as ready or blocking the compositor event loop.
- Release cached blur textures and render identities when their window, layer,
  or overlay is absent from an output's scene, while preserving resources still
  used by active scenes and other outputs.
- Retrieve API-selected running windows through the shared activation path:
  select their monitor and workspace, bring stack/overflow members into view,
  restore collapsed windows, and center Field targets. Lift selections now
  reveal the chosen window instead of acknowledging focus without panning.
- Clip the restored client buffer's own rounded edge during fullscreen texture
  blending, so it does not stay square inside the moving window until cleanup.
- Allow eligible Field pans during a committed fullscreen exit while its return
  animation continues. Preserve pan easing, momentum, and the destination at
  animation cleanup; keep active fullscreen and pending client commits locked.
- Unify fullscreen return geometry for the client, titlebar, borders, shadow,
  pin badge, and decoration hitboxes. Fade the attached frame together from
  65% to 90% of the existing return timeline, without a separate chrome motion.
- Count all eligible windows and cluster cores in a crowded Bearings group
  before applying its nearest member's distance fade. Preserve the existing
  distance cutoff and pinned-target exemption, and omit fully faded groups
  from layout and pointer hit-testing.
- Keep an existing compositor move, resize, landmark drag, or camera pan intact
  when another pan chord is pressed; reject the new pan before changing cursor
  overrides or output and keyboard focus.
- End a camera pan on the release of the button that started it, so `pan-field` and
  `pan-field-always` work on any pointer button instead of only `click-left`.
- Anchor rule-enabled window blur to the same presented client rectangle as
  fullscreen and maximize texture transitions, rather than remapping the live
  root allocation while the client resizes. Keep client-requested partial blur
  regions in their own surface coordinates.
- Keep the selected monitor with a focused window or node when it moves across
  outputs, including pointer drags. Fullscreen and other keyboard actions no
  longer fall back to the previous monitor's last focused window while hover
  focus is suspended by the grab.
- Fade compositor titlebars, borders, shadows, and pin badges back in smoothly
  as fullscreen exit settles, starting at 65% of the return timeline and
  finishing at 90% to avoid a separate late pop-in. Keep invisible decorations
  out of pointer hit-testing and show chrome immediately when fullscreen
  animations are disabled.
- Skip duplicate `autostart.once` command entries without changing explicit
  reload commands. Report failed autostarts once with their command, exit status,
  and persistent log path; include bounded stderr context for failed session
  integration helpers while keeping successful one-shots and optional failures quiet.
- Reset output frame waits, fallback timers, and camera sampling on display
  recovery even when the pre-suspend notification was missed. Keep powered-off
  or disabled outputs suspended, defer output config reload until the seat is active,
  and resume rendering and output advertisement when config reload re-enables
  a display.
- Return keyboard focus to the nearest eligible parent when a Field dialog
  closes, including portal and X11 dialogs, before considering unrelated recent
  windows. Respect disabled focus restoration and preserve focus when a
  background dialog closes; skip unavailable or collapsed parents.
- Keep window contents and decorations moving together during slow Field
  pans by sharing one rounded camera translation. Make pan easing and fling
  distance consistent across refresh rates, and present the final settled frame.
- Stop native session autostarts with a bounded graceful shutdown before
  releasing the display, drain their final logs, and reap completed loggers.
  Preserve the lifecycle of unrelated applications and externally managed services.
- Stop direct graphical-session services before backend teardown and prevent
  portal activation between sessions through packaged systemd prerequisites.
- Query initial portal appearance asynchronously after session readiness,
  avoiding GTK activation before the display environment is available.
- Restore optional window shader examples and keyboard Field panning examples;
  include arrangement, overview, cluster, and conservative decay settings in
  the split config. Keep the bootstrap template identical to the main example.
- Create the initial config atomically without overwriting concurrent user
  files or following existing dangling symlinks. Existing configs remain
  unchanged, with omitted settings supplied by built-in defaults.
- Keep native Wayland and XWayland dialogs above their parents when windows
  are raised, arranged, or presented in clusters. Preserve nested dialog order,
  repair late parent changes, and keep rendering and pointer routing consistent.
- Let the cursor and dragged windows cross gaps between configured monitors,
  including gaps created by increasing display scale while keeping existing
  monitor offsets.
- Remove stale keybind documentation describing config migration and include
  zero notification offsets in the split-config example.
- Dim Apogee and Cluster Composer backdrops without adding a blue tint or an
  initial brightness jump. Zero `apogee.background-dim` leaves wallpaper colors
  unchanged throughout opening and closing transitions.
- Remove X11 windows, collapsed nodes, cluster membership, and stale focus when
  the XWayland window-manager connection is lost. Match destroyed surfaces by
  their shared identity so cleanup still works after Smithay marks them dead.

### Thanks

Thank you to [@Ketari-G](https://github.com/Ketari-G) and
[@pirate-boop](https://github.com/pirate-boop) for their contributions to 0.9.

## [0.8.0] - 2026-10-05

### Added
- Delete an empty active cluster with two deliberate presses of the configured
  close shortcut. Its non-modal card shows the resolved binding; Escape cancels,
  and launchers, interactive overlays, new members, or leaving the cluster clear
  confirmation. Held keys cannot confirm deletion.
- Share text shaping, glyph rasterization, and cached notification layout with
  Halley UI. Native GPU rendering, Wayland buffers, and the blur-capable Smithay
  revision remain in Halley.
- Package Halley Lift independently from its own repository. The default
  launcher binding remains `halley-lift`; install Lift separately.
- Include `examples/shaders/close-wave.frag`, the inward spiral counterpart to
  the wave opening shader, with matching 900 ms timing and setup instructions.
- Include `examples/shaders/open-wave.frag`, a custom opening shader with spiral
  ripples, refraction, a cyan/violet crest, and a pixel fringe. Document its
  recommended 900 ms linear timing in `docs/window-shaders.md`.
- Advertise `ext_foreign_toplevel_list_v1` and
  `zwlr_foreign_toplevel_manager_v1` for taskbars and docks to list windows,
  track their state, and request activation, close, minimize, maximize, and
  fullscreen through Halley's existing window actions.
- Show a screenshot preview with Copy and Open controls after native
  captures. Copy provides the PNG image to Wayland and XWayland applications;
  hovering keeps the card visible, and clipboard contents outlive the card.
- Add signed `overlays.notifications.offset-x` and `offset-y` settings relative
  to the selected position, both defaulting to zero in bootstrap configs.
- Save autostart command output and exit status in private, persistent logs
  under `$XDG_STATE_HOME/halley/autostart`, with three generations capped at
  1 MiB each per command. Detached loggers preserve service independence from
  the compositor and fall back to launching normally if storage is unavailable.
- Add `cursor.disable-hardware-cursor` (default `false`). Native outputs can
  use hardware cursor planes by default; set it to `true` and reload to force
  cursor composition when a driver shows cursor artifacts. Cross-GPU outputs
  retain their existing composed cursor path.
- Advertise content-type and XDG toplevel-icon protocol version 1, accepting
  committed content hints and icon metadata through upstream Smithay.
- Advertise `wp_single_pixel_buffer_manager_v1` for clients using solid-color
  Wayland buffers, through unmodified upstream Smithay.
- Advertise the staging `ext-workspace-v1` global, so taskbars, docks, and
  scripts can enumerate Halley's clusters per output and activate or deactivate
  them. One workspace group is published per mapped output, clusters stay
  visible while collapsed, and requests are applied atomically at `commit` so a
  re-sent "activate" cannot close the workspace it highlights. See
  `docs/ext-workspace-v1.md`.
- Advertise `zwp_text_input_manager_v3` and `zwp_input_method_manager_v2` so
  Wayland IMEs (fcitx/ibus) can compose into native apps. X11 apps are unchanged.
- Allow modifier-dragging standalone X11 normal/utility pop-outs in screen
  coordinates, without sending the drag to the app. Attached popups, menus, and
  tooltips remain client-managed. Ordinary app-controlled dragging is unchanged.
- Add `Super+Alt+Shift+Arrow` Field window transfers between monitors, with
  bootstrap defaults and examples. Existing configs need these bindings added
  manually.
- Add optional directional `pan-field` keyboard actions without default binds,
  plus `halleyctl pan` and `halleyctl monitor transfer` scripting commands.
- Add `animations.node.collapse-duration-ms` (280 ms by default) for the window
  snapshot shrinking and traveling into a node, independent of marker appearance
  and ordinary window-close/custom-shader duration. Manual `Mod+N` collapse and
  automatic decay use it; omitted settings use the built-in default.
- Add smooth, output-local `Mod+A` `arrange-visible` Field mosaics for
  ordinary windows centered in the active output's visible work area, with
  constraint-aware exclusions and minimum-travel placement. Pressing `Mod+A`
  again reverses the same saved set—even mid-animation—and restores its exact
  geometry. Arranged windows remain independent Field windows.
- Restore grabbed-window Field panning with the default `Mod+Shift+left-drag`
  `drag-pan` action: dwelling at an output edge now carries the window through
  that output's Field instead of transferring it or leaving it offscreen.
- Add compact startup cluster declarations under `autostart`, with persistent
  named cores, optional layout/output selection, empty `members []` support,
  and launch attribution for native Wayland and XWayland windows.
- Show an empty active cluster's name and close shortcut in a centered card;
  populated clusters reveal their windows directly without an activation card.
  Explicit layout changes still flash the updated name and layout.
- Delete runtime workspaces from a bloomed core's compact close control or by
  pressing `Mod+Q` on its focused core. Empty workspaces disappear immediately;
  populated workspaces confirm before returning their still-open windows to the
  Field. Autostart declarations recreate them only after the next restart.
- Add optional `custom-shader` fragment paths on `animations.window-open` and
  `animations.window-close`. The configured `type` still owns the geometry
  path: `launch` and `retract` travel, while in-place types stay at the real
  window rectangle. The shader replaces scale and fade. Node collapse stays on
  the CPU path. A missing or invalid shader is logged once and the configured
  type draws instead. See `docs/window-shaders.md`.
- Show the non-modal **Halley basics** introduction once per compositor version,
  including for existing configurations. It explains the Field and the five
  essential operations, records dismissal in
  `$XDG_STATE_HOME/halley/state.rune`, and stays dismissed when reinstalling the
  same version. Nested `--winit` sessions never show it automatically. Reopen it
  from Lift's **Show Halley basics** action or with `halleyctl basics`.
  See `docs/overlays.md`.
- Explain the first automatic decay collapse once, in a non-modal notice:
  `<Application> was collapsed into a node. Click the node or press Mod+N to
  restore it.` The name is the collapsed window's title, falling back to its
  application id and then to a generic `A window` sentence. The notice takes no
  keyboard or pointer input, opens no modal, and changes no focus; it is
  recorded in `$XDG_STATE_HOME/halley/state.rune`, so it appears at most once
  per installation rather than once per application or session. Manual `Mod+N`
  collapse, titlebar minimize, and IPC collapse never trigger it. See
  `docs/overlays.md` and `docs/nodes.md`.

### Changed
- Refresh the README demonstrations with two new screenshots and link standalone
  Lift installation and launcher references to its own repository.
- End an output's saved `Mod+A` arrangement when a participating window is
  manually moved, resized, or closed. The next press arranges the current Field
  windows instead of restoring stale geometry. Untouched arrangements still
  toggle back, including during their animation; unrelated windows and other
  outputs retain their existing restore state.
- Simplify screenshot previews to Copy and Open controls, removing the close
  button; previews expire automatically after their configured duration.
- Keep compositor shortcuts available while exclusive layer-shell surfaces
  have keyboard focus. Session locks and active shortcut inhibitors continue
  to block bindings. Adapted from noervthere's layer-focus fix.
- Remove `vendor/` and the Smithay Cargo override. Pin `smithay` and
  `smithay-drm-extras` to unmodified upstream revision
  `79bbed5e1199090d787115614847a79c76607181`, matching Niri's checked pin.
  Adapt Halley to the revision's public input, dispatch, DMA-BUF, and Winit APIs.
- Use basic upstream native IME support. Disconnect IME clients during screen
  locking and reject new IME requests until unlock; reconnect or restart the IME
  afterward. Halley's patched composition and popup lifecycle behavior is removed.
- Return blur effects to conservative full-output capture and filtering; the
  custom regional and foreground-aware Smithay damage patches are removed.
  Local animations also use full repaints for reliable opacity transitions.
  X11 initialization again uses upstream's synchronous property loading.
- Remove `halleyctl config migrate` and its configuration backup and replacement
  code. Existing configurations stay user-owned; edit compatibility changes
  manually and check them with `halleyctl config verify`.
- Apply window-rule `opacity` to client content and popups only. Titlebars,
  borders, pin badges, and compositor shadows stay fully opaque. Open and
  close animations still fade chrome with the window.
- Keep session output and errors in `$XDG_RUNTIME_DIR/halley-session.log`
  after the service stops, while reporting executable startup failures.
- Keep directional `Mod+Arrow` Field focus from panning the camera while a
  `Mod+A` arrangement is active on that output.
- Pause automatic decay for windows in an active Field arrangement; undoing the
  arrangement starts each still-eligible window with a fresh decay timer.
- Let directional `Mod+Arrow` Field focus traverse expanded windows, collapsed
  nodes, and collapsed cluster cores without opening node or core handles.
  Collapsed nodes reserve their full restored decorated-window bounds while
  panning, so opening them afterward remains completely in view.
- Update the README's Discord community invite.
- Start fresh and example configurations on an empty Field instead of
  pre-creating numbered cluster workspaces. Explicit startup-cluster
  declarations remain supported, and existing user configurations are
  unchanged.
- Make Halley Lift the default `Super+D` launcher in a freshly generated
  configuration, and keep Fuzzel documented as the commented alternative.
  Existing configurations are never rewritten, so users who already bind
  Fuzzel or any other launcher keep their binding.
- Make automatic decay conservative in a freshly generated configuration: 600
  seconds (10 minutes) outside the focus ring and 5,400 seconds (90 minutes)
  inside it, instead of 180 and 1,800. The longer delays are not a migration —
  an existing configuration keeps the values it states, and one that omits the
  `decay:` section keeps Halley's built-in 180/1,800-second behavior.
- Keep clusters and their core identity after the final member closes so named
  empty workspaces remain available for later windows.
- Add `decorations.titlebars.text-size` so window-title text can use a size
  independent of the global compositor font while preserving global inheritance
  when the setting is omitted.
- Drive close custom shaders with linear wall-clock progress instead of the
  CPU shrink/fade ease-in-out cubic, so the effect starts on the first frame
  instead of holding near zero.
- Use a high-priority GL context for the TTY renderer so compositor frames are
  not queued behind busy client GPU work, as Niri and Hyprland do. Earlier
  releases kept normal EGL priority as the default and exposed the aggressive
  path only through `HALLEY_TTY_HIGH_PRIORITY_EGL=1`, which Halley no longer
  reads; that opt-in existed because high-priority EGL previously caused AMD
  game flicker and stutter, so this default needs re-validation on the target
  AMD system before release.
- Refresh the codebase for current Rust Clippy guidance and clear the warning
  baseline without changing compositor behavior.
- Refine the user-facing documentation around the normal Field loop. The README
  now opens with launch → position and overlap → arrange → collapse → retrieve →
  clusters only when deliberately configured, and the generated-config comments,
  quick-start material, and subsystem docs follow the same order: `Mod+A` is
  reversible cleanup rather than a persistent tiling mode, `Mod+N` and clickable
  nodes are introduced before automatic decay, clusters stay out of first-run
  training for 0.8.0, and numbered workspaces are no longer presented as
  Halley's default organization model.
- Document Halley's five retrieval mechanisms consistently across `halleyctl`
  help text, the README, and the subsystem docs: `Mod+Arrow` is nearby spatial
  navigation, `Alt+Tab` is recent-work navigation, Bearings retrieves offscreen
  spatial work, Apogee is the visual inventory across monitors, and Lift is
  direct search by application, node, cluster, or action. All five remain
  available; the documentation now states their hierarchy instead of implying
  they compete.

### Fixed
- Keep focus inside the active cluster when its final window closes. Closing an
  empty cluster can no longer reach a hidden Field window, including through
  remembered per-output focus.
- Suppress the specific XWayland attribute-lookup race for helper windows that
  have already disappeared, preventing harmless warnings from flooding either
  log. Other X11, connection, and device failures remain visible.
- Render custom opening shaders from the complete live window scene, including
  backdrop blur, themed shadows, and independently faded client content and
  decorations. The final shader frame now matches normal composition instead
  of revealing those effects abruptly when the animation finishes.
- Keep rounded client and decoration masks attached to their pixels when
  cropped or moved into an opening snapshot, preventing empty top/left regions
  and displaced textures in Wayland and XWayland windows.
- Preserve client visibility and presentation feedback through custom opening
  shaders, so applications keep loading and animating at the output's callback
  cadence instead of being throttled as hidden windows.
- Limit overlay animation redraw demand to the output that owns the overlay,
  preventing local notices and cards from keeping other monitors repainting.
- Clear native output state, then pause DRM devices before releasing GPU
  access on logout. Leave console restoration to the seat/VT manager instead
  of replaying the startup DRM snapshot rejected by AMD with `EINVAL`.
- Start direct TTY graphical sessions through `halley-direct-session.target`,
  avoiding systemd's refusal to start `graphical-session.target` manually and
  restoring session-service activation and logout environment cleanup.
- Keep the cursor updating while moving across a screenshot preview, even when
  its hover state stays unchanged. Only the affected output needs that redraw.
- Restore portal capture startup by removing the frontend bus-name and executable
  gate. Keep chooser consent and request/session ownership, and run blocking
  portal work off the D-Bus executor so capture and cancellation remain responsive.
- Wait for compositor readiness before starting managed graphical-session
  services, honor development binaries through the systemd launcher, and give
  direct TTY launches the same graphical-session startup and logout cleanup.
- Restart the Halley portal backend with its frontend, preventing a stale
  backend from surviving a new login and delaying startup clients such as Waybar.
- Release DRM event notifiers, output surfaces, and device resources before
  closing GPU session access, avoiding permission errors during TTY shutdown.
- Restore XWayland dropdown placement in Steam and Qt apps by using X11 root
  configure geometry for popup offsets and managed position synchronization,
  preventing menus from appearing at the owner's top-left corner.
- Keep wl-clipboard's temporary focus helpers out of cluster layouts and return
  keyboard focus to their original window, preventing Neovim deletes and yanks
  from sending subsequent typing to another tile.
- Accept negative mouse/touchpad acceleration values and quoted numeric speeds;
  `sensitivity` is an alias for `accel-speed`. Use the unmodified upstream
  `rune-cfg` signed-number fix without a vendor copy. The compatibility work is
  informed by noervthere's Halley fork.
- Fix builds with default features disabled by guarding XWayland-only popup
  handling and completing the no-op tracing implementation.
- Reject IME requests during screen locking with a deferred protocol error,
  avoiding destruction of resources still in use by libwayland's dispatch.
- Reverse the landmark displacement that camera zoom-out causes. The first
  zoom step that moves a collapsed node or cluster core remembers its pre-zoom
  home, further zoom-out reflows from the displayed position without replacing
  that home, and zoom-in returns each landmark toward it while active windows
  and pinned landmarks stay put. Dragging a displaced landmark, pushing one in
  a drag's collision chain, pinning, output transfer, discrete IPC movement,
  collapse/restore, and ordinary placement reflow still rebase the position
  permanently, so no pushed neighbor snaps back later.
- Keep ordinary client click-drags in the grabbed surface's coordinate space
  across windows, panels, output cameras, and moving subsurfaces/popups. Preserve
  the client cursor while held and restore normal pointer routing immediately
  after the last button release.
- Bound IPC connections and request deadlines, release disconnected subscribers
  and capture buffers, and enforce per-connection/global DMA-BUF quotas and
  ownership. Close received descriptors even when ancillary data is truncated.
- Deny raw Wayland screen capture, clipboard data control, virtual keyboards,
  and input-method registration by default. Grant each capability separately
  to explicitly approved executable identities at connection admission.
- Pin portal requests and sessions to their creator, enforce application
  ownership, and bound session allocation. Remove completed request objects.
- Require explicit approval of a unique D-Bus connection for accessibility
  keyboard monitoring; owning the public Orca bus name no longer grants access.
- Revert the dedicated synchronized DPMS wake modeset after reports of black
  screens following suspend. Restore wake through normal frame submission;
  slow secondary-monitor wake on AMD remains under investigation.
- Read gamma-control files on a bounded worker instead of the compositor thread.
  Reject pipes and incorrectly sized files without waiting for EOF, and discard
  pending results after a control is destroyed or its output is disabled.
- Safely drain surface-creation requests on rejected session locks, including
  requests pipelined before rejection reaches the client. Rejected lock surfaces
  remain inert and cannot reserve outputs, replace the real lock, or crash the
  compositor through uninitialized protocol objects.
- Isolate lock-screen input from ordinary clients: disconnect IME clients,
  retire existing client grabs, and reject popup, XWayland, virtual-keyboard,
  and new input-method requests while locked. IMEs must reconnect after unlock.
- Respect layer-shell keyboard interactivity when grabbing popup menus. Waybar
  tray menus keep their pointer grab without taking keyboard focus from the
  current app or restoring it to a non-interactive panel after selection.
- Keep a field-maximized window (Firefox session restore) from snapping to
  its windowed size when `Mod+F` takes over. Compositor fullscreen no longer
  relocates or un-maximizes the client first, leftover Maximized no longer
  blocks the visual, echoed `set_maximized` requests are ignored, and leaving
  `Mod+F` restores maximize instead of the tiny windowed rect.
- Cut compositor drop shadows out of the window (or node, or overlay) they
  belong to, so transparent surfaces such as Ghostty show whatever is actually
  behind them instead of a filled shadow sheet. Offset shadows still cast from
  the shifted halo; the hole stays on the real window.
- Initialize new X11 window properties off the compositor thread, preserving
  X11 event order while slow property replies no longer block input and rendering.
- Keep standalone X11 override-redirect pop-outs in screen coordinates when
  the Field is panned or zoomed, preserving their native size and screen placement.
  Parent-attached popups continue to follow their owner.
- Avoid blocking X11 focus-confirmation round trips on the compositor thread,
  which could freeze desktop input and rendering while dragging client-managed
  popups such as the ChatGPT voice bubble. Focus requests remain ordered and
  are flushed without waiting for server confirmation.
- Restore TTY startup GPU fallback: try remaining GPUs when a device has no
  connected display or cannot initialize an output, and log each attempted
  device and failure. This fixes first-device-only startup on hybrid systems
  whose usable display is attached to another GPU.
- Keep keyboard action targeting on the selected monitor in hover mode, and
  move the pointer with successful monitor transfers without synthesizing hover
  focus changes. Active pointer grabs and constraints block transfers.
- Restrict edge resizing to the rendered border width, or a three-pixel inward
  strip on borderless windows, keeping nearby scrollbars and controls clickable.
- Connect clipboard and primary-selection transfers between native Wayland and
  XWayland apps, including offer updates, clearing, and reading X11-owned data.
- Dismiss grabbed native popup menus on presses outside their popup tree,
  including elsewhere on the same panel, before dispatching the outside click
  normally. Menu button events take priority over desktop bindings.
- Track visibility for layer-shell popup trees as well as their parent panels,
  so visible tray menus receive normal frame callbacks instead of the hidden
  surface throttle that made hover highlights update slowly.
- Keep client-dragged XWayland popups in their grabbed surface's coordinate
  system as they move across windows and output cameras, preventing stale
  mouse-down origins from turning popup movement into extra pointer movement.
- Honor client-supplied input regions on XWayland override-redirect popups, so
  transparent margins around shaped overlays such as ChatGPT voice controls
  pass pointer input through to windows underneath.
- Require a matching left-button press and release on the same Steam close
  control before starting its close animation. Releasing a scrollbar drag over
  the close button no longer briefly hides and restores the still-open window;
  genuine close clicks retain the workaround for Steam's black teardown frames.
- Protect scoped accessibility keyboard grabs with the same active screen-reader
  authorization as full keyboard monitoring.
- Hide Bearings on an output while immersive fullscreen owns it, including
  games and browser video, so chips do not paint over the client. Parked
  fullscreen and field-maximize still allow Bearings.
- Keep size-constrained windows such as Steam in smaller-output `Mod+A`
  arrangements by trying asymmetric mosaics before excluding a window, while
  preserving the balanced layout whenever every client accepts it.
- Let Alt-Tab and Bearings resume parked native fullscreen content such as
  browser video, keep external game fullscreen click-to-resume, and retain every
  soft-paused fullscreen window as an offscreen Bearings target.
- Keep arranged client contents at fixed endpoint scales and reveal them through
  the moving frame instead of rubber-stretching the inner texture, while always
  presenting the final live geometry frame after the transition is retired.
- Keep the complete decorated window frame, including its titlebar and borders,
  visible while grabbed-window edge panning clamps against an output edge.
- Make Lift mouse-wheel navigation move the highlighted result one row in the
  wheel direction, scrolling the viewport only after the highlight reaches a
  visible edge.
- Let Alt-Tab park an in-game fullscreen presentation at its original Field
  position when selecting another window on the same output, preserving the
  client's fullscreen state without carrying its texture with the monitor.
  Only clicking the game resumes immersive presentation and restores the output
  to 1.0 zoom; hover and Alt-Tab do not.
- Place collapsed-cluster hover labels in nearby unobstructed screen space around
  visible windows, ordinary nodes, and other cluster cores.
- Keep empty cluster workspaces logically focusable.
- Reflow unpinned collapsed cluster cores alongside ordinary nodes as their
  screen-constant collision footprints grow during smooth zoom-out, while
  active windows and pinned landmarks remain stationary.
- Premultiply configured overlay RGBA colours before GLES composition so alpha
  in values such as zoom-indicator `#ffffff80` produces real translucency
  instead of an over-bright, apparently opaque card.
- Suppress compositor window shadows while a window is drawn through an open
  or close custom shader, so a detached shadow does not sit next to the
  effect.
- Make Wine and Proton games observe focus loss when a native Wayland window
  is focused by publishing Halley's shared offscreen X11 focus sink as the
  active XWayland window, while preserving the unfocused state when no surface
  owns keyboard focus.
- Raise every participating window in a `Mod+A` arrangement together, without
  changing keyboard focus or their internal stacking order, so nearby Field
  windows outside the arrangement remain underneath instead of covering or
  intercepting the mosaic.
- Accept a state-only client commit as a valid fullscreen exit endpoint when a
  restored session leaves fullscreen at the same window size, instead of waiting
  for a repaint the client is not going to send. A state-only commit still never
  approves a resize with the previous buffer.
- Withhold a newly committed DMA-BUF from composited state until every plane's
  readiness fence has signalled, so an unfinished implicit-sync buffer is never
  imported or sampled. The compositor event loop keeps servicing other clients
  while the buffer is pending, and a buffer whose readiness source cannot be
  registered is committed normally with a logged warning rather than leaving the
  surface blocked forever.

## [v0.7.0] - 2026-08-31

### Changed
- Give compositor overlays independent `overlays.border-size` and
  `overlays.border-colour` settings instead of inheriting window-decoration
  styling, and let the zoom indicator override its border colour.
- Give collapsed nodes and cluster cores independent idle and highlighted
  colours, defaulting to neutral grey and Halley orange.
- Add an explicit `system` colour mode backed by the XDG Settings portal's
  `org.freedesktop.appearance` preference while keeping `auto` deterministic.
- Give new window decorations an orange focused titlebar, neutral focused
  border, and right-side window controls.
- Make config migration explicit and structurally detected, remove the config
  version marker from generated examples, and reserve startup writes for
  creating a missing config only.
- Make Fuzzel the default `Super+D` launcher in new configurations while
  retaining Halley Lift as a commented alternative.
- Show a compact edit button beside a collapsed cluster core when its hover bloom
  opens; activating it edits only that cluster's name.
- Replace loose in-Field cluster selection with a monitor-local Cluster Composer
  that presents eligible windows and collapsed nodes in a stable,
  non-overlapping mosaic, supports pointer and directional keyboard selection,
  distinguishes focus from persistent membership, and animates confirmed
  members continuously into the exact future cluster core while unselected
  windows return to the Field and the restored Field is revealed behind it.
- Make Apogee and Alt-Tab use the same smooth camera path to center the selected
  window and place the pointer at the center of its output.
- Attribute sampled locked-pointer motion to the owning X11 window even when an
  XWayland constraint proxy surface delivered it, improving input trace detail.

### Fixed
- Clear layer-shell backdrop blur as soon as a surface unmaps and make the quit
  confirmation appear and disappear atomically, preventing dismissed overlays
  from leaving stale visual remnants.
- Preload app icons while node windows are still live so icons fade in with the
  first automatic decay instead of appearing abruptly after it finishes.
- Render Lift cluster-draft membership with a bundled, font-independent check
  glyph so selection remains visible with fonts that lack U+2713.
- Resolve dotted Freedesktop app-icon identifiers without truncating their final
  component, persist successful theme lookups by resolved theme and size, discard
  stale or undecodable cached paths, and retry misses instead of permanently
  caching the generic fallback.
- Align Lift's empty caret and typed text with the placeholder input column, add
  breathing room after the search glyph, and dismiss Lift on an outside click
  without consuming the click intended for the underlying surface.
- Never modify any existing configuration during compositor startup;
  compatibility migration now requires an explicit `halleyctl` command.
- Keep the newly created cluster core continuously visible through the restored
  Field reveal, preventing its three-circle icon from appearing a frame late.
- Restore collapsed Field nodes dropped into an open cluster workspace, including
  across outputs, so they enter its tiling or stacking layout immediately.
- Keep automatic node decay from stalling input across outputs by reusing
  current GPU preview snapshots, avoiding the second full-window capture pass
  for client-decorated windows, and collapsing only one overdue node per timer
  tick.
- Prevent fullscreen XWayland games from consuming Steam/UI pointer motion
  after Alt-Tab by pairing X11 absolute updates with zero relative samples,
  focusing the destination before retiring the old constraint, ignoring stale
  unlock hints, and synchronously focusing globally-active clients before
  routing the pointer into them.
- Re-publish ICCCM `NormalState` when an X11 minimize request cannot be honored,
  so clients do not stop presenting while waiting for a rejected state change.
- Restore a distinct, high-contrast keyboard focus indicator in Apogee without
  making pointer hover look selected.
- Explicitly raise Apogee and Alt-Tab selections to the front when activating
  them.
- Raise a window once when maximize begins so windows already in front stay
  behind the maximize presentation, while later user raises remain effective.
- Allow pinned field windows to maximize and fullscreen without giving up their
  locked field placement.
- Preserve the current motion sample across rapid fullscreen and maximize
  reversals while client configure/repaint work is pending, preventing endpoint
  jumps and avoiding unnecessary transition frames.
- Respect bufferless client cursor surfaces as hidden instead of replacing them
  with the themed arrow, allowing browser video controls to hide the pointer
  independently of Halley's global inactivity timeout.
- Keep a centered window title at the titlebar's true geometric center,
  regardless of window-control placement or the pin badge.
- Size compositor-owned text textures from the rasterized glyph bounds so the
  final glyph remains visible, including in Cluster Composer instructions.

## [v0.6.1] - 2026-08-28

### Changed
- Render mapped Alt-Tab and Apogee previews directly from client surface trees
  instead of repeatedly capturing full-window textures. Cached textures remain
  as the fallback for collapsed or temporarily unmapped windows.
- Drive every visible live preview from its home output's native presentation
  cadence. Apogee redraws stay local to the output containing the card, while
  mirrored Alt-Tab cards invalidate every output on which they are visible.

### Fixed
- Make ancillary-data socket lengths compile on both glibc and musl by
  converting through the platform field types and keeping control-message
  arithmetic in `usize`.
- Blend fullscreen entry correctly for translucent clients that do not
  advertise opaque regions, rather than holding the outgoing frame for the
  entire transition.
- Preserve windowed and maximized restore endpoints across client fullscreen,
  compositor fullscreen, maximize, and rapid repeated transitions.
- Keep compositor-owned `Mod+F` presentation protocol-windowed so a later
  client fullscreen request produces the state edge applications need to
  reflow nested content, including fullscreen video on secondary outputs.
- Send frame callbacks to every visible Alt-Tab entry, not only the centered
  selection, eliminating the heavy lag on non-focused cards and mixed-refresh
  multi-monitor setups.
- Assign a fresh damage identity whenever a cached preview texture is replaced,
  preventing stale hover rectangles and square corruption in Apogee.
- Route modal keyboard releases so modifiers pressed before Apogee opened are
  released to the client while releases for intercepted keys remain suppressed,
  preventing stuck modifiers and broken typing after closing the overview.
- Clip live and cached Alt-Tab, Apogee, and hover-preview content with the
  overlay card radius in output pixels so texture corners match their borders.

## [v0.6.0] - 2026-08-27

### Added
- Ship the rewritten Smithay compositor with native tty/DRM and nested winit
  backends, per-output frame scheduling, direct scanout, VRR-aware presentation,
  writable output management, gamma control, screencopy, and idle inhibition.
- Restore Halley's spatial field model: independent output cameras, zoom and
  pan, collapsible landmark nodes, Bearings navigation, directional focus,
  the Alt-Tab carousel, and the live multi-monitor Apogee overview.
- Restore clusters as a compositor-owned registry with tiling and stacking
  workspaces, overflow, animated creation and reflow, draggable cores, bloom
  joining, floating members, cross-output movement, and CLI/API controls.
- Add native XWayland lifecycle and presentation policy, including ICCCM/EWMH
  integration, override-redirect popups, pointer constraints, relative motion,
  and animated fullscreen and close transitions.
- Add server-side titlebars, rounded window decoration, configurable shadows
  and backdrop blur, compositor backgrounds, window and layer rules, and
  opening, closing, maximize, fullscreen, and workspace animations.
- Add interactive screenshots, a native ScreenCast/Screenshot portal backend,
  DMA-BUF capture, a source chooser, the public `halley-api` crate, `halleyctl`,
  and the ported Halley Lift launcher.
- Add complete Rune configuration for outputs, input devices and gestures,
  keybinds and repeat policy, cursor behavior, effects, animations, nodes,
  clusters, backgrounds, rules, environment, and autostart.

### Changed
- Replace the pre-0.6 compositor internals with explicit field, cluster,
  presentation, shell, session, backend, and renderer domains backed by the
  new `halley-core`, `halley-config`, and `halley-ipc` crates.
- Replace unversioned pre-0.6 configuration files on first launch after writing
  a backup; later 0.6 configuration additions continue to use versioned
  backfill and migration.
- Keep Gamescope integration outside Halley. Launchers may invoke Gamescope
  directly when desired, but it is not part of the compositor or CLI surface.
- Publish the workspace license and package metadata, vendor the default config
  into `halley-config`, and retain the compositor crate as unpublished while it
  follows a pinned Smithay revision.

### Fixed
- Harden window admission, focus succession, pointer constraints, popup
  placement, X11 stacking, and fullscreen ownership across native Wayland and
  XWayland clients.
- Stabilize renderer damage, cached previews, framebuffer effects, backdrop
  blur, shadows, rounded decorations, scanout fallbacks, page flips, and
  mixed-output presentation.
- Preserve geometry, stack depth, camera ownership, and interaction targets
  through maximize, fullscreen, cluster workspace, collapse, drag, resize, and
  close transitions.

## [v0.5.0] - 2026-07-01

### Added
- On first launch Halley Lift now writes a documented default config template (mirroring
  `examples/lift.rune`) to `~/.config/halley/lift.rune` when none exists; existing files are
  never overwritten.
- Add Halley Lift `colors.icon` (result-list icon tint; empty follows `accent`) and
  `colors.alt-hint` (Alt+<n> jump-label tint; empty follows `hint`) config options.
- Add Halley Lift config-editing actions for both Lift config and Halley compositor config;
  config actions now open files with `$EDITOR` in Lift's configured terminal instead of `xdg-open`.
- Add the Halley Discord community/support invite to the README.
- Add `nodes.opacity` (`0.0`–`1.0`, default `1.0`) to dim the node/core marker *body* (its
  fill) so markers recede into the field; the border ring and app icon stay fully opaque.
  Implemented via a `fill_alpha` shader uniform that only fades the fill region. Node
  backdrop blur was intentionally not added — nodes never overlap windows, so their only
  backdrop is the wallpaper; use `effects.shadows.node` for node depth instead.
- Add frosted-glass backdrop blur behind the aperture-peek clock (`aperture-peek.blur`,
  default `true`) and behind bearing chips (`bearings.blur`, default `true`). The aperture
  panel is blurred via the layer-shell path keyed on its `halley-aperture` namespace; bearing
  blur is drawn as a compositor overlay and fades in lockstep with each chip's distance fade,
  so it disappears as the node recedes. Both honour the global `effects.blur` switches.
- Add a top-level `effects:` config section for renderer-level visual effects. It holds an
  `effects.blur:` block (`enabled`, `overlays`, `windows` = `off`/`auto`/`always`, `method`,
  `radius`, `passes`, `saturation`, `noise`) and the relocated `effects.shadows:` blocks
  (window/node/overlay). Backdrop blur targets compositor overlays and client windows only
  (not nodes/node chrome). Overlays opt in via `overlays.blur`; individual windows opt in/out
  via a per-rule `blur true/false`. Resolution policy: global `effects.blur.enabled` gates
  everything; rule-level `blur false` always wins; rule-level `blur true` opts a window in even
  under `windows "off"`/`"auto"`; `auto` blurs only translucent windows. Wired into the internal
  template, bootstrap backfill, and example configs (defaults to `enabled false`).
- Add `effects.blur.layer-shell` with `off`/`auto`/`always`, enabling compositor-controlled
  backdrop blur for layer-shell clients such as launchers, notifications, and their popups.
- Add Smithay `ext-background-effect` protocol support with the blur capability advertised and
  conservative rendering integration for XDG toplevels, XDG popups, layer-shell surfaces, and
  layer-shell popups.
- Add RGBA overlay background parsing for `#rgba` and `#rrggbbaa`, so compositor overlays can
  use configured translucent backgrounds.
- Add configurable Halley Lift caret settings for visibility, width, blink timing, and
  stop-blink timing.
- Add a Halley Lift `term` search mode that runs the typed command line in the
  configured `terminal` through the user's interactive `$SHELL` (so aliases, pipes, `&&`, and
  quoting work), keeps a shell open afterward, and then closes Lift.
- Add a configurable Halley Lift `border:` block (`enabled`, `width`, `style`). `outline`
  wraps the whole app — the search bar when collapsed and the search bar plus results as one
  unit when expanded — keeping the top-corner radius continuous across the transition (top
  corners use `rounding.search`, the expanded bottom uses `rounding.panel`); `inset` keeps the
  legacy results-only border. Uses `colors.panel-border`.
- Add a Halley Lift search-bar magnifier icon: a `search-icon:` block (`enabled`, `side`
  `left`/`right`, `size`) with a `colors.search-icon` tint (empty follows `hint`). The bundled
  square SVG is rendered to an alpha mask and tinted at draw time.
- Add a dedicated Halley Lift settings glyph (bundled `settings.svg`) shown as the search-bar
  icon while the `config` search mode is active and as the row icon for config-editing results
  (Lift config / Halley config), so config entries are no longer iconless.
- Add a dedicated Halley Lift Apps-mode search glyph, alongside refreshed bundled search and
  terminal glyph strokes for clearer small-size rendering.
- Add drawn fallback glyphs for Halley Lift result rows without a raster icon: a squircle for
  nodes and a ring for `term` entries.
- Add libinput input-device customization to the `input:` config section: per-class
  `touchpad:` and `mouse:` blocks (tap-to-click, natural-scroll, disable-while-typing,
  accel speed/profile, scroll method, click method, tap-button-map, middle-emulation,
  left-handed, send-events) plus per-device override blocks under `input.devices.<name>:`
  matched against the `libinput list-devices` name. Settings apply on device hotplug and
  re-apply live on config reload; unset keys keep libinput's own defaults. Also adds an
  `input.keyboard.model` xkb key. Wired into the internal template, bootstrap backfill, and
  example configs.
- Add a native `xdg-desktop-portal-halley` ScreenCast backend with D-Bus activation,
  portal session state, PipeWire stream creation, and monitor/window source metadata.
  The compositor owns the actual source selection and frame capture through a narrow
  Halley IPC surface.
- Add compositor-paced portal screencast sessions backed by shared-memory frame files.
  Monitor streams receive full output frames, while window streams crop the selected
  live window from its host output before the portal backend publishes the PipeWire
  `Video/Source` stream.
- Add fd-passing support to the Halley IPC socket and wire portal screencast DMA-BUF
  buffer registration/render/remove requests through the compositor, allowing PipeWire
  DMA-BUF buffers to be rendered by the compositor process instead of forcing the
  shared-memory readback path.
- Add a Halley-native ScreenCast source chooser overlay for portal clients, including
  monitor picking, window picking, direct single-source selection for apps that already
  chose a type, and screenshot-style hovered-window highlighting.
- Add `halleyctl portal status` and `halleyctl portal version` diagnostics for checking
  backend discovery, compositor IPC, advertised sources, cursor modes, and versions.
- Add gesture/touch input configuration under `input.gestures`, including touchpad
  gesture passthrough, touchscreen passthrough, compositor pinch-to-zoom, configurable
  swipe bindings, Apogee swipe handling, and gesture scope/modifier controls.
- Add `halley --nested` as an explicit nested compositor launcher. It forces the winit
  backend, creates a visible host window titled `Halley`, opens a nested Wayland socket for
  clients, and avoids full-session startup behavior such as session autostart.
- Add a native `org.freedesktop.impl.portal.Screenshot` backend in
  `xdg-desktop-portal-halley`, supporting Screen, Window, and Area targets via the
  existing Halley capture overlay. Portal requests map to compositor capture modes,
  poll the capture IPC, and return a `file://` URI. `PickColor` is advertised as
  unsupported for now. GTK remains the fallback for other portal interfaces.
- Add `apogee.open-cluster-on-select` (default `true`) so selecting a cluster core in Apogee opens its
  workspace (entering it via `enter_cluster_workspace_by_core`) instead of only panning to the core.
- Surface tile-cluster overflow members in Apogee, flying in from the overflow strip with app-icon
  fallback previews, and promote a selected overflow member into the master slot (re-laying out the
  cluster and shifting the old master into overflow). Selecting any cluster workspace member in Apogee
  now promotes it to master for both tiling and stacking layouts.
- Add frosted-glass backdrop blur behind Apogee tile labels (Dual-Kawase, honouring the
  global `effects.blur` switches) so labels stay legible over the blurred window thumbnail
  behind them; the Apogee render fast path now sets up a `FrameBlurContext` for overlay chrome.
- Add arrow-key navigation in Apogee: the arrow keys move a highlighted selection across the
  window mosaic and the core rail, Enter activates it (windows fly to focus; cluster cores open
  their workspace), and Escape closes. Navigation is unified with the mouse — pressing an arrow
  warps the cursor onto the target tile so keyboard and pointer drive the same single hover/focus
  (a later mouse move continues from there) — and it crosses monitor boundaries in global screen
  space (jump to the next monitor's tiles, no wrap).
- Show a frosted name label below a hovered or keyboard-selected cluster **core** tile in Apogee
  (cores previously showed only their icon); the label stays up for the whole hover.
- Add a `center-last-focused` keybind action (default `mod+space`) that pans the
  camera back to centre on the last focused node — a quick "go back" after
  wandering the field. Wired into the internal template, bootstrap backfill, and
  example configs. The default `mod+h/j/k/l` bindings now perform free-field
  directional focus, and Apogee moves to `mod+o`.
- Add `cursor.hide-on-keyboard-nav` (default `true`): any compositor keybind and keyboard-driven
  window navigation (focus cycle, tile/stack/trail/monitor steps, and Apogee arrow keys) now hides
  the cursor image — the pointer position is preserved so focus-tracking warps keep working — and
  any real pointer activity (motion/button/axis, including inside Apogee) reveals it again.
- Map a client maximize request (e.g. a GTK title-bar maximize button) to fullscreen: edge-to-edge,
  zoom 1.0, no decorations. An app re-request never clobbers an existing fullscreen or flips its
  origin, and an app unmaximize only tears down a fullscreen that began from a client maximize — so
  an app unmaximize can never dismiss a user-initiated (Mod+F) fullscreen.
- Add cluster workspace open/close animations via a new `animations.cluster` block
  (`enabled`, `tiling.{open-duration-ms, stagger-ms, close-duration-ms}`,
  `stacking.{open-duration-ms, close-duration-ms}`). Opening cascades tiling members in
  from the left with a per-member stagger (slaves first, master last) and tunes the
  stacking card grow-in; closing captures each visible member as a shrink/fade ghost that
  glides into the core node ("suck into core"). Wired into defaults, the parser, the
  validator, bootstrap backfill, and the example configs.
- Add fullscreen support inside cluster workspaces. The `toggle-fullscreen` keybind is now
  `Global`-scoped (was `Field`, which is filtered out under cluster scopes) so `Mod+F`
  works there; when a member fullscreens, its sibling tiles hide and the fullscreen member
  grows from its visible tile rect, and exiting restores and re-lays-out the workspace.
- Auto-fullscreen game-like windows (`steam_app_*`, gamescope) on top of whatever layout they
  joined — cluster tiling or free-floating field — once their `app_id` arrives. Most games
  request `xdg_toplevel set_fullscreen` themselves; this mirrors it for the ones that don't,
  so a launched game goes fullscreen without an extra step while still joining the cluster
  like any other window.
- Draw a tinted cluster glyph on a cluster core's bearing chip instead of the app-icon
  fallback box + first letter, independent of `node-show-app-icons`.
- Add an animated background renderer with three modes: `none` (solid fill), `classic`
  (static image with fit/cover/stretch), and `field-shader` (a GLSL fragment shader
  rendered as the compositor background). Configured via `background:` (alias `gesso:`)
  with `mode`, `fit`, `intensity`, `animated`, `colour`, `accent-colour`, and `shader`.
  Animated field-shader backgrounds are per-monitor gated with startup and DPMS-wake
  grace periods and capped to ~10 FPS redraw to avoid high idle CPU.
- Add direct field rendering for normal windows via `RescaledSurfaceElement`, which maps
  the live Wayland surface tree from a stable base-geometry coordinate space into the
  current visual (zoomed) rect using corner-rounded pixel mapping. Eliminates per-window
  offscreen texture allocation for steady-state field and cluster windows.

### Changed
- Treat field node/core markers as fixed landmarks in passive (idle/zoom) overlap resolution:
  neighbouring windows now yield around a marker instead of the marker being pushed aside. A
  marker boxed between two windows used to have nowhere to go and ended up overlapped (most
  visible when zooming out, where each marker's keep-out gap grows in screen-constant space);
  windows now spread to keep its gap clear. Pinning a node is no longer required to make it a
  landmark — it now only affects drag-carry behaviour.
- Maximize and fullscreen are now mutually exclusive per monitor: entering fullscreen aborts any
  active maximize session on that monitor, and maximizing a window exits any active fullscreen on
  it. Previously the two could coexist — a maximize session was preserved underneath fullscreen so
  a maximized window returned from fullscreen still maximized (and maximizing was blocked while
  fullscreen). Cross-window maximization on the same monitor now exits the other window's
  fullscreen too.
- Animate the Alt+Tab focus-cycle switcher with a quick open fade/scale and smooth carousel-style
  card motion between selections, while keeping the existing bounded snapshot prewarm behavior.
- Open Apogee on every active monitor at once, with each monitor showing only its own windows and
  cluster cores, and close all monitor views together when selecting a target.
- Apogee now always renders the field overview, even when a cluster workspace is open. Previously
  opening Apogee over an opened cluster expanded the cluster's member tiles into the mosaic (a
  workspace view); the opened cluster is now shown collapsed as a single core icon while the
  regular field windows hidden behind the workspace reappear at their field positions. The
  per-window "select a cluster member in Apogee to promote it to master" behaviour has been
  removed along with it, since cluster members are no longer surfaced as Apogee tiles.
- Apogee cluster cores now always show their label beneath the icon. Hovering or
  keyboard-focusing a core dissolves the icon away in place and expands the tile into a
  small live window into that cluster: each member's real offscreen thumbnail is laid out
  just like the cluster's workspace (master + stack for tiling, layered cards for stacking,
  with a "+N" tail for overflow). The Apogee core band grew slightly to reserve room for the
  expanded viewport, so the window mosaic starts lower and the hovered cluster expands in
  place rather than as a detached popover. Member textures are kept warm, so collapsed
  clusters preview immediately.
- Rework Apogee preview capture so each active monitor fills missing snapshots in small batches,
  prioritizes the hovered live preview, and rate-limits live refreshes to keep the overview
  responsive with many windows.
- Treat touchpad finger scrolling as high-resolution input: compositor wheel bindings now use an
  accumulated threshold instead of firing on every tiny delta, while two-finger scroll over empty
  field space pans smoothly on both axes without adding gesture handling yet.
- Animate compositor fullscreen exits back to the restored window geometry, using the existing
  fullscreen animation settings and skipping soft-suspend/fullscreen-preservation paths.
- Make camera zoom inertial, like a powered lens. Instead of easing to a fresh target on every
  press, each zoom input injects velocity in log(view-size) space: repeating in the same
  direction stacks velocity into an accelerating ramp, the opposite direction bleeds it off, and
  friction coasts it to a smooth stop. A single press still travels ~one `field.zoom.step`, and
  `field.zoom.smooth-rate` now doubles as the glide friction (higher = snappier, lower = longer
  sweep). `field.zoom.smooth false` keeps instant jumps.
- Move window/node/overlay shadows out of `decorations:` into the new `effects.shadows:` block;
  `decorations:` now holds only compositor chrome (borders, secondary border, resize-using-border).
  Legacy `decorations.shadows` configs are no longer parsed: the loader reports
  `decorations.shadows has moved to effects.shadows`, and the config auto-updater relocates an
  existing `decorations.shadows` block (preserving customized values) into `effects.shadows` on
  reload.
- Rename Halley Lift (`halley-lift`) across the workspace, launcher layer
  namespace, command bindings, README, and lockfile while preserving the command-palette
  implementation. The first-party launcher binding now behaves like a toggle: pressing the
  bound command closes an existing Lift overlay instead of racing a second instance, and
  compositor keybinds dismiss the focused Lift layer fuzzel-style.
- Rename the Aperture binary from `aperture` to `halley-aperture` for consistency with the
  other first-party tools.
- Clean up compositor startup ownership so backend selection happens before fixed IPC
  initialization. TTY/session instances own `/run/user/$UID/halley/halley.sock`; nested winit
  instances no longer create or replace that session IPC socket. `halley --session` now runs
  the TTY/session path directly instead of setting `HALLEY_WL_BACKEND=tty` internally, and IPC
  startup refuses to replace a live socket while still removing stale refused sockets.
- Treat the winit backend as nested by default: create the host winit window before creating
  the nested Wayland socket, skip session `autostart.once` commands on startup, skip reload
  autostart commands on winit config reloads, and log when physical libinput settings are
  configured on winit where the host compositor owns the devices.
- Decode Halley Lift result icons on a background worker thread and persist the resolved icon path index under `$XDG_CACHE_HOME/halley/lift-icons`, so icons no longer block the UI thread while decoding and warm launches skip the icon-directory walk entirely (the index is ready before the first draw on subsequent launches).
- Split TTY output/layout helpers and TTY frame-clock/presentation helpers out of
  `backend/tty/mod.rs` into dedicated modules, reducing the monolithic TTY backend while
  preserving behavior.
- Rework backdrop blur rendering around z-ordered framebuffer capture. Each blurred window,
  layer-shell surface, popup, or compositor overlay now captures the framebuffer immediately before
  drawing its blur patch instead of using a stale global below-window snapshot.
- Render layer-shell blur through an alpha-mask pass so transparent client pixels and rounded
  client shapes cut out the blurred backdrop correctly.
- Track compositor-keybind fullscreen separately from client-requested fullscreen so user-keybind
  fullscreen windows can blur when policy requests it while game-like, gamescope, browser-video,
  and client-requested fullscreen surfaces remain excluded.
- Add configurable raise animation triggering via `animations.raise.trigger "always"` or
  `"overlap"`.
- Prefer Halley's native ScreenCast portal backend in packaged portal configuration instead
  of `xdg-desktop-portal-wlr`, while leaving GTK as the default fallback backend for other
  portal interfaces.
- Add an opportunistic DMA-BUF ScreenCast render path for PipeWire buffers that are already
  delivered as DMA-BUFs, while keeping mapped shared-memory buffers as the default-compatible
  path for OBS, Discord, and PipeWire setups that do not expose suitable DMA-BUF buffers.
- Make `halley-session` start and wait on the systemd user `halley.service` when available,
  so `graphical-session.target`, desktop autostart, and portal services come up correctly
  under display managers.
- Start the compositor-side package track at `0.5.0` for the main compositor, Wayland backend,
  config, IPC, CLI, and capture crates, while keeping `halley-api` on its independent track,
  pinning `halley-core` at `0.4.0`, and leaving `halley-lift`, `halley-aperture`, and
  `halley-portal` on their existing `0.1.0` package tracks.
- Use DRM cursor-plane scanout for TTY composed frames on single-GPU, untransformed outputs when
  available, keeping software cursor rendering for winit, portal captures, transformed outputs,
  multi-GPU outputs, or `HALLEY_DISABLE_CURSOR_PLANE=1`. Cursor elements are submitted as
  `Kind::Cursor` so Smithay can use hardware cursor planes and fall back to primary-plane
  composition if the plane rejects the cursor.
- Add configurable multi-finger hold gesture bindings (`hold-3`, `hold-4`, etc.) under
  `input.gestures`, reusing existing compositor gesture action names. Hold bindings are routed
  through libinput's hold gesture and respect the same `compositor-scope` and gesture modifier
  rules as swipe bindings. Client passthrough is preserved when no matching hold binding exists.
- Restore the pre-fullscreen camera zoom/center on genuine fullscreen exit.
- Improve resize-by-border interaction with a minimum edge grab band, hover resize handles, and
  plain left-press edge resize/release behavior.
- Polish Apogee hovered live-preview feedback with an accent label and transparent focus ring.
- Cap gesture-driven Apogee open scrub speed so hard four-finger flicks still commit the overview
  but no longer visually snap the open animation faster than the configured interaction can read.
- Defer Apogee selection activation until the close animation finishes so the desktop doesn't
  mutate underneath the fading overlay. Maximized and fullscreen windows no longer flash or
  displace when selected from the overview: the close animation flies back to the actual
  presentation visual rect instead of the stale windowed field position.
- Move the "Open Lift config" and "Open Halley config" entries out of the Halley Lift Actions
  mode and into the Config mode only (where they already existed). Actions now exposes just
  "Reload Halley config"; both open-config entries remain reachable from the default General
  search via the Config provider.
- Flatten the compositor's `*Controller` wrapper structs (ClusterSystem, ClusterRead, ClusterMutation,
  FocusSystem, FocusState, FocusCycle, FocusDecay, FocusTrail, Fullscreen, ExitConfirm, Runtime,
  SpawnReveal, Screenshot, Camera) into free functions taking `&Halley`/`&mut Halley`, and trim the
  thin one-line `root.rs` facade methods that only delegated to those functions, removing the last dead
  code (unused `FullscreenCtx`, empty `debug_dump`) and clearing workspace-wide warnings. Pure
  mechanical transform; no behavior changes.
- Fullscreen windows now grow and shrink in place, centred on the window's own position, with
  the monitor camera easing to centre on the window and zoom to 1.0 together. The old behaviour
  snapped the zoom to 1.0 about the (often off-window) camera centre, shoving every windowed node
  behind it sideways by the zoom delta; the steady-state fullscreen rect also anchors on the node
  centre now, so there is no jump when the grow/shrink animation expires mid-camera-ease.
- Narrow config-reload texture invalidation: offscreen window textures are rebuilt only when the
  baked border-corner radius actually changes (including crossing 0, which toggles the geometry
  clip), not whenever the whole `decorations` block differs. Border sizes/colours, shadows and
  blur are drawn live per frame, so a colour-only theme reload no longer flushes every window's
  offscreen texture.
- Drag-and-drop now always raises the dropped window to the front, independent of
  `input.raise-on-click`, so a window dropped over peers on another monitor no longer lands
  behind them.
- Bar maximize for any cluster member — collapsed under a core or laid out in an active
  workspace — since it conflicts with the cluster's own tiling/stacking session. A maximized
  window joining a cluster drops its maximize session first, and a client maximize request
  (e.g. a GTK title-bar button) on a cluster member is silently ignored rather than mapped
  to fullscreen.
- Smooth the fullscreen resume-from-soft-suspend re-centre: the camera no longer snaps to
  the saved centre, instead easing there in lockstep with the re-zoom for a grow-in-place
  (off the active monitor restores directly).
- Replace inlined `ease_in_out_cubic` curve bodies with the shared
  `crate::animation::ease_in_out_cubic` helper and extract `FULLSCREEN_MIN_W`/`H` constants
  (no behavior change).
- Replace the tile-track-based reflow hold with an independent three-phase material-bridge
  handoff for tiled cluster reflows. When a slave is promoted to master or a remaining slave
  expands into a closed sibling's space, the compositor now: (1) **travels** the old-size
  material body (rounded fill, blur, border, shadow — no client pixels) from the old slot to
  the target area over ~200ms; (2) **expands** the material from old size to target size over
  ~150ms; (3) after a 45ms hold, **reveals** the real target-size client content via a
  non-linear 175ms crossfade (texture eases in, bridge lingers then fades out). Real client
  content is fully suppressed until the client has committed the target-size buffer — no
  stretched textures, no missing bottom halves, no abrupt size snaps.
- Enable EGL hardware acceleration for Wayland clients by binding the compositor's EGL
  display to the Wayland display via `bind_wl_display` in both the TTY/DRM and winit
  backends. This creates the `wl_drm` global and calls `eglBindWaylandDisplayWL`, which
  Mesa's client-side EGL Wayland platform requires. Without it, GPU-accelerated clients
  (Qt/EGL apps such as Quickshell, GL applications, Electron) could not create EGL
  surfaces and crashed with `EGL_BAD_DISPLAY` / `EGL_BAD_SURFACE`; only software
  (`wl_shm`) rendering worked. Requires Smithay's `use_system_lib` feature, now enabled.
- Cover-crop (object-fit: cover) the offscreen texture to the destination aspect
  ratio during tiled cluster reflow transitions, preventing texture squish when
  the animated box's aspect differs from the capture. Only active during tile
  transitions; steady-state rendering keeps the plain fill.
- Render normal field and cluster top-level windows directly via live surface elements
  instead of through per-window offscreen textures. Opacity below 1.0 renders direct
  via alpha, and window backdrop blur renders as direct framebuffer blur patches drawn
  immediately before each window's surface elements. Active resize uses the same live
  direct path. Per-window offscreen is now limited to semantic transitions (tile reflow,
  stack cycle, open animation), close/suck ghosts, Apogee/Alt+Tab previews, hover preview
  cards, and capture/screenshot paths.
- World-anchor close-animation ghosts by capturing the camera center at animation start
  and re-projecting baked screen geometry against the live camera each frame, so ghosts
  stay anchored to their world position during camera pan instead of sliding with the
  screen. Node close markers are captured as screen-local coordinates at close time.
- Keyboard launches now latch to the compositor's `primary_interaction_focus` monitor
  first, then the Wayland keyboard focus surface monitor (walking parent surfaces), then
  `focused_monitor` as fallback. `pending_spawn_monitor` survives focus/interaction churn
  until the next toplevel consumes it, so field-jump keybind spawns land on the focused
  monitor instead of the stale cursor monitor.
- Keep the cursor visible during zoom keybinds (zoom is spatial, not keyboard navigation)
  and show directional `ZoomIn`/`ZoomOut` cursor icons. Zoom keybinds use the current
  interaction monitor so mouse monitor switching mid-zoom keeps working.
- Keep close-animation snapshots warm at compositor close-request time, but play the
  close ghost only when the client actually destroys the surface. This avoids a
  request-time ghost expiring while a slow client is still alive and then replaying a
  second ghost at destroy time. Close snapshot prewarm is limited to focused/keyboard
  close candidates instead of all visible windows.
- Remove raw `hover_node` and `overlay_hover_target` as permanent animation-redraw
  triggers from the TTY scheduler. Hover animations still start on pointer-motion redraw
  requests, but settled hover no longer forces continuous vblank redraw. Hover preview
  activity is gated to "mix is moving" only.
- Compute per-monitor camera smoothing activity from each monitor's own saved camera state
  rather than only the current monitor's live viewport, so a non-current monitor caught
  mid-zoom continues settling (and repainting) instead of freezing when the pointer leaves.
- Stop the aggressive DPMS-wake `reset_buffers()` call that slowed monitor recovery; keep
  stale composed-frame cache eviction on DPMS wake.

### Fixed
- Fix window-parented XDG popups (e.g. Firefox context menus, nested menus) staying visually
  at 1.0 zoom and mis-hit-testing when the field camera is zoomed out. Popup origin/transform
  math is now shared between the render and focus paths, and popups are routed through the
  offscreen-texture composition path whenever their scale differs from 1.0 so they scale with
  the camera instead of being drawn as unscaled live surface elements.
- Fix Steam's pinned notification popups (install-complete, etc.) staying visually at 1.0 when
  zooming out. They keep their pan-immune monitor anchor but now apply camera zoom to both size
  and displacement.
- Fix the animated field-shader background (e.g. the builtin space shader) stuttering on empty or
  non-current monitors. The animation-redraw gate was restricted to the current monitor and the
  frame cadence was throttled to ~10 FPS, so an idle second monitor's background only advanced
  on unrelated redraws. Both restrictions are removed; startup and DPMS-wake grace pauses are
  preserved.
- Smooth the maximize↔fullscreen transitions, which flashed: switching between the two modes
  tore the outgoing mode down (snapping the window to its small windowed size) before the
  incoming mode's grow animation started. Each direction now captures the outgoing window's
  on-screen rect (the maximized rect when fullscreening, the full-screen rect when maximizing)
  and eases from it, so the window grows/shrinks directly between maximized and full-screen
  with no intermediate snap.
- Fix a window staying stuck at maximized size after a `maximize → fullscreen → maximize →
  unmaximize` sequence. Exiting fullscreen straight into a maximize re-snapshotted the size
  from the still-stale fullscreen/maximized surface geometry, so unmaximize "restored" to that
  size. `restore_fullscreen_snapshot` now pins the restored windowed size into the node's
  `resize_footprint` *after* the footprint sync (the sync was clearing the value the prior fix
  set), so the re-maximize snapshots the true windowed size before the client commits its
  resize.
- Keep live-rendered fullscreen and maximize exit shrinks visually in sync with their
  compositor borders. With direct field rendering, GTK/Qt/Firefox could commit the smaller
  restored buffer while the border was still animating, making the inner texture shrink ahead
  of the frame. Halley now keeps the client at the old fullscreen/maximized size through the
  visual shrink, sends the windowed configure when the shrink lands, and holds the visual rect
  until the client commits (or a 250 ms safety timeout).
- Ease the camera back on animated cluster-member fullscreen exits instead of snapping it
  synchronously. The survivor reflow is deferred until the shrink settle lands, so the camera
  pan finishes before the tiles re-lay out — avoiding the old "slides from left, stops partway"
  race between the pan and the reflow.
- `toggle-fullscreen` now prefers a focused overlay window stacked above a fullscreen window on
  the same monitor, so the keybind swaps the overlay into fullscreen rather than redundantly
  toggling the fullscreen window underneath.
- Include fullscreen and maximized nodes in the close-animation snapshot prewarm set and allow
  explicitly requested prewarms through visual shrink animations, so exit/close snapshots are
  ready when the transition needs them.
- Stop runaway key repeat (e.g. Enter repeating forever in a terminal after first opening a
  cluster) for good, with a general guard instead of another per-case patch: physical key
  state is now tracked and, after every key event, any key still forwarded to a client as
  pressed but no longer physically held is released (`reconcile_forwarded_keys`). This covers
  modal/overlay interactions that begin and end on the same surface, async opens, and deferred
  focus to freshly-revealed windows — paths the previous focus-change-only flush missed.
  Genuine key-holds and held modifiers are unaffected, and popup-grab focus now routes through
  the same focus choke point.
- Fix corrupt first-fullscreen rendering of XWayland windows (e.g. Steam) where the live surface
  was blown up so only its top-left corner filled the screen until you toggled fullscreen again.
  A fullscreen surface's render geometry is now derived from its live buffer rather than the cached
  xdg window-geometry, which can lag the buffer right after the client goes fullscreen and made the
  render scale come out far too large. Routed through one `render_window_geometry_for_node` helper
  shared by the field, offscreen-compose, and close-capture paths (Apogee/Alt+Tab previews already
  handled this).
- Stop field node/core markers from being hidden underneath windows. Markers are screen-space
  constant (readable at every zoom) and now draw above window bodies and borders — but below
  popups, overlay HUD, and their own hover labels — so a window grown over a marker can no longer
  occlude it.
- Ensure client-side fullscreen requests still send the xdg fullscreen configure when the window
  was already fullscreened by a Halley keybind, so client fullscreen buttons map cleanly onto
  Halley's fullscreen state.
- Remove the oversized pale proxy marker during collapsed-node field drags, and snap released
  collapsed nodes back to marker animation state to avoid a large white flash.
- Use an Apogee-specific render fast path while the overview is active: skip hidden field window
  rendering, keep background/bottom layer surfaces visible behind the dim, and draw Aperture above
  Apogee in minimal mode.
- Keep Aperture promoted above Apogee regardless of which layer-shell layer it uses.
- Restore Aperture visibility in the Apogee fast path by drawing non-Aperture background/bottom
  layers below Apogee, then promoting Aperture-only layer-shell surfaces above the overview so the
  minimal tab remains visible.
- Pin Steam client notification popups to the monitor output instead of letting them track spatial
  camera pan/zoom, while leaving ordinary window-parented context menus attached to their parent
  windows.
- Crop cached Alt+Tab/Apogee/hover preview textures to the real window aspect before fitting them,
  and remap rounded-texture shader coordinates for cropped sources, avoiding square Firefox/GTK
  thumbnails or square preview corners when their surface-tree cache is padded.
- Capture collapsed surface-node previews for Apogee instead of leaving their card bodies black.
- Keep a dropped window fixed at its exact release point while overlap resolution pushes neighboring
  windows aside, avoiding a post-drop snap of the window being moved.
- Render collapsed surface nodes in Apogee using the original window preview aspect/weight instead
  of the collapsed marker footprint, so they match the shape they had before collapsing.
- Keep a window raised after you resize it instead of snapping it back behind whatever it was
  under. Resizing an occluded window now lifts it forward and *commits* that position on release
  (using the same persistent overlap order as `raise-on-click`), rather than only floating it on
  top for the duration of the drag. Honors the `input.raise-on-click` policy: with it off, the
  window still returns to its stack position once the resize settles.
- Keep a monitor's zoom animation easing to completion when the pointer crosses to another
  monitor mid-zoom. Previously only the active monitor's camera was ticked, so a monitor caught
  mid-zoom would freeze on screen and only resume when the pointer returned; every monitor's
  camera now settles (and keeps repainting until it does), independent of pointer focus.
- Let plain `halley` launched from inside Halley auto-select the nested winit backend by
  removing inherited `HALLEY_WL_BACKEND` from spawned app environments. This keeps the session
  wrapper explicit while preventing spawned nested compositors from being forced back into the
  TTY path.
- Stop forcing `SDL_VIDEODRIVER=wayland` for spawned applications so older SDL/Unity games can
  fall back to X11/Xwayland when their native Wayland path fails.
- Advertise the canonical/main TTY output first so Xwayland/XRandR sees the intended primary
  output ordering for monitor selection.
- Keep the Xwayland RandR primary output synced to the active cursor monitor and advertise complete
  `wl_output` mode, scale, transform, and preferred-surface state before clients bind, so SDL/Unity
  Xwayland games pick the correct monitor and resolution at startup.
- Make winit/nested input-device configuration behavior explicit: `input.touchpad`,
  `input.mouse`, and `input.devices` are applied on the TTY backend that owns libinput devices,
  and winit now warns instead of silently appearing to ignore those settings.
- Keep the Halley Lift result highlight on the first entry while typing, so filtering a query no longer leaves the selection stranded on whatever row the mouse last hovered; the highlight only follows the pointer again once it is physically moved over a different entry.
- Eliminate Halley Lift icon load stalls where some icons appeared instantly while others took seconds, by removing the per-request recursive icon-directory walk that ran on the UI thread before the icon index was ready.
- Fix backdrop blur shader coordinate mapping so rounded and masked blur patches sample local
  surface coordinates correctly on non-origin surfaces.
- Prevent blur render failures from aborting the whole frame by logging and skipping the failed
  blur patch for that frame.
- Allocate blur resources for overlay-only frames so built-in compositor overlays can blur even
  when no client window blur is active.
- Blur raw cluster overlay primitives such as bloom tokens and join-affordance circles that bypass
  the shared overlay chip renderer.
- Fix Halley Lift caret placement so trailing spaces advance the caret immediately and empty input
  still shows the caret.
- Fix native ScreenCast startup by creating screencast SHM files with read/write mappings,
  retaining PipeWire stream listeners for the session lifetime, activating streams after
  connect, and writing buffers through PipeWire's chunk/data APIs so portal consumers receive
  live frames instead of black previews.
- Track PipeWire ScreenCast stream state through compositor IPC, without treating the initial
  `Paused` startup state as a signal to stop producing frames for portal consumers.
- Align the crates.io v0.4 API surface by correcting package metadata and removing stale Gamescope
  config exports from the public config crate.
- Tighten the portal source chooser visuals by removing excess mode-bar padding and matching
  the screenshot overlay's single hovered-window highlight behavior during window selection.
- Place window-parented XDG popups within their parent window's monitor, preventing context menus
  and dropdowns from being constrained by another active monitor.
- Fix Halley Lift cluster creation so the cluster-mode search text is only used for filtering,
  not as the cluster name; Lift-created clusters now keep the compositor's default cluster naming
  behavior unless a real name is submitted.
- Stage app windows launched for a Halley Lift cluster inside the pending cluster build instead of
  letting them enter the normal field lifecycle first. Staged windows skip normal reveal, raise,
  overlap, spawn animation, and render collection paths until they are either absorbed into the
  final cluster or intentionally released.
- Prevent already-open matching apps such as Firefox from being mistaken for newly launched Lift
  cluster members when their app identity refreshes; only windows created as staged candidates for
  the pending Lift build can satisfy app-launch slots.
- Keep Lift-launched cluster members hidden through final cluster creation and collapse, removing
  the standalone field-window flash before the collapsed cluster core appears.
- Block compositor pan/zoom gestures and keyboard zoom actions while cluster mode or an active
  cluster workspace is in control, keeping cluster interactions from moving the field underneath
  the cluster UI.
- Preserve the node icon fade timer when re-snapping an animation track to its current state (as
  drag release does), so the node icon no longer flashes off and back on at the release point.
- Stop raising the just-dropped window on drag release and clear hover state at release, removing
  the residual marker flash; collapsed-node drags no longer borrow the active-window static lock,
  so they do not push neighbouring windows aside on drop.
- Flush stale forwarded (non-modifier) keys on every keyboard focus change through a single
  `set_keyboard_focus` choke point, so the newly focused surface can no longer inherit a stuck key
  from a dead layer-shell launcher, dismissed screenshot/portal overlay, or session-lock transition
  and start repeating it forever. Modifiers are preserved so held Ctrl/Alt/Shift/Super carry across
  the handoff.
- Clear stale modal key-traps on portal chooser teardown so a dismissed screenshot/portal source chooser
  can no longer leave a trapped Enter that repeats forever in the next focused client. The chooser's
  `modal_release_keys` and `forwarded_pressed_keys` are now cleared in `finish_modal_capture`, the single
  choke point every chooser exit (cancel, selected, cancelled) reaches; the redundant open-time Enter
  pre-trap is dropped since `begin_modal_keyboard_capture` already routes through `set_keyboard_focus`.
- Selecting a maximized window in Apogee no longer leaves it off-centre on return (the reveal pan is
  skipped for the monitor's maximize target), closing Apogee without a selection no longer flashes the
  wrong window z-order (each monitor's tiles are reordered to the live desktop draw order before
  fly-back), and selecting a cluster core now opens its workspace via `apogee.open-cluster-on-select`.
- Resolve a Lift-created cluster core dropping on top of a window by running overlap resolution
  immediately in `finish_lift_finalized_cluster` so the core slides clear, and stop selecting a cluster
  member in Apogee from shifting the whole cluster off-centre by skipping the reveal pan when the monitor
  has an active cluster workspace.
- Collapse a cluster core's open bloom when grabbing it to drag, so the bloom no longer stays fanned out
  while the drag does nothing; covers the plain press-to-drag-threshold path in addition to the drag/move
  binding paths that already collapsed it.
- Give Apogee core tiles the same look as normal core nodes: themed cluster fill colour (honouring
  `node_background_color`) and a 5px themed border ring (honouring `node_border_color_*`), plus a hover
  ring driven by new `apogee_hover_node` state. A Lift-created core now also slides clear of windows using
  the animated landmark push instead of a trapped-landmark teleport.
- Keep the outgoing stack member rendering during a forward (Next) stack cycle so it flies out to the
  left instead of vanishing. The stack-transition pose/membership is now computed before the visibility
  gate, letting the departing top render through its transition even after the relayout marks it hidden;
  Prev (whose incoming top becomes visible) already animated correctly.
- Stop reloading config from resetting an active cluster workspace to its default layout. The reload
  path now sets a one-shot `skip_next_cluster_relayout` flag that the next maintenance tick consumes,
  suppressing the tiling re-layout that normally fires on maintenance (preserving manual member
  positions) while leaving all other maintenance work and legitimate re-layouts (cluster entry, member
  add, overflow animations) unaffected.
- Capture real previews for fullscreen and game windows in Apogee and the Alt+Tab focus-cycle
  switcher instead of falling back to the app icon. The immersive fullscreen/game lock is released
  while Apogee is open and during an Alt+Tab cycle (the window is composited, off direct scanout),
  so its surface is sampleable; the per-node fullscreen skip has been dropped from the
  apogee/focus-cycle prewarm and preview paths.
- Deliver a press landing on an overflowing popup (e.g. a context menu spilling past its parent
  window) to the popup without also raising or focusing the toplevel beneath it. The window-side
  raise/drag/resize path is now skipped when a popup is under the pointer.
- Stop field hover-focus and window drags from yanking a soft-suspended fullscreen session (a game
  you alt+tabbed away from) back to fullscreen just by moving the pointer into its windowed area;
  only a deliberate click, alt+tab, or Apogee pick resumes it.
- Fix a back window's border bleeding over a front window when more than one window sits above a
  fullscreen surface. Above-fullscreen windows now render as atomic per-window stack units (content
  + border together, sorted by draw order) instead of a flat batched-content-then-batched-borders
  pass.
- Stop a minimizing/collapse-to-node window from flashing to the front: it now shrinks behind the
  live windows it was stacked under. Field node/core markers likewise draw beneath live windows so
  a collapsing window can't momentarily hide its target marker.
- Fix the first `Mod+Enter` in a freshly-created cluster doing nothing: the cluster-name prompt's
  confirm path trapped the key release but left the key in `intercepted_keys`, swallowing the next
  compositor keybind on the same key until a later release freed it.
- Fix the fullscreen toggle wedging a corrupt second session after a soft-suspend (alt-tab away):
  the toggle now uses the active-OR-suspended session predicate so it always exits a fullscreen
  you're in.
- Fix dangling, unexitable fullscreen state when a fullscreen cluster member is collapsed or
  minimized — fullscreen is now torn down before the workspace collapses.
- Fix a dropped tiled cluster member glitching into place: the cluster layout now owns the dropped
  window's final position (carry authority cleared before re-layout, release-position static lock
  skipped for tiled members), mirroring the keybind-move path.
- Fix a stale shrink-ghost texture lingering over the window that grows to fill a closed tiled
  cluster member's slot (most visible when the master closes) — the reflow now carries the
  transition.
- Fix the "zoom stretch" during a tiled cluster reflow: a size change is never deferred, so the
  offscreen cache rebuilds at the live buffer size and fills the new slot crisply, and a tile
  transition with no warm cache renders the live surface at the transition pose instead of leaving
  the cluster looking empty on open.
- Reject tiny or empty client cursor surfaces (e.g. a broken 1×1 `wl_surface` set as the pointer
  cursor) and fall back to the themed default pointer, eliminating a stray square cursor artifact
  most visible near terminal text inputs.
- Fix remaining flashes and abrupt size snaps during tiled cluster reflows (slave-to-master
  promotion, slave-close expansion) by routing all reflow visuals through the material-bridge
  handoff instead of sharing the tile animation track with real content. The handoff is a fully
  independent state — real window content is hidden entirely during travel and expand, and only
  appears via a non-linear crossfade during reveal, so stale client pixels are never scaled or
  snapped into the new slot.
- Fix hover-focus (`input.focus-mode "hover"`) being permanently disabled when a persistent
  layer-shell client such as Quickshell/Noctalia was running. Halley previously blocked
  hover-focus whenever *any* layer-shell surface held keyboard focus or was hit by the
  pointer, treating persistent shells the same as modal launchers. Layer surfaces are now
  classified: only modal roles (the Lift launcher, `KeyboardInteractivity::Exclusive`, session
  lock) block hover-focus; `OnDemand` persistent shells do not, so moving the mouse over
  windows correctly focuses them even while a panel or bar has keyboard focus.
- Fix GPU-accelerated Wayland clients (Quickshell, Qt/EGL apps) crashing under Halley with
  `EGL_BAD_DISPLAY` / `EGL_BAD_SURFACE` because the compositor never bound its EGL display
  to the Wayland display, so Mesa's EGL Wayland platform had no server-side `wl_drm`
  infrastructure. The TTY and winit backends now call `bind_wl_display` at startup.
- Make same-layer layer-shell placement deterministic: exclusive-zone surfaces (e.g. a
  reserved bar) now establish their reservation before non-exclusive decorative surfaces on
  the same layer, so split-shell UIs such as Quickshell place panels and decoration correctly
  instead of depending on incidental iterator order. Non-modal background layer surfaces also
  no longer swallow pointer focus meant for toplevels and the desktop. Thanks to
  @binarylinuxx (#148).
- Maximize and fullscreen camera zoom now eases on the same fixed `ease_in_out_cubic` as the
  window grow/shrink instead of the exponential zoom smoothing, whose asymptotic tail made
  the grow/shrink visibly "stick" near the end (worse the further the zoom had to settle).
- Fix exact-fullscreen rendering filling only the top-left of the output with black margins on
  entry from a zoomed-out camera (worst on XWayland/Steam, where buffer geometry also lags):
  once the grow animation ends the live buffer is scaled to fill the output directly, instead
  of via `visual_size * cam_scale` while the camera is still easing to 1.0.
- Closing a fullscreened cluster member (e.g. surface destroy) now restores the monitor
  camera target and re-lays out the cluster workspace, matching the `Mod+F` exit path.
  Previously the camera stayed anchored on the deleted node and the subsequent re-layout
  projected surviving members offscreen.
- Fix fullscreen games (Wine/Proton/gamescope) launched inside a cluster tiling workspace
  landing *outside* the cluster layout: a window that requests fullscreen before its app_id
  resolves or before it joins the cluster is now absorbed into the active cluster as a real
  tile/stack member first, so siblings are hidden, the camera grows from its slot, and
  exiting or closing returns cleanly to the cluster. Previously the fullscreen sat outside
  the cluster and on close `restore_cluster_workspace_after_fullscreen` found no membership,
  so the workspace got "stuck".
- Suppress client fullscreen re-requests after the user explicitly exits fullscreen via the
  `Mod+F` keybind on a cluster member. Games (gamescope, SDL, Wine) frequently call
  `xdg_toplevel::set_fullscreen` immediately after the compositor un-fullscreens them,
  trapping the window back in fullscreen and making the keybind feel like it did nothing.
  The block is cleared when the user re-enters fullscreen via the keybind, and expires when
  the node leaves the active cluster context, so only automatic re-requests are affected.
- Fix the `Mod+F` keybind requiring two presses to exit fullscreen after the first cycle:
  the re-request block was only installed for `ClientRequest`-origin sessions, so after
  re-entering via the keybind (which sets `UserKeybind` origin and clears the block) a
  subsequent game re-request slipped back in. The keybind exit now always installs the
  block for active cluster members regardless of session origin.
- A client `set_fullscreen` request no longer converts a user-owned (`Mod+F`) fullscreen
  session into a client-owned one: the origin is preserved so the compositor keeps
  authority over sessions the user initiated.
- Fix survivor tiles "sliding from the left and stopping partway" when a fullscreen cluster
  member exits or closes: the fullscreen camera restore animation (a viewport pan with a
  zoom track) kept running while the cluster re-laid out, projecting tiles against a moving
  camera. For active cluster members the camera now snaps synchronously to the restored
  target and any in-flight viewport pan for that monitor is cancelled before the reflow.
- Fix the cluster top gap growing larger on every fullscreen exit: a forced work-area
  refresh on fullscreen exit/drop rewrote the active cluster's frozen `usable_viewport`
  from the current camera base, compounding the reservation offset. The forced refresh has
  been removed from both the fullscreen exit and surface-destroy paths; the active cluster
  work-area lock now stays frozen through fullscreen for the whole session.
- Fix the `Mod+F` keybind sometimes acting on the wrong cluster member instead of the
  fullscreen session node: the toggle now resolves its target by checking the monitor's
  active and then suspended fullscreen node before falling back to normal focus or the
  fullscreen focus override, so a stale monitor focus (e.g. a chat window) can no longer
  intercept the keybind.
- Closing a fullscreened cluster member now uses cluster-aware close-restore (focus the next
  cluster member) instead of the non-cluster close-restore path that could restore focus to
  a field window and re-trigger a pan.
- Stale-surface reaping (Wine/Proton/gamescope crash paths) now tears down fullscreen state
  before removing the dead node, mirroring the normal destroy path. Previously a fullscreen
  cluster member killed via the stale-surface reaper left `fullscreen_active_node` stale,
  the camera anchored on the gone window, and the cluster siblings hidden.
- Remove temporary diagnostic logging from the cleanup and spawn-rule paths that was added
  during fullscreen-cluster debugging.
- Fix high idle CPU (~4%) in tiled cluster workspaces that never settled: the tile grow-wait
  hold track was endlessly refreshing its `started_at` on every maintenance relayout and
  counted as an animation-active track, forcing continuous vblank redraw. Fixed hold tracks
  (`from == to`) no longer count as animating and repeated identical holds preserve their
  original start time.
- Fix close-animation ghosts following the camera during pan. Ghosts are now world-anchored
  by capturing the camera center at animation start and offsetting baked screen geometry by
  the camera's screen-space displacement each frame.
- Fix keyboard spawn landing on the cursor/hover monitor instead of the focused monitor
  after a field-jump keybind. `primary_interaction_focus` now wins for keyboard launches,
  and `pending_spawn_monitor` survives focus churn until the new toplevel maps.
- Fix cursor hiding during zoom keybinds. Zoom is spatial navigation, not keyboard
  navigation, so the cursor now stays visible with directional zoom cursor icons.
- Fix zoom keybinds breaking mid-zoom monitor switching by using the current interaction
  monitor instead of forcing the stale focused monitor.
- Fix settled hover permanently forcing continuous vblank redraw. Raw `hover_node` and
  `overlay_hover_target` presence no longer pin an output as animation-active; only
  actively transitioning hover mix keeps redraw alive.
- Fix DPMS wake causing slow secondary monitor recovery from an aggressive `reset_buffers()`
  call. The buffer reset is removed; only stale composed-frame cache eviction remains.
- Fix animated background causing startup delay and high idle CPU by gating per-monitor
  with startup/DPMS grace periods and capping animated redraws to ~10 FPS.

## [v0.4.0] - 2026-06-12

### Added
- Add a `mod+f` keybind that toggles compositor-initiated fullscreen on the focused window, configurable via the `toggle-fullscreen` action keyword, with bootstrap backfill and example config coverage.
- Add `halley -h` / `halley --help` output documenting config selection and session startup options.
- Add `halley -c` / `halley --config` support for selecting an explicit config file, with CLI config taking precedence over `HALLEY_WL_CONFIG`.
- Add numeric `opacity` window-rule support using a `0.0` through `1.0` scale, applying matched opacity to window content, borders, shadows, popups, badges, close snapshots, and captures while blocking direct scanout for translucent windows.
- Add optional `width` and `height` window-rule keys for fixed initial sizes on matched windows.
- Add configurable fullscreen entry animation via `animations.fullscreen`, including bootstrap migration and example config coverage, so browser videos such as YouTube tween into fullscreen instead of snapping.
- Add an Aperture `Minimal` mode across IPC, compositor status, and the standalone clock so maximized windows and tiled cluster workspaces can use a compact top tab instead of the larger collapsed clock.
- Add `HALLEY_WL_PERF`-gated slow-frame and cluster-workspace entry timing logs for diagnosing render hitches without hot-path timestamp overhead when disabled.
- Add a `debug:` config section with `overlay-fps` and `show-ring-when-resizing` toggles, including a legible top-left FPS HUD and control over focus-ring config-change previews.
- Add Halley Lift, a standalone command palette for apps, nodes, clusters, actions, and config search, with mode prefixes, configurable UI, and cluster draft handoff support.
- Add a Halley Lift `terminal` config key for launching `.desktop` apps that require a terminal.
- Add first-class Gamescope integration through a top-level `gamescope:` config section, including global defaults, repeated per-game profiles, and per-game opt-outs, wired through `halleyctl gamescope run -- <command>` for use in Steam launch options.
- Add automatic Gamescope resolution selection from the selected Halley viewport (`monitor` selector `focused`/`cursor`/`primary`/connector), so matching games launch with monitor-sized output and game dimensions by default.
- Add clear diagnostics when Gamescope is enabled but the `gamescope` binary is unavailable, falling back to launching the game unwrapped instead of blocking it.

### Changed
- Keep `halley-session` as the recommended public full-session launcher while documenting `halley --session` as a session-wrapper, packager, and service-file flag.
- Resolve the effective Halley config path once at startup and reuse it for reload/watch behavior, with precedence of explicit config, `HALLEY_WL_CONFIG`, user config, system config, then generated user config/internal defaults.
- Freeze Aperture work-area updates for the whole field maximize session — through both the enter and restore animations — after applying the initial reservation baseline, matching cluster workspace behavior and avoiding mid-animation `usable_viewport` re-basing (and the un-maximize top-strip pop) on lower-refresh displays. The deferred-flush maintenance pass now only runs when a pending monitor is actually unlocked, so a locked session no longer re-runs the work-area refresh or invalidates the Aperture mode cache every frame.
- Resolve active-window render routing in `window::layout` with a `WindowRenderRoute` so surface collection appends shadows, borders, badges, surfaces, textures, and popups through a layout-provided route instead of repeating stack/top/fullscreen routing checks.
- Add focused `RenderState` accessors for tile animation state, overlay toast lookup, view-state retention, and render tick telemetry to reduce direct bucket access from frame, layout, cluster, overlay, and camera code.
- Move spawn reveal pan state and immediate activation paths behind named `SpawnRevealController` capability methods, reducing direct spawn-state manipulation in the reveal flow without changing placement behavior.
- Split toplevel-destroy surface lifecycle handling into focused fact collection, input/focus cleanup, close-restore planning, and restore application helpers while preserving existing teardown behavior.
- Split `RenderState` into cohesive view, overlay, window-animation, telemetry, cache, and GPU buckets so render state ownership better matches subsystem responsibilities.
- Extract frame-loop output activity and full-repaint decisions into a dedicated `frame_loop::activity` module so frame ticking, callbacks, and presentation feedback are separated from read-only redraw policy.
- Move the frame-loop module root from `frame_loop.rs` to `frame_loop/mod.rs`, keeping it colocated with its `frame_loop/` submodules.
- Replace direct `ctx.st` access in compositor context wrappers with named capability methods for spawn, surface lifecycle, layer shell, pointer, and fullscreen paths, narrowing context call sites ahead of deeper subsystem splits.
- Extract active-window stack and per-window render layout resolution behind a `window::layout` boundary so surface collection consumes named layout data instead of deriving stack, tiling, fullscreen, maximize, resize, and scale policy inline.
- Replace the active-window render collector's positional tuple with a named render plan so frame scene assembly depends on explicit window-layer fields instead of tuple ordering.
- Render minimal Aperture as a clipped top tab with smaller clock sizing and tab-specific padding, while preserving normal and collapsed Aperture presentation.
- Centralize animation offscreen prewarm requests so close, tile, stack, maximize, fullscreen, raise, active-transition, and slide animations can declare texture-cache needs through one path.
- Keep first-collapse marker rendering non-blocking by skipping cold app-icon lookup/raster/import during frame rendering and falling back until the icon cache is already warm.
- Use the reserved usable viewport for maximize targets and maximized visuals so top clearance reservations are honored consistently.
- Soften window shadows with a Gaussian/error-function falloff for a more natural shadow tail.
- Treat Gamescope-managed games (and `steam_app_*` windows) as contained sessions: while they hold a pointer lock/confine, Halley suppresses its own overlay reveals so desktop UI cannot pop over the game (config-gated via `gamescope.suppress-overlays`).
- Archive the experimental launcher prototype and remove its public IPC surface ahead of Lift work.

### Fixed
- Make Halley Lift startup and general search responsive by removing synchronous icon indexing, caching live IPC snapshots outside keystroke search, and precomputing app search text.
- Restore broader Halley Lift icon coverage with background indexing, support live provider prefixes such as `action open` without badges, show all apps for an empty Apps search, keep cluster draft staging explicit to `cluster` searches, and ellipsize overlong search text from the left so the latest input remains visible.
- Avoid spatial-camera input remapping for Gamescope-managed pointer surfaces (config-gated via `gamescope.bypass-spatial-camera`) so the nested game receives a 1:1 pointer mapping while normal output and buffer scale handling are preserved.
- Avoid auto-creating `~/.config/halley/halley.rune` when `/etc/halley/halley.rune` exists, preventing system configs from being shadowed on first startup.
- Treat empty or whitespace-only `HALLEY_WL_CONFIG` as unset.
- Snap `halley-aperture` transitions into Minimal mode immediately so maximize work-area reservation and Aperture layer size stay in sync.
- Recompute live window-rule opacity for already-open windows on config reload and title/app-id refreshes, without reapplying placement or cluster behavior.
- Keep maximized windows visually maximized while closing by preserving the maximize session through `xdg_toplevel.close`, capturing close animations from maximized geometry, and cleaning up maximize state after the surface is dropped.
- Skip close-restore panning while a maximize session is present on the monitor, avoiding unnecessary viewport movement when focus is restored during maximized flows.
- Make focus-cycle and trail navigation out of maximized or fullscreen sessions preserve the selected target's state: visible active windows are raised in place, offscreen active windows exit the presentation mode and pan to center, and collapsed nodes exit the presentation mode and center without uncollapsing.
- Restore async app icon loading for normal node markers so app icons can appear without depending on other overlays warming the icon cache first.
- Let Bearings clicks on collapsed cluster core chips focus and center the core like other bearing targets without opening the cluster workspace.
- Wait briefly for the close-animation capture before automatic active-to-node collapses, fixing the first overlapped auto-collapse snapping to a node while preserving immediate fallback for no-content windows.
- Reserve Aperture top clearance as a deficit against the user's configured field or tile gap instead of stacking extra padding on top of those gaps.
- Base Aperture clearance on the actual minimal tab height plus a small after-gap, reject placeholder or expanded Aperture heights, and avoid phantom top gaps when `halley-aperture` is not running.
- Refresh usable viewports when maximize, tiled cluster, layout mode, config, or Aperture sizing changes can affect the reserve, while avoiding unnecessary refreshes from irrelevant Aperture commits.
- Prewarm requested animation textures for detached, pending, or off-current-monitor windows instead of relying only on the opportunistic visible-active-window cache pass.
- Avoid relayouting active tiled cluster members while tile animations are in flight, preserving transition geometry until the animation completes.
- Keep tiled transition rendering on stale offscreen caches when fresh captures are deferred, avoiding blank frames during tile movement.
- Deduplicate repeated tiled `xdg_toplevel` configures during maintenance relayouts to reduce client lag and avoid serial churn crashes.
- Detach active cluster members from their source cluster when monitor-transfer drags move them away, so the source layout recalculates without the missing window.
- Absorb transferred standalone windows into the target monitor's active cluster layout by default, while keeping `cluster-participation "float"` and overlap-policy windows freely floating and resizable above the tiled cluster plane.
- Restore stacking-cluster drag/drop behavior so hit-testing selects the visual top card, stack card extraction stays reliable after layout updates, only the top card can be dragged out, in-stack drops snap back to the stack, outside drops detach or dissolve two-window stacks, and standalone windows dropped on an active stack rejoin at the top instead of floating over it.
- Apply `xdg_popup` reposition geometry before acknowledging reposition requests, fixing Steam dropdown menus that could appear at the parent window's top-left with stale popup placement.

## [v0.3.2] - 2026-05-31

### Fixed
- Clear pending initial reveal state for tiled cluster members once committed geometry arrives, preventing focused terminals in tiled clusters from keeping stale rendered textures while input continues to reach the client.

## [v0.3.1] - 2026-05-31

### Fixed
- Restore expanded-window and landmark transfer behavior during drag overlap resolution.
- Restore initial reveal geometry updates for fullscreen/maximize-like surfaces, fixing game reveal behavior.

## [v0.3.0] - 2026-05-30

### Added
- Add `wp_presentation` support and send presentation feedback after TTY and winit frames so Wayland clients such as gamescope can receive frame timing instead of falling back to X11 behavior.
- Add a global `placement:` config block for expanded-window spawn strategy, landmark placement behavior, and post-placement reveal settings, with generated defaults and example configs updated for bootstrap migration.
- Add `input.raise-on-click` so clicking a window can bring it forward independently from click/hover focus mode.
- Add a cursor redraw hook and targeted TTY output redraw requests so pointer-only motion can repaint the affected output instead of forcing every monitor through a redraw.
- Add fractional scale protocol support, including DPI-based output scale guesses and preferred scale updates for surfaces as they move between monitors.
- Add configurable Aperture placement for cursor-following, a fixed monitor, or every output, including per-output Aperture status IPC and CLI output.
- Add `aperture-peek` styling for corner, rounded background, radius, and clock appearance, plus an `examples/aperture.rune` sample config.
- Add user-pinned window/node/core support with default `mod+p`, `field.pins` badge styling, pinned Bearings visibility, and pin badge rendering from the bundled SVG asset.
- Add `field.pins.size` for scaling pin badges, with more padding between the pin glyph and circular badge background.
- Add `field.pins.background-colour` for configuring the circular pin badge background independently from the pin glyph colour.
- Add top-right config error overlays for startup, manual reload, IPC reload, and file-watch reload failures, including scrollable diagnostics, hover pause, right-click dismissal, wheel and shift-wheel scrolling, and configurable `overlays.error-colour` styling.
- Add strict config validation diagnostics for unknown Halley keys and invalid literals, with path, line, source text, and suggestions when available.
- Add a selectable `animations.window-close.style "fade"` close animation that fades captured closing windows without shrinking them.
- Add visual-only maximize/unmaximize animation using `animations.maximize`, preserving field geometry while tweening the presented rect.

### Changed
- Switch the field placement model so expanded windows may overlap other expanded windows while collapsed nodes and core landmarks remain non-overlapping map objects; pinned landmarks remain solid blockers during spawn, drag, and resize.
- Deprecate rule `overlap-policy` as a no-op during config migration; use `spawn-placement` for per-rule placement overrides and `cluster-participation "float"` for floating dialog behavior.
- Keep active pinned windows immovable, including drag/resize/maximize paths, while still allowing them to overlap other expanded windows; collapsed pinned nodes/cores remain non-overlappable solid landmarks.
- Remove the resize overlap overlay now that overlap is normal expanded-window behavior.
- Split the large overlay renderer module into focused banner, toast, focus-cycle, cluster-overflow, chip, action-row, hover-label, selection-marker, and text-helper modules while preserving the existing overlay API and behavior.
- Move TTY `wp_presentation` delivery to the DRM vblank completion path, carrying feedback as frame data and reporting `Vsync`, `HwCompletion`, and real `HwClock` timestamps when available.
- Expand TTY DRM compositor setup for stricter drivers by supporting `Xbgr8888`/`Abgr8888` scanout formats and retrying compositor creation with invalid modifiers when advertised modifiers fail; high-priority EGL remains an explicit `HALLEY_TTY_HIGH_PRIORITY_EGL=1` opt-in.
- Cache cursor sprites by theme, size, and icon so cursor changes avoid repeatedly reloading the same theme images.
- Rework Xwayland socket startup around event-loop socket watchers, safer listener handoff, close-on-exec lock files, `-listenfd` capability detection, and portal `DISPLAY` activation environment export.
- Rework `halley-aperture` standalone rendering to maintain per-output layer surfaces, redraw clocks on a timed Wayland poll loop, and keep animations advancing without busy sleeping.
- Treat pinning as a property of the active entity by transferring pinned state from windows into clusters and collapsed cluster cores, keeping pinned core visibility and IPC state consistent across create, absorb, collapse, expand, and dissolve flows.
- Move pure overlap contact physics into `halley-core` so the Wayland compositor only wires it into runtime state.
- Remove empty npm package manifests from the repository root.
- Rename the default explicit field-drag pointer action from `field-jump` to `pan-field`, keeping `field-jump` and `drag-pan` as config aliases for compatibility.
- Treat maximize and fullscreen as presentation states: they now preserve field geometry, do not shove other windows or pinned landmarks, and participate in normal focus/raise ordering so other windows can appear above them until the maximized/fullscreen window is explicitly raised again.

### Fixed
- Keep window borders at the same z-depth as their owning window so a background window's border cannot draw over the foreground window.
- Clamp dragged collapsed nodes/cores against expanded windows at the configured field gap and move trapped unpinned landmarks to the nearest free readable spot after overlap resolution.
- Keep hover focus from changing window stacking; only explicit raise events such as new active windows and click-to-raise alter overlap order.
- Treat trail navigation as an intentional selection and raise the selected active window.
- Make dragged collapsed nodes/cores slide along expanded-window edges and flip sides only after crossing the window midpoint instead of snapping into corners.
- Draw active-window pin badges with the owning window's z-order, matching borders instead of staying globally above overlapping windows.
- Preserve existing keyboard focus for overlay/popup text input instead of restoring last input focus on every unbound typing key.
- Keep maximized windows active when new or transferred windows overlap them, while allowing click raise, trail navigation, and focus cycling to bring maximized windows forward again through normal stacking.
- Preserve the original active-window position for delayed manual collapses so the first collapse over another window visibly slides the resulting node out from under the blocker.
- Apply the same collapsed-node placement and slide animation to automatic active-window-limit and focus-ring decay collapses.
- Let active-window-limit collapse enforcement run during visual active-transition animations so the first automatic collapse resolves without waiting for later pointer movement.
- Remove initial-spawn push-away authority so opening a new expanded window does not shove existing expanded windows out of the way.
- Limit new-window reveal panning to the one case where a pinned landmark blocks the current spawn center.
- Apply live config reloads directly and force active window render caches/full redraw after reload.
- Watch gathered config files for reloads, so saving files included with `gather` updates the live config.
- Fix Tiny Glade/native Wayland pointer-lock camera spins by avoiding fresh absolute pointer-motion refreshes while `new_constraint` is creating a lock, preserving the existing focus/location instead.
- Block interactive move and resize for fullscreen-like game surfaces, including output-covering borderless clients and active pointer-constrained surfaces, so games such as Tiny Glade cannot be compositor-resized while grabbed.
- Restore normal EGL priority as the default TTY GBM/GLES path after high-priority EGL caused AMD game flicker/stutter; keep the high-priority path available only through `HALLEY_TTY_HIGH_PRIORITY_EGL=1`.
- Reset stale default spawn anchors when a monitor is empty or the focused window has been panned out of the active spawn area, so new windows start at the current viewport center instead of continuing an old left/right pattern.
- Keep pan-away reset spawns centered against the current usable view once the view center leaves the focused window footprint, ignoring stale/off-center focus for fit and candidate generation while still avoiding windows in the current view.
- Preserve view-center reset placement through late app-id and real-size commits, fixing kitty-style terminals being shifted off-center after their final geometry arrives.
- Preserve no-anchor default/view-mode spawn placement through late size commits, covering intermittent terminal launches after spawn state has already switched to view anchoring.
- Ignore stale spawn focus overrides after manual pan-away unless the current view center is still over the override footprint, preventing terminals from being pulled back toward the last focused window.
- Avoid cursorless direct scanout for active fullscreen outputs that are waiting on frame callbacks, preventing fullscreen video from freezing when the cursor leaves or hides.
- Make hover-mode keybind/default spawns follow the pointer monitor even when that monitor already has windows, avoiding terminals opening on the stale focused monitor at edge positions.
- Latch the live pointer monitor for keyboard launch actions so stale pending spawn monitor state cannot route terminals to the previous output.
- Keep visible TTY clients with pending frame callbacks paced on refresh ticks so unfocused fullscreen video continues advancing frames.
- Restore direct game client cursor handoff by sending frame callbacks and presentation feedback to client cursor surfaces, refreshing pointer contents when the surface under the cursor changes, and falling through transparent helper hit nodes to the actual surface below.
- Keep Steam's built-in startup/login overlap behavior from leaking onto the main Steam client by expiring the startup rule once the surface no longer matches the login window.
- Route layer-shell commits through the monitor assigned to that layer surface so layer state updates no longer use the wrong active monitor context.
- Throttle TTY redraws and frame callbacks per output so fullscreen/video timer frames and cursor motion avoid unnecessary cross-monitor redraw work.
- Reduce per-output render work by filtering active surfaces before sorting/syncing them and scoping maximize animation redraws to the affected monitor.
- Use the launch or window-rule spawn target monitor for initial `xdg_toplevel` configure bounds so new clients receive bounds for the output they will actually open on.
- Prevent focus decay while spawn or open transitions are still active, avoiding premature collapse during window launch and reveal animations.
- Preserve fullscreen and pointer state across monitor changes by separating soft fullscreen suspension from client fullscreen exits, refreshing pointer constraints from the last screen position, releasing constraints when crossing monitors, and keeping cursor surface output state current.
- Smooth new-window reveal timing by waiting for committed geometry before starting open animations, preserving late rule rechecks, keeping offscreen spawn-panned windows detached until the pan reaches the reveal point, and scheduling delayed reveal timers.
- Make initial spawn placement anchor-aware once real window geometry is known, including row-aware vertical placement, conservative open-animation extents, and anchored overlap resolution that keeps the focused anchor fixed while the new spawn yields.
- Stabilize spawn patch placement by reanchoring patches on the focused window and resetting patch state when a monitor becomes empty.
- Respect late user window rules in deferred rule rechecks and avoid resolving overlap for windows still pending their initial reveal.
- Scope viewport pan animations to the monitor that created them so quick pointer movement to another output cannot retarget an in-flight spawn or close-restore pan and move the wrong monitor.
- Defer spawn-pan focus activation until the tick after a spawn reveal pan completes, while applying reveal state immediately so new windows are undetached, hot, transition-tracked, and recorded in focus history as soon as the reveal begins.
- Fix cross-monitor spawn reveal pans in click-to-focus mode by creating the pan from the spawn monitor's viewport center instead of whichever monitor was current when the reveal started.
- Add built-in handling for Steam's startup login window so it opens floating, centered, and allowed to overlap without applying the same rule to the main Steam client; defer Steam rule rechecks until late-arriving titles are available.
- Treat browser portal "Save Image" dialogs like other portal save dialogs so they open with the expected floating dialog behavior.
- Route clicks to the topmost nested popup, including layer-surface popups, so nested Firefox menus receive clicks before their parent menu items underneath.
- Stabilize locked and confined pointer constraints for fullscreen games by routing locked constraints through relative motion only, honoring confinement regions, redirecting focus to constrained ancestor or descendant surfaces, and preventing desktop hover/focus updates from also consuming constrained motion.
- Keep global monitor and viewport state synchronized with pointer movement across outputs so hit-testing, focus, buttons, and axis events use the monitor under the cursor before a click or focus change occurs.
- Improve fullscreen game cursor handling by applying cursor position hints internally, accounting for cursor-surface buffer deltas when computing hotspots, and falling back cleanly when client cursor surfaces are destroyed.
- Allow direct scanout with fullscreen client cursor surfaces or hidden 1x1 layer placeholders while still blocking scanout for real visible top and overlay layers.
- Uncollapse a noded surface before maximizing it, so maximize opens the window instead of resizing the collapsed node marker.
- Make close-focused target the currently focused item before surface history, silently closing every member of a focused collapsed cluster core without briefly revealing survivors or using stale cross-monitor fallback closes.
- Keep running with built-in defaults when startup config loading fails while surfacing the preserved diagnostic in the error overlay instead of silently discarding the failure.
- Keep focus-ring preview repainting while active so focus-ring size and offset reload changes are visible immediately.
- Preserve maximize sessions when a maximized window enters and exits XDG fullscreen, so fullscreen videos return to the still-maximized window instead of dropping maximize state while keeping maximized geometry.
- Make `input.focus-mode "hover"` focus collapsed cluster core nodes the same way it focuses regular windows and collapsed surface nodes.
- Prevent fullscreen/game surfaces from being collapsed into nodes by automatic decay, active-window-limit pruning, carry previews, or manual collapse toggles while the fullscreen session is active or suspended.
- Deep-merge unaliased `gather` config sections through `rune-cfg` 0.4.6 so gathered exact keys override local values without replacing unrelated local config keys.
- Render configured window shadows for maximized windows instead of suppressing them during maximize sessions.
- Treat XDG modal/transient dialogs as floating overlap windows by default, centering them over their parent window when available or the viewport otherwise.
- Keep fullscreen video timer frames from delaying ready pan/zoom redraws on other monitors by including animation-active outputs in tty timer redraw eligibility before servicing video scanout.
- Stop valid `xdg-activation` requests from revealing or panning existing windows, preventing Steam cover clicks from recentring the Steam window.
- Prevent close-focus restore from panning toward a fullscreen-displaced window while a fullscreen app is closing, so exiting games restores the previous window without flinging the viewport past it.
- Make `input.focus-mode "hover"` focus collapsed surface nodes when the pointer hovers them, so close-window actions target the hovered node instead of the previously focused window.
- Prevent fullscreen timer frames from advancing camera smoothing on monitors that are still pending presentation by queuing animation-active outputs before non-animation outputs and skipping shared camera-smoothing ticks from fullscreen/direct-scanout timer frames in that case.
- Fix zoom/pan progress being consumed by invisible fullscreen or game frames, which could cause the next visible frame to jump.
- Preserve the existing NVIDIA and direct-scanout behavior with no changes to direct scanout, `HALLEY_FORCE_COMPOSED`, `HALLEY_DISABLE_DIRECT_SCANOUT`, sync waits, or frame stats.
- Stop `move-window` from implicitly panning the field at monitor edges; `pan-field` keeps the old edge-pan window drag behavior, active drags can switch between the two modes as modifiers change, and empty-field left drag still pans the camera.
- Prevent right-click holds on empty field space from starting a camera pan.
- Make overlap-policy windows stack like normal windows, drawing and hit-testing the clicked or newest overlapped window on top while hover focus does not raise it.
- Animate unpinned collapsed nodes sliding out from under explicitly spawned or resized active windows while keeping logical overlap resolution immediate.
- Delay manual-collapse node slide-out until the captured close animation finishes, so noding an overlapped behind window visibly slides the collapsed marker out instead of snapping under the closing snapshot.

## [v0.2.0] - 2026-04-28

### Added
- Add compositor focus-cycle actions, default `Alt+Tab` and `Alt+Shift+Tab` bindings, and parser aliases for cycling focus forward and backward.
- Add a focus-cycle overlay switcher that previews candidate windows with app icons, monitor labels, and keyboard hints while the selection is active.
- Add a field-scoped maximize toggle bound by default to `mod+m`, plus dedicated `animations.maximize` config support across defaults, parsing, templates, and the example config.
- Add monitor-local maximize sessions that center and maximize the focused window, snapshot and restore displaced windows, and preserve pinned state while staying out of cluster workspaces and fullscreen sessions.
- Add per-monitor cluster slot actions for slots 1 through 10, default `mod+1..9` and `mod+0` binds, and parser support for remapping those actions through config.
- Add bootstrap config merging so existing user configs pick up newly introduced template sections, options, and default keybinds without overwriting custom `rules`, `env`, or `autostart` blocks.
- Add shipped Wayland session assets and a native `halley --session` entry path so SDDM and other display managers can launch Halley directly.
- Add configurable compositor-drawn shadows for windows, nodes, and overlays, including generated config defaults and parser support for per-layer blur, spread, offset, and color.

### Changed
- Keep focus-cycle state modal until the binding modifiers are released, then commit the selected window, restore or release immersive fullscreen state as needed, and recenter the pointer on the committed target.
- Render overlap-policy windows in a dedicated above-fullscreen bucket so they can draw and hit-test over fullscreen content without dropping out of fullscreen immediately.
- Anchor overlap-policy spawns on fullscreen monitors over the fullscreen target instead of using normal adjacent placement, while preserving stacked-layout behavior as the exception.
- Use camera smoothing for drag edge panning instead of snapping the viewport directly to the target each tick, so window drags stay visually smooth while the camera catches up.
- Scale drag edge-pan speed by zoom level and edge pressure so zoomed-in views move more deliberately without losing responsive edge scrolling.
- Smooth the monitor camera into 1.0 zoom on maximize and back to the saved zoom and center on restore, block pan and zoom while the maximize session is active, and make rapid re-toggle and cleanup behavior reliable.
- Keep maximize mode singular by disabling move, resize, and trail navigation for windows in an active maximize session.
- Unmaximize non-overlap field windows before spawning a new top-level on that monitor so the restored focused window becomes the deterministic spawn anchor, while overlap-rule windows continue opening without breaking maximize mode.
- Remember when the maximized target is intentionally collapsed into a node, restore the displaced windows immediately, and re-enter maximize when that same node is explicitly reopened.
- Let cluster slot actions pan to a target cluster core before opening it, collapse the current cluster before switching slots, and toggle the current slot back to a core when the same slot is activated twice.
- Tidy aperture module exports and config parse formatting without changing aperture behavior.
- Make collapsed surface nodes follow the same two-step click flow as core nodes, with matching pending-click, drag-cancel, and double-click promotion behavior.
- Simplify the display-manager startup path so the session launcher and user service both run `halley --session` directly instead of depending on the older wrapper chain.
- Refresh shipped config examples and bootstrap defaults with split-config `gather` guidance and the current window, node, and overlay shadow defaults.

### Fixed
- Recover native tty scanout immediately after DRM page-flip failures by clearing the affected DRM surface and forcing the next frame through a clean repaint path.
- Replace periodic tty DRM topology polling with udev-driven rescans so hotplug handling no longer stalls the compositor render loop.
- Pace tty vblank throttling from DRM event timestamps instead of wall-clock receipt time, avoiding false throttling after delayed or batched vblank delivery.
- Ensure windows with overlap rules steal open over fullscreen windows on the target monitor, including cases where the overlap rule is resolved later during deferred rule rechecks.
- Stop overlap-policy windows from forcing fullscreen apps windowed just because they open or take focus; only explicit focus-cycle switching now suspends the fullscreen lock.
- Block direct scanout only while a visible overlap-policy window is actually being drawn above the fullscreen app on that monitor.
- Keep zoom and pointer panning locked while a fullscreen lock is still active underneath overlap-policy windows, and only release those locks when the user explicitly switches away from fullscreen interaction.
- Base drag edge-pan timing on the active drag state instead of the last render tick, preventing inconsistent pan jumps when render timing varies.
- Make `input.focus-mode "hover"` treat the empty monitor under the pointer as the default spawn target for new windows, while keeping existing hover-to-focus behavior for windows under the cursor.
- Delay maximize teardown for deferred-rule toplevels until their final overlap policy is known, so overlap-rule windows no longer break maximize mode just because their rule resolved late.
- Fix display-manager launches so direct Halley sessions survive SDDM startup correctly and autostart commands can resolve user-bin apps such as `gessod`, `stasis`, and `halley-aperture`.
- Recover tty scanout when DRM vblank routing goes sideways by actually releasing recoverable pending outputs and timing out frames that never report completion.
- Wait for compositor frames that require explicit sync before queueing DRM work, reducing native tty stalls on stricter drivers.
- Reuse per-output composed textures and log EGL/GL renderer details during tty startup to reduce driver churn and make native rendering failures easier to diagnose.
- Preserve `gather` resolution when config files need Halley's inline keybind fallback, including recursively gathered files that also contain inline keybind blocks.
