<h1 align="center">Halley</h1>

<p align="center"><em>Named after Halley's comet — periodic, precise, returning.</em></p>

<p align="center">
  <a href="https://saltnpepper97.github.io/halley-site/"><strong>Website</strong></a>
</p>

![License](https://img.shields.io/badge/license-GPL--3.0--only-blueviolet?style=for-the-badge)
![Status](https://img.shields.io/badge/status-active-brightgreen?style=for-the-badge)
![Wayland](https://img.shields.io/badge/display-Wayland-blue?style=for-the-badge)
![Rust](https://img.shields.io/badge/language-Rust-orange?style=for-the-badge)

---

> **A quiet desktop that leaves room for you.**

Halley is a spatial Wayland compositor built for multi-monitor desktops. Each
display has its own infinite Field: a camera over freely overlapping windows,
which keep their place until you reach for them again.

---

## Demo

![Overlapping windows on the Field](demo/demo1.png)
![Four windows tiled](demo/demo2.png)
![Browse showing windows out of sight, with two carried windows in the drawer](demo/demo3.png)

---

## Get Started

Before installing, check the [requirements](#requirements).

For Nix and NixOS, see [the flake and NixOS setup guide](docs/nix.md).
For CI coverage and local checks, see [testing](docs/testing.md).

1. **Build Halley.**

   ```sh
   git clone https://github.com/saltnpepper97/halley
   cd halley
   cargo build --release --workspace
   ```

   This builds the compositor, its CLI, and its portal:

   ```text
   target/release/halley
   target/release/halleyctl
   target/release/xdg-desktop-portal-halley
   ```

2. **Install it.** For user-local testing:

   ```sh
   install -Dm755 target/release/halley ~/.local/bin/halley
   install -Dm755 target/release/halleyctl ~/.local/bin/halleyctl
   install -Dm755 target/release/xdg-desktop-portal-halley \
     ~/.local/bin/xdg-desktop-portal-halley
   ```

3. **Install a launcher.** `Super+D` opens
   [Fuzzel](https://codeberg.org/dnkl/fuzzel), which most distributions package.
   To use another one, put its command in the config. Without a launcher,
   `Super+T` still opens a terminal.

4. **Run it.** `halley --winit` starts a nested development compositor inside
   your current desktop. Use `halley-session` or `halley --session` for a
   native desktop session. See [the packaging guide](docs/packaging.md) for
   display-manager assets, portal metadata, systemd, dinit, runit, s6, OpenRC,
   and distribution paths.

---

## First Run

Your first native session shows a **Halley basics** card with the essential
controls, labelled with your own keybinds. Dismiss it with `Enter`, `Escape`,
or a click, and reopen it with `halleyctl basics`. Nested
`halley --winit` sessions do not show it automatically.

---

## Using the Field

Halley is Field-first. Applications open onto the Field, you position them as
you work, and you retrieve them by where they are. The whole daily workflow is
one loop:

> Launch freely → position and overlap naturally → retrieve it spatially.

1. **Launch freely.** `Super+D` opens your launcher, and whatever you start
   lands directly on the Field.
2. **Position and overlap naturally.** `Super+Left-drag` moves a window, and
   ordinary windows are free to overlap instead of being solved into slots.
3. **Retrieve it spatially.** See [Retrieval](#retrieval) below.

### Retrieval

Finding a window again comes down to four questions:

- **What's next to this?** `Super+Arrow` moves focus to the nearest window in
  that direction.
- **What was I just using?** `Alt+Tab` / `Alt+Shift+Tab` cycles recent windows.
  `Super+H` centers the last-focused window.
- **What's out there?** `Super+O` zooms out until you can see every window on
  every monitor; click one to zoom back in on it.
- **Can it come to me?** `Super+B` shows everything you cannot see from here.
  Pick a window and it comes to you.

---

## Concepts

| Term | What it is |
|---|---|
| **Field** | An infinite, zoomable 2D canvas with an independent camera on each monitor. |
| **Workspace** | One of ten numbered Fields on each monitor, each with its own windows, position and zoom. |
| **Pin** | Keeps a window in its place on the monitor, whatever the view does. |

---

## The Field

Multi-monitor behavior is not an extension of one shared workspace. Every
output owns its own camera, focus history, fullscreen state, and
maximize state.

- **Independent cameras** — pan and zoom one monitor without disturbing the
  others.
- **Workspaces** — each monitor has ten of its own, and switching one leaves
  the other monitors alone. See [workspaces](docs/workspaces.md).
- **Free overlap** — normal active windows overlap by default instead of being
  forced through a global no-overlap solver.
- **Pins** — keep a window in its place on the screen while you pan, zoom and
  switch workspaces.
- **Tiling** — let the windows you see share the monitor, and put them back when
  you turn it off. See [tiling](docs/tiling.md).
- **Carry** — take windows along in a drawer and put them down somewhere else.
  See [carry](docs/carry.md).
- **Move or carry** — Mod+drag crosses monitor boundaries, while
  Mod+Shift+drag dwells at an edge to carry the window through its current
  output's Field.
- **Directional focus** — step to the nearest window in any direction.

See [Field behavior](docs/field.md) for configuration and behavior.

---

## Essential Keybinds

| Keybind | Action |
|---|---|
| `Super+D` | Open the launcher |
| `Super+T` | Open a terminal |
| `Super+B` | Browse windows out of sight, to bring them here or go to one |
| `Super+G` | Tile the windows you see, or turn tiling off |
| `Super+C` | Carry a window with you |
| `Super+Q` | Close the focused window |
| `Super+Left-drag` | Move a window |
| `Super+Right-drag` | Resize a window |
| `Super+P` | Pin the focused window to its monitor, or unpin it |
| `Super+Shift+P` | Hide pinned windows, or show them |
| `Super+F` | Toggle fullscreen |
| `Super+Arrow` | Focus the nearest window in that direction |
| `Alt+Tab` | Cycle recent windows |
| `Super+O` | Zoom out to see everything, or zoom back in |
| `Super+1` … `Super+0` | Show workspace 1 to 10 on this monitor |
| `Super+Shift+1` … `Super+Shift+0` | Send the focused window to that workspace |
| `Super+Shift+E` | Quit Halley |

Every binding is configurable. See [keybinds](docs/keybinds.md) for the full
list of defaults, actions, and trigger types.

---

## Configuration

On first launch Halley writes a short [starter config](examples/halley.rune) to
`$XDG_CONFIG_HOME/halley/halley.rune` (or `~/.config/halley/halley.rune`), and
edits to it reload live. Every other option is documented on the
[website](https://saltnpepper97.github.io/halley-site/wiki/config) and in the
[complete reference](examples/halley.reference.rune).

```sh
halleyctl config edit
halleyctl config verify
halleyctl reload
```

---

## Requirements

Halley targets a native Linux Wayland session and expects:

- A DRM/KMS graphics stack with GBM, EGL, and OpenGL ES support
- A seat/session backend through `libseat`, such as `seatd` or logind
- `libinput` and `udev` access for the native TTY backend
- Rust and Cargo when building from source

Optional desktop components:

- The `Xwayland` executable for X11 applications; Halley manages it natively
- `xdg-desktop-portal` and a settings/file-dialog backend such as
  `xdg-desktop-portal-gtk`

Halley does not require systemd. The default build supports systemd user
sessions, while dinit and direct init-agnostic launch paths are also packaged.

---

## API and External Tools

`halleyctl` is how scripts and bars talk to Halley. It controls windows,
workspaces, monitors and captures, answers in JSON with `--json`, and
`halleyctl events` prints every change as it happens. See
[Scripts and bars](docs/scripting.md) for examples and how to
[enable shell completions](docs/scripting.md#shell-completions) in Bash, Zsh or Fish.

---

## Portals To Use

- `xdg-desktop-portal-halley` for screenshots and ScreenCast sources
- `xdg-desktop-portal-gtk` for common desktop dialogs Halley does not provide

Check the installed backend and advertised capture support with:

```sh
halleyctl portal status
```

---

## References

- [Starter configuration](examples/halley.rune)
- [Complete configuration reference](examples/halley.reference.rune)
- [Keybind triggers and actions](docs/keybinds.md)
- [Older configuration and action spellings](docs/older-spellings.md)
- [Scripts and bars](docs/scripting.md)
- [Field behavior, maximize, zoom, and close succession](docs/field.md)
- [Controlling windows with `halleyctl window`](docs/window-control.md)
- [Zoom to fit](docs/zoom-fit.md)
- [Overview](docs/overview.md)
- [Browse](docs/browse.md)
- [Carry](docs/carry.md)
- [Tiling](docs/tiling.md)
- [Decay](docs/decay.md)
- [Alt+Tab](docs/alt-tab.md)
- [Animations](docs/animations.md)
- [Window decorations](docs/decorations.md)
- [Backdrop blur and shadows](docs/effects.md)
- [Managed-window rules](docs/window-rules.md)
- [Wallpaper](docs/wallpaper.md)
- [Screen sharing and the desktop portal](docs/portal.md)
- [Wayland protocol support](docs/wayland-protocols.md)
- [XWayland policy and conformance](docs/xwayland.md)
- [Building, session managers, and packaging](docs/packaging.md)

---

## Community / Support

Join the [Halley Discord](https://discord.gg/J2ec3nbHYs) for support,
configuration help, bug reports, packaging, and release updates.

---

## Inspirations

- [niri](https://github.com/niri-wm/niri) — compositor architecture and careful Wayland behavior
- [vxwm](https://codeberg.org/wh1tepearl/vxwm) — visual experimentation
- [hevel](https://sr.ht/~dlm/hevel/) — spatial zooming
- [Hyprland](https://github.com/hyprwm/Hyprland) — configuration and visual ideas
- [newm](https://github.com/jbuchermn/newm) — spatial compositing

---

## License

Halley is distributed under the GPL-3.0-only license.
