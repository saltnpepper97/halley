# Compositor overlays

Overlay sizes and offsets use logical pixels and follow the monitor's
[display scale](display-scale.md). Missing notification offsets default to
zero; bootstrap configs explicitly include `offset-x 0` and `offset-y 0`.

The `overlays:` section is the shared style contract for compositor-owned UI:
the Alt+Tab rail, the screenshot picker,
configuration notices, the zoom indicator, the exit confirmation, and the one-time basics card. It
deliberately does not restyle client window decorations, which
keep their own section.

Overlay text uses the family and size from the global [`font:`](fonts.md)
section. The zoom indicator may override only its size explicitly; every other
overlay continues to use the global typography without private tiers.

```rune
overlays:
  background-colour "auto"
  text-colour "auto"
  error-colour "auto"
  border-colour "auto"
  radius 8
  borders "meaningful"
  border-size 3

  palette:
    accent "#d65d26"
    error "#fb4934"
    light-background "#ebf2fa"
    light-text "#141a1f"
    dark-background "#262e38"
    dark-text "#f0f5fa"
  end

  backdrop:
    colour "#05080d"
    opacity 0.62
  end

  notifications:
    position "top-center"
    offset-x 0
    offset-y 0
    success-duration-ms 4000
    error-duration-ms 9000
    message-duration-ms 2000
    hints true
    hint-duration-ms 7000
  end

  zoom-indicator:
    enabled true
    position "bottom-center"
    hold-duration-ms 750
    fade-duration-ms 180
    background true
    opacity 1.0

    # Optional; omitted values inherit the shared overlay style.
    # text-size 18
    # text-colour "auto"
    # background-colour "auto"
    # border-colour "#d65d26"
    # borders true
    # radius 8
  end
end
```

`background-colour`, `text-colour`, `error-colour`, and `border-colour` accept
`auto`, `system`, `light`, `dark`, or a `#rgb`, `#rgba`, `#rrggbb`, or
`#rrggbbaa` colour. American `color` spellings are accepted as aliases. `auto`
uses `palette:` and deliberately does not inspect
the desktop theme. `system` explicitly follows the XDG Settings portal's
`org.freedesktop.appearance` `color-scheme` preference, updates live, and falls
back to `auto` when the portal reports no preference or is unavailable.
`radius` is the overlay content-corner radius in pixels; `0` is square.
`borders` decides which cards have a border:

| Value | Cards with a border |
|---|---|
| `"meaningful"` | Those that wait for your answer (the exit confirmation, the screenshot and source pickers, the basics card), errors, and the selected card in Alt+Tab |
| `true` | Those, and every other notice, the zoom indicator and all Alt+Tab cards |
| `false` | None |

The default is `"meaningful"`. Errors use `error-colour` for their border.
`zoom-indicator.borders` overrides this for the zoom indicator alone. Pictures
in [Bring](bring.md) and the [Carry](carry.md) drawer have border settings of
their own.

`border-size` sets their width in
pixels and is clamped from `0` to `64`; it is independent of
`decorations.border.size`. `border-colour` is also independent of window
styling.

`palette:` holds the colours behind those modes, so one change there restyles
every overlay and the pin badge. `light` uses `light-background` and
`light-text`, and `dark` the other two. `auto` uses the light background, and for
text whichever of the two text colours reads on the background in use. `auto`
borders use `accent`, and `auto` errors use `error`. `backdrop:` is what covers the
desktop behind the exit confirmation, the screenshot and source pickers, and
Alt+Tab; `opacity` is from `0.0` to `1.0`. Palette and backdrop colours are
`#rgb` or `#rrggbb`.
Alt+Tab title bands and monitor badges remain
borderless regardless of this setting, matching old
Halley's label chrome.
Window preview textures use `decorations.border.radius`; the one surrounding
overlay border uses `overlays.radius`. Both settings use the same content-radius
semantics, so setting both to `8` produces matching curves.

When the configuration cannot be loaded, a notice says on which line and why, and
the last good one stays in use. `halleyctl config verify` lists everything that
is wrong.

Notification positions are `top-left`, `top-center`, `top-right`,
`bottom-left`, `bottom-center`, and `bottom-right`. Durations are positive
milliseconds. The renderer builds every card at its final pixel dimensions,
so changing its radius or output scale does not stretch a small blurred texture.
`offset-x` and `offset-y` are signed logical-pixel offsets from the selected notification
position. Both default to `0`, including generated/bootstrap configurations.
Positive values move right/down; negative values move left/up. They apply to
all notification cards and can be changed through normal configuration reload.

After a screenshot is saved from the native Print menu or `halleyctl capture`,
a notification shows an aspect-preserving image preview, its destination
directory, and **Copy** and **Open** buttons. Copy places the actual PNG image
on the clipboard for pasting into applications; the clipboard remains available after the card disappears.
Open launches the saved image with `xdg-open`, using the system's image viewer.
Pointer clicks and touches on the card are consumed without changing keyboard
focus or reaching the window beneath it.
Existing application drags and pointer constraints retain their input ownership.

The card stays visible while hovered, then restarts `success-duration-ms` when
the pointer leaves. Other notifications retain their normal timeout. Portal screenshot requests
return their saved path to the requesting application without displaying this local card.
Explicit output, window-ID, and rectangle captures through the SDK or CLI show
the same card without first opening selection UI. Add `--silent` to a CLI capture
or use SDK `CaptureOptions { silent: true }` to suppress the saved-image
notification. Silent mode does not suppress interactive selection. See
[screenshot automation](api.md#screenshots-and-automation).

## Zoom indicator

Camera zoom displays the affected monitor's live scale as `0.75x`, always with
two decimal places. The card appears immediately for keybind, wheel-bound,
reset, or compositor pinch zoom input and continues updating throughout the
smooth camera transition. Repeated input and live scale changes restart its
hold, so it does not begin fading while a longer zoom sequence is still moving.

`enabled false` disables and clears the indicator. `position` accepts the same
six values as notifications. Once input and camera motion have both stopped,
the final value remains fully visible for the positive `hold-duration-ms`, then
fades over the positive `fade-duration-ms`. It disappears without fading when
[`animations.overlay`](animations.md) or `animations.enabled` is off.

`background false` draws only the text. Because there is no card surface in
that mode, its border, blur, and shadow are removed too. `opacity` multiplies
the whole indicator's fade and is clamped from `0.0` to `1.0`. `text-size` is
clamped from `6` to `96` pixels. `text-colour`, `background-colour`,
`border-colour`, `borders`, and `radius`
override the corresponding shared overlay value only when present; otherwise
they inherit it. Both colour spellings are accepted, and colours use the same
`auto`, `system`, `light`, `dark`, and hex formats as the shared palette. A
private `radius` is clamped from `0` to `256` pixels. `borders` and `radius`
remain configured but have no visible effect while `background false`.

## Hints

Halley points out three features, once each, at the moment they would first
help: [Bring](bring.md) when a window ends up out of view, [Join](join.md) when
two windows stand next to each other, and [Carry](carry.md) when a window is
sent to another workspace. A hint names the key you have bound, and one without
a key is not shown. A feature you have already used is never pointed out.

Hints wait for the basics card to be dismissed, for other notices to go and for
fullscreen windows to leave, and there are at least two minutes between them.
They never take input, and nested sessions do not show them. `hints false` turns
them off, and `hint-duration-ms` is how long one stays. Which ones are done is
remembered in the same state file as the basics card.

## Basics card

Each Halley package version's first native session shows a **Halley
basics** card: the Field-first mental model plus the essential operations
(the launcher, moving a window, closing a window, zoom to fit, Bring, Join and Carry).

Each row names the chord actually bound to that action in the Field, read from
the keybinds when the card opens. With the defaults that is `Mod+D`,
`Mod+Left-drag`, `Mod+Q`, `Mod+O`, `Mod+B`, `Mod+J` and `Mod+C`, with `Mod` spelled as the
effective key: `Super` on a native session, `Alt` while nested under `--winit`.
A rebinding renames its row, and an unbound action reads **No shortcut**. When
no binding opens a common launcher, the first row names the terminal binding
instead. It reuses the
shared overlay surface,
typography, and transition timing described above, is centered on the focused
output, and never dims the desktop or opens a backdrop.

The card is non-modal. Only `Enter`, `Escape`, and the first pointer press or
touch are captured while it is visible; keys, pointer motion, scroll, and every
other action keep working, and each captured press is matched with its release so
no orphan event reaches a client. `Enter`, `Escape`, or a click fades the card
out and records the dismissal.

When Orca is enabled, Halley exposes the card's text, including each row's
bound chord, through the accessibility interface. The card can still be dismissed
with Enter or Escape.

Automatic display is native-only (not `--winit`) and occurs until the card
has been dismissed for the current compositor package version. Existing
configurations qualify too. Updating the compositor's version in `Cargo.toml`
re-offers the card on the next native launch; reinstalling the same version does
not reset it. Its contents can be updated with that release.

The dismissed version lives in `$XDG_STATE_HOME/halley/state.rune` (falling back
to `~/.local/state/halley/state.rune`), separate from configuration. Config
loading never rewrites it, and deleting it re-offers the card. Older unversioned
dismissal flags do not suppress the new version's introduction. Manual reopening always works,
with `halleyctl basics`.

## Configuration lifecycle

A configuration that loads successfully at startup, including an explicit
`halley -c PATH` or `halley --config PATH`, shows no notice. If the
configuration fails to load at startup, or any live reload is invalid, Halley
shows:

```text
Current configuration was unable to load properly. Run `halleyctl config verify` to see why.
```

The last valid configuration remains active. Correcting the file dismisses an
active error notice. File replacement, deletion, recreation, and ordinary
in-place edits are all observed.

### Errors and warnings

An **error** rejects the configuration. Anything Halley cannot use is an error:
a value of the wrong kind (`blur flase`, `size 2.5` where a whole number is
needed), a word that is not one of a setting's choices, a malformed colour, or a
binding that does not parse. Every error is reported, not just the first.

A **warning** does not stop the configuration from loading. Halley warns about:

- a setting or section it does not know, with the nearest real name;
- a key binding that looks like a mistyped action and so runs as a command;
- a number outside its limits, for which it uses the nearest limit;
- a setting or section written twice, when only the first counts;
- a [removed setting](older-spellings.md#removed-settings) that can be deleted.

`input:`, `view:` and `rules:` are stricter: an unknown setting there is an
error. Values you define at the top level for your own use are left alone.
Warnings show no notice on screen; they are in the terminal verifier and
Halley's log.

Use the terminal verifier to see them all, with their lines:

```text
halleyctl config edit
halleyctl config verify
halleyctl config verify -c PATH
halleyctl config verify --config PATH
```

Without `-c`, `halleyctl` asks the running compositor which file it selected.
If no compositor is reachable, it verifies the normal default configuration.
Verification is read-only: success exits 0, with or without warnings, a
rejected configuration exits 1,
and command or path-discovery errors exit 2.

## Exit confirmation

The `quit` keybind action and `halleyctl quit` open the same compositor-owned
confirmation. Enter stops Halley; Escape cancels. Other keyboard and pointer
input is held away from clients while the modal is active, but the focused
window beneath it is not changed.
