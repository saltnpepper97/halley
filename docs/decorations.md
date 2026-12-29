# Window decorations

Halley draws one compositor-owned primary border around each managed top-level
window. The border and client content share a concentric rounded shape:

```rune
decorations:
  border:
    size 2
    radius 10
    colour-focused "#e8773a"
    colour-unfocused "#33363b"
    colour-attention "#ff3b5c"
  end

  resize-using-border true

  titlebars:
    enabled true
    button-position "right"
    title-position "center"
    show-buttons true
    show-carry-button true
    show-icons false
    show-title true
    # text-size 11
    radius 10
    height 32

    padding 8
    icon-size 16
    icon-gap 8
    title-max-width 240
    button-icon-size 16

    colour-focused "#e8773a"
    colour-unfocused "#24262a"
    colour-attention "#ff3b5c"
    foreground-colour-focused "#1b120c"
    foreground-colour-unfocused "#9aa0a8"
    foreground-colour-attention "#101418"
    button-hover-colour "#ffffff"
    button-pressed-colour "#101418"

    button-gap 0
    button-radius 0
    button-hover-opacity 0.18
    button-pressed-opacity 0.30
  end
end
```

`size` and `radius` are logical pixels, multiplied by the display scale, and follow camera zoom. `radius` describes
the client-content corner; the outer border radius is increased by `size`.
Setting `radius` to `0` restores square corners. Setting `size` to `0` hides the
border while retaining rounded client content.

The `attention` colours are for a window whose app asks for attention, such as a
chat with a new message. It keeps them until you focus it. Its picture in
[Browse](browse.md) and in the [Carry](carry.md) drawer gets the border too.

`resize-using-border` lets a managed window be resized by left-dragging its
outer edge or corner. The pointer uses an eight-pixel minimum on-screen grab
band, so thin and hidden borders remain usable. Set it to `false` to keep only
the compositor's modifier-based resize gesture.

An enabled titlebar supplies the top edge of a server-decorated window. The
border then paints only its left, right, and bottom edges. `titlebars.radius`
rounds only the titlebar's top corners; `border.radius` continues to round only
the client body's bottom corners. The requested titlebar `height` is clamped to
1-96 pixels and is raised internally when enabled buttons, the application
icon, or title text need more room. `titlebars.text-size` is clamped to 1-96
pixels and overrides the global `font.size` only for window titles; when omitted,
titles continue to inherit the global size.

The titlebar's outer top edge and corners participate in border resizing.
On resizable floating windows, the outermost eight screen pixels take priority
over an overlapping titlebar button, leaving the button interior clickable.
When border resizing is disabled or unavailable, buttons retain their full
hitboxes. The rest of the titlebar keeps its existing move and double-click
behavior.

Title text is ellipsized at `title-max-width` (16 to 4096 pixels), scaled with
the window, or sooner when buttons and the application icon leave less room. A centered title group stays
at the titlebar's true geometric center; controls and the pin badge reduce its
width symmetrically rather than displacing it.

Buttons are ordered close/maximize/carry on the left and carry/maximize/close on
the right.
There is no minimize button, because Halley has no minimized state. The low
line picks the window up to [carry](carry.md) it; `show-carry-button false`
hides it. Hover and pressed colors tint both the
button glyph and a translucent highlight behind it. When one colour does not suit
both a light and a dark titlebar, `button-hover-colour-focused`,
`button-hover-colour-unfocused`, `button-pressed-colour-focused` and
`button-pressed-colour-unfocused` set them apart. Without them, and on a titlebar
that asks for attention, `button-hover-colour` and `button-pressed-colour` apply.
A field-maximized window uses the
unmaximize glyph so the button reflects the action it will perform.

`padding` (0 to 96) is the space between the title group and the buttons or the
titlebar's end. `icon-size` (8 to 64) and `icon-gap` (0 to 96) set the
application icon and its distance from the title, and `button-icon-size` (8 to
64) the symbols on the buttons, which shrink to fit a low titlebar.

The highlight fills the button's whole slot and is cut to the window's rounded
corner. `button-gap` (0 to 48) leaves space around it, though it never gets
smaller than the symbol, and `button-radius` (0 to 96) rounds its corners. The
clickable area stays the whole slot.

| Look | `button-gap` | `button-radius` |
|---|---|---|
| Full slot | 0 | 0 |
| Rounded square | 4 | 6 |
| Circle | 4 | 12 or more |

`button-hover-opacity` and `button-pressed-opacity` (0 to 1) are how strong it is.
At 0 there is no highlight, and only the symbol changes color.

`title-position` accepts `"left"`, `"center"`, or `"right"`. The application
icon, when enabled, sits immediately before the title and follows it as one
aligned group. Left- and right-aligned groups use the space not occupied by
window buttons. Centered groups are fixed at the true titlebar center and are
ellipsized as needed so they cannot overlap controls or the pin badge.

Field-maximized windows retain their rounded border. Entering true fullscreen
removes compositor chrome immediately, while the client content and geometry
continue animating. The fullscreen surface is square and eligible for direct
scanout from its first presented frame. Mod+Shift+F keeps native clients
protocol-windowed so a later F11 or HTML fullscreen request can trigger a fresh
client reflow. Halley retains the tiled-edge hints in this mode to keep
client-drawn corners square; client-owned fullscreen uses the fullscreen state
instead.

Leaving fullscreen keeps compositor chrome hidden during the early return
motion, then gradually fades it into place from 65% to 90% of the existing
animation timeline. Chrome is fully visible before the final settling tail,
and the fade scales with the configured motion duration. The titlebar, body
borders, shadow, and pin badge remain attached to the animated client rectangle
and share one fade. Their pointer hitboxes follow the same geometry. Fully
invisible chrome has no pointer hitboxes.
Snapshot-based fullscreen and maximize transitions blend both client images
inside the same animated rectangle and rounded edge. The blend starts when the
new buffer is accepted; reduced-size images use extra texture samples to reduce
shimmering. [XWayland games](xwayland.md#fullscreen-and-game-mode-changes) use live
frames during the same geometry animation.
After the client commits its windowed state, eligible Field pans can run during
the remaining return animation. Panning moves its windowed destination and
keeps the usual easing and momentum, without cancelling the animation or
resetting the camera when it finishes.
Disabling fullscreen animations restores chrome immediately. Client-drawn
titlebars remain part of the application's own content.

Window screenshots, window screencasts, and Alt+Tab previews include the server titlebar and border. Popups, override-redirect X11
surfaces, and layer-shell surfaces are not decorated.

## Future custom button SVGs

Halley's built-in button artwork and future user-provided artwork are alpha
masks. Source RGB colors are ignored; Halley applies normal, hover, pressed,
and disabled colors. Author each button on a square canvas with a finite square
`viewBox`, a transparent background, one monochrome silhouette, and comfortable
padding around every edge. Convert text and strokes to paths and export as
plain SVG when practical.

Button files must not contain scripts, animation, external references,
embedded bitmap images, fonts, filters, gradients, or masks. Inkscape metadata
is harmless and may remain. Custom file-path settings are not exposed yet;
when they are added, invalid assets will fall back to the matching bundled
button and emit a precise warning.
