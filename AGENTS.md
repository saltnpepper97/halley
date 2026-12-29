# Halley: notes for agents

These are the notes for every agent. `CLAUDE.md` only points here, so make
changes in this file.

This file holds settled design and how we work, not progress notes.

## Settled design

Do not change any of these on your own. If a task seems to need one changed,
stop and tell the user. Once they agree, update this file.

Halley's design is being reworked (from November 2026). Clusters, Arrange,
nodes, physics, Bearings and the old decay are gone; workspaces, the new Decay,
Carry, Browse and Tiling are in; docks are still to come. As each change lands,
update this section in the same branch so it always describes Halley as it is.

### Halley and shells
- **Who does what:** Halley handles windows and workspaces. A shell, such as Giotto,
  shows information: clock, calendar, weather, status.
- **A key means one thing:** What a key of Halley's does never depends on which shell
  runs or how it is laid out. Mod+O is zoom to fit for everyone.

### Workspaces
- **Fixed set per monitor:** Every monitor has its own workspaces, numbered
  from 1 to at most 10. They always exist; nothing creates, renames or deletes
  one while Halley runs. Switching on one monitor leaves the others alone.
- **A name is a label:** The config can name workspaces, and give a monitor its
  own count and names. The number stays what orders them and what the number keys
  mean. Bars get the name, the order and an id (`DP-1:3`) that never changes,
  so names can change without a bar losing track.
- **One Field each:** A workspace has its own windows, camera position and
  zoom, and comes back exactly as it was left, including fullscreen and
  maximized windows. Switching away pauses a fullscreen game without exiting
  fullscreen.
- **No surprises:** Sending a window to a workspace does not take the user
  along unless `follow-moved-window` is set. An app asking for attention on a
  hidden workspace is marked urgent and never switches to it; only the user
  choosing that window does.
- **Back and forth:** The key of the workspace that is showing goes back to the one
  before on that monitor, unless `back-and-forth` is off. Only keys do that; bars and
  scripts go where they say.
- **Calling from out of sight:** A window the user cannot see whose app asks for
  attention gets an icon on the monitor in use, beside the sign for hidden pins.
  One per window and its dialogs, first to ask first. A click goes there, a
  right-click waves it away until the app asks again, and resting on it shows the
  title. Nothing times out or blinks. Fullscreen hides them.
- **Visible only:** Alt+Tab, zoom to fit and directional focus cover only
  the workspaces that are showing, and Alt+Tab only the monitor in use unless
  `alt-tab.all-monitors` is set.
- **Monitor removal:** Windows of a removed monitor go to the same-numbered
  workspaces of a remaining one, or its last if it has fewer, and back when it returns unless they were
  moved since. With no monitor left, everything waits for the next one.

### Window behavior
- **Fullscreen and window switching:** When switching away from a fullscreen
  game to another window on the same monitor, pause its fullscreen state
  without exiting fullscreen; restore it when returning. Switching to a window
  on another monitor must leave the game fullscreen on its original monitor. A
  regular window made fullscreen with Mod+Shift+F, such as a browser playing
  fullscreen YouTube, should instead leave fullscreen when switching away to
  another window on the same monitor.
- **No minimized state:** A window is on its workspace's Field, carried, or
  closed. Halley does not collapse or minimize windows; apps and taskbars that
  ask are refused in a way they understand. Only the user carries.
- **No collisions:** Windows overlap freely, except tiles. Nothing on the Field
  pushes or blocks a window.
- **The view goes along:** A window moved with the keyboard, or dragged with
  Mod+Shift, takes the view with it at the edge of the monitor. The view never
  jumps to it, and scripts never move the view.
- **Pinned windows:** A pinned window belongs to its monitor, not to the Field or
  a workspace. It keeps its place on the screen while panning, zooming and
  switching workspaces, above tiled, floating and maximized windows, and can be
  moved and resized.
  Going to another workspace leaves it; it changes monitor only when sent there.
- **Hiding pins:** The user can hide all pinned windows of a monitor at once, and
  only then does a sign in a corner count them. Clicking it, or focusing one,
  shows them all.
- **Pins and fullscreen:** A fullscreen window hides the pins of its monitor, with
  no sign. The key shows them above it and hides them again. Leaving fullscreen
  gives back what was shown or hidden before.
- **XWayland:** Preserve proper EWMH compliance when implementing or changing
  XWayland behavior.

### Carry
- **Travelling, not storage:** The user picks windows up into a drawer at one
  side of the monitor and puts them down somewhere else. There is one
  drawer, on the monitor in use. It goes along to another monitor and stays through workspace switches, panning and zooming.
  A drag does not take it along.
- **Only a picture:** Thumbnails are scaled by Halley. Carried apps are never
  resized or told. A carried window never has keyboard focus.
- **A hard limit:** A full drawer refuses with a shake and never puts anything
  out to make room.
- **Opens by choice:** The drawer opens by a click, a pull or a key, never by
  hovering. An empty one shows nothing at all. Open or hidden is one choice for
  every monitor without a fullscreen window, and only the user changes it.
- **Carry and fullscreen:** As with pins, a fullscreen window hides the drawer on its
  own monitor only. The key shows it above it and hides it again, which changes nothing
  elsewhere. Leaving fullscreen, or switching to another window there, gives back the
  usual choice. A maximized window never hides it.
- **Fullscreen and maximized stay:** A window put down lands on top of one that
  covers the monitor, which stays as it is.
- **Units:** A window and its dialogs are carried as one.
- **Closing:** The user can close a carried window with the button on its thumbnail,
  or with the usual key while the keyboard selects it. A mouse resting on a
  thumbnail does not take that key. The window stays until its app closes it.
- **Launching:** A carried window comes out by itself only with proof that the
  user launched it (an activation token tied to input). Otherwise it only asks
  for attention.

### Browse
- **Bring or go to:** Browse shows windows; bringing them here and going to one
  are what the user does in it. Bringing never changes the view, workspace or
  monitor. Only choosing to go to a window does.
- **Only what is out of sight:** The mosaic shows windows the user cannot see
  from here: out of view or covered, on other workspaces and monitors, and
  carried. Carried ones are pictures like the others, marked as such and last. The
  drawer steps aside while Browse is open and is then as it was. It opens by a key, never by a corner or an edge, and only chooses:
  nothing is closed or rearranged in it.
- **The keys go to one place:** Either the search or the windows, which shows by the
  caret and the border of the selected window. Typing goes to the search, down to
  the windows, and up from the top row to the search; no key only switches. Choosing
  works the same from both.
- **An ordinary window:** A brought window stays for as long as the user likes.
  Nothing times out, pulls it back or asks whether to keep it.
- **Fullscreen and maximized stay:** A brought window lands on top of one that
  covers the monitor, game or not, which neither pauses nor steps back.
- **The way back:** It can be sent back exactly where it was until the user sends
  it to another workspace or monitor, or carries it. Moving it about, resizing
  and focusing do not count. The key acts only on the focused window, never on
  another one instead.
- **Units and pins:** Windows move with their dialogs, by the same rules as Carry
  (`session::travel`). Pinned windows cannot be brought, only gone to.

### Tiling
- **A mode of one workspace:** The user turns it on and off. On, it takes the
  windows they can see; off, every window goes back to its floating size and
  place. Nothing else turns it on. On again, everything is as it was when it was
  turned off, unless a window came or went or the user moved one that was a tile.
- **Ends when empty:** It also turns off once the last window of the workspace is
  gone, since an empty one does not show the mode. Floating windows and those
  behind the tiles count, and so does one that may still come back (carried, or
  brought elsewhere). Turned on while empty, it waits for the first window.
- **One tile is a tile:** Alone, it fills the space, and still makes room for the
  next.
- **For work, so there is a limit:** New windows take a tile only while every
  tile stays a useful size and the most tiles is not reached. After that they
  float on top. An arriving window never makes a tile float.
- **An app's own minimum is a wish:** An app that asks for more than a useful size
  gets it while there is room. Otherwise it gets a smaller tile and is cut off at
  its edges, neither drawn nor clickable beyond them, rather than floating.
- **Over a maximized or fullscreen window:** A new window floats on top of it, and
  it stays as it is. The new one keeps floating afterwards.
- **One rule:** The tile in use is split across its longer side. If that is too
  small, the biggest is. There are no layouts to choose from.
- **Floating stays normal:** Floating windows stay above the tiles and keep all
  their controls. Dragging one only moves it. Dialogs, pop-ups, pinned and
  fixed-size windows always float.
- **Dropping behind is explicit:** Clicking a tile never hides a floating
  window; only the key does, and it drops tiles too. Another key gets the last
  one back. Windows behind the tiles are hidden, not minimized, and focusing one
  brings it out. However it comes back, one that floated floats again, and a
  tile gets a tile if there is room.
- **Never lost behind:** A sign beside the one for hidden pins counts the windows
  behind the tiles for as long as there are any. A click gets the last one back,
  like the key, and resting on it says which. Fullscreen hides it.
- **Moving is plain to see:** What a key does to the tiles follows from what is on the
  screen, never from how they got there or were used, and never cycles. A tile moved
  with a key trades places with what lines up with it on that side, one tile or
  several. It shares the space of a tile that does not, on the half it was nearest to.
  With nothing there it takes the whole side.
- **Undo:** A key undoes changes to the tiles one by one, made by key or mouse. It
  starts afresh when a tile comes or goes.
- **The outline is the truth:** A dragged tile lands exactly where it shows.
- **Together:** Tiles that change size show it in the same frame.
- **At once:** Tiles set off the moment the user lets go or presses a key, and
  never wait for apps first.
- **Making way:** Behind a maximized or fullscreen window the other tiles shrink
  and fade away on the spot, in step with it, and come back the same way. It is
  only a picture: apps are not told.
- **The view stays on the tiles:** A tiled workspace does not pan or zoom, unless
  `lock-view` is off. A window out of view comes to the user when chosen.

### Decay
- **Only a picture:** Decay never changes a window's size, place, order or
  state, and clients are never told about it. Geometry sent to a client uses
  the resting rectangle, never the decayed one.
- **While working, not while away:** The wait starts with the first key that
  reaches a window after the mouse was last used, and needs a few keys. Mouse
  use starts it again.
- **Focused and previous stay:** Everything else visible on the focused monitor
  decays. Pinned windows never do, and nothing does on a tiled workspace. A
  window and its dialogs count as one group.
- **Back at once:** Using the mouse, or changing focus, workspace, monitor or
  view, restores every window from whatever is on screen at that moment. No
  animation may jump.
- **Off by default:** Only the user turns it on. A config from 0.9 that only has
  the old delays does not count.

### Upstream dependencies
Smithay and smithay-drm-extras must use the same explicitly pinned revision of
the unmodified official `https://github.com/Smithay/smithay.git` repository.
Keep the revision in Cargo.toml and Cargo.lock consistent; update the pin
deliberately when needed. Never vendor or bundle Smithay in the repository or
release archives, copy its implementation into Halley, use a modified fork, or
apply dependency patches or repository source replacements. Implement Halley
policy in Halley through public upstream APIs. Do not weaken IME lock
isolation or recovery to accommodate a dependency change. The upstream-source
CI guard must pass before merging.

Do not place a cloned or modified Smithay source tree anywhere in the project.
Keep the current upstream pin unless there is a deliberate reason to update
it; Halley currently needs a revision newer than Smithay 0.7 for blur support.

## How we work

### Code
- Nothing user-facing is hard-coded. Any value a user could reasonably want
  different (colours, opacities, sizes, gaps, timings, keys) is a config
  setting, with its default defined once in `halley-config`. Every option is
  documented in `examples/halley.reference.rune` and in `docs/`. The starter
  (`halley-config/halley.default.rune`, mirrored by `examples/halley.rune`)
  holds only the settings people change first, which Dustin decides, so
  nothing goes into it without his say. Every new option also goes into
  Dustin's own config (`~/.config/halley/halley.rune`), edited in place, so he
  can test it. Code keeps only true internals (tolerances, cache sizes,
  protocol constants) and the settled design rules.
- Keep the structure solid as it grows: high cohesion, low coupling, high
  maintainability. Each module owns one concern, imports point one way, and a
  rule lives in exactly one place. `halley-core` is the model and never
  depends on Wayland or Smithay.
- Section parsers read settings only through `Reader`
  (`halley-config/src/reader.rs`), never `RuneConfig` getters that swallow
  errors. A value Halley cannot use is an error; an unknown name, a likely typo
  or a number outside its limits is a warning. The shipped configs give neither.
- When a setting is renamed or retired, existing configs keep loading: an old
  spelling keeps working, or a retired setting is accepted and ignored, and
  `docs/older-spellings.md` says which. Halley never rewrites a user's config.
- Compatibility to remove eventually, once the user agrees configs have moved
  on: accepting and ignoring retired sections and settings (`apogee:`, `trail:`,
  `clusters:`, `node:`, `physics:`, the two old `decay:` delays and the rest listed in
  `docs/older-spellings.md`), and the older names `halleyctl node` and
  `node-move`. Keep them until then so existing configs don't
  break.

### Temporary workarounds
These work around bugs elsewhere. They are not fixes: the real fix belongs
upstream. Remove each one once its upstream bug is fixed, and do not build
on them as if they were design.
- One-at-a-time DPMS wake (`src/backend/tty/wake.rs`), for the amdgpu hang
  in [drm/amd#3504](https://gitlab.freedesktop.org/drm/amd/-/issues/3504):
  a second display's wake modeset hangs ~25 s unless the first display has
  completed an ordinary commit in between. Captures from 2026-11-16 show it
  on an RX 7900 XTX. Cause, per that issue: a DC bandwidth optimisation left
  pending by the first display's update stalls the SMU clock requests of the
  next stream commit; the ordinary flip lets DC finish it first. Remove the
  workaround once amdgpu finishes pending optimisation before stream commits
  (the proposed `dc_post_update_surfaces_to_stream()` call at the start of
  `dc_commit_streams()`, or an equivalent).

### Testing
Run the local CI checks before merging: the Smithay source guard,
`cargo fmt --check`, clippy with `-D warnings` for all three feature sets,
workspace tests, and the docs build.

Run the nested compositor tests
(`HALLEY_TEST_WINIT_SERVER=… cargo test --test xwayland_disconnect <name> -- --ignored`)
only when absolutely necessary: when a change can't be trusted without a live
compositor and no other check covers it. They open window after window on the
user's real desktop and get in the way of their work. Rely on the local checks
above and CI's headless XWayland job instead. When one is necessary, run only
the test that covers the change, not the whole suite, and never as a routine
step before a commit or merge. If nested tests were not run, say so. Test
builds ignore host keyboard and pointer input, so tests are driven only through
their control socket and their own clients.

### Installing
- Build with `cargo build --release --workspace`; without `--workspace` only
  `halley` is rebuilt, not `halleyctl` or the portal.
- Install by copying `halley`, `halleyctl` and `xdg-desktop-portal-halley`
  over the old ones in `~/.local/bin`. Keep no backups of the binaries or of
  the user's `halley.rune`, anywhere: git is the backup, and any old build can
  be rebuilt from it.

### Commits
- Commit as you go. One commit is one piece of work you can describe in a
  sentence or two: what you did and what it solves, or why.
- Use conventional prefixes (`feat:`, `fix:`, `refactor:`, `docs:`, `test:`,
  `chore:`, `perf:`). No AI attribution: no `Co-Authored-By` trailers and no
  "Generated with" lines.
- Never commit directly to `main`. Where a change goes depends on its size:
  - **Significant changes** (a feature, a fix with real behavior, a refactor,
    anything a reviewer should see as a PR) go on their own branch and reach
    `main` through a pull request.
  - **Small changes** (README or doc wording, agent notes, a typo, a one-line
    tweak) are committed on `dev` and merged straight into `main` with no
    branch and no PR. See the direct flow below.
  - If you can't tell which one a change is, ask.
- Before your first commit, check the current branch. For a significant change
  on `main` or `dev`, branch first. For a small change, switch to `dev`.
- Name each branch for the kind of change: `feat/`, `fix/`, `refactor/`,
  `docs/`, `test/`, `chore/`, `perf/` or `release/`, then a short kebab-case
  description (`feat/offscreen-only-decay`). Never use tool-named prefixes
  such as `claude/` or `codex/`.
- Keep only `main` and `dev` plus the one branch being worked on.
- Don't push until the user asks.

### Versioning
Use MAJOR.MINOR.PATCH, version components independently, and continue minor
versions past 0.9. Never bump a version or cut a release until the user says
so. Release 1.0 only with the user's agreement.

### Changelog
`CHANGELOG.md` follows [Keep a Changelog](https://keepachangelog.com). It
describes what changed between releases. Git history already records how the
work got there.
- Have one section per release (`## [0.1.0] - YYYY-MM-DD`). Work in progress
  goes under `## [Unreleased]`.
- Within a release, use only the subsections that have entries: `Added`,
  `Changed`, `Fixed`, plus `Removed` when needed.
- Update the changelog in the same commit as the change it describes.
- Don't pile up entries. If something you add, change or fix was itself added
  in the unreleased version, rewrite its existing entry instead of adding a
  new one. `Changed` and `Fixed` are only for behavior that shipped in an
  earlier release.
- Released sections are frozen. A correction to something released goes into
  the next release.
- Agent notes such as this file don't need changelog entries.

### Merging
**Small changes on `dev`:** fast-forward `main` to `dev`, so the two match. No
PR. When pushing is allowed, push both.

**Significant changes on a branch:** when the user says "merge" (unless they
say to merge directly without a PR):
1. Check that `[Unreleased]` covers everything on the branch, and commit it.
2. Run the local checks under Testing.
3. Push the branch and open a PR into `main`. Write the description as what
   the branch does and why.
4. Wait for CI to pass, then merge.
5. Fast-forward `dev` to `main` so they match, locally and on the remote.
6. Delete the merged branch locally and remotely, unless it still has an open
   PR.

A prior no-push instruction does not prohibit this workflow once a merge is
requested. Check for unrelated changes and divergence first. Never force-push
or overwrite unrelated work.

### Branch cleanup
Before deleting branches, check open pull requests for each local and remote
branch. Never delete a branch associated with an open pull request as part of
branch cleanup; preserve it even when asked to delete other branches.
