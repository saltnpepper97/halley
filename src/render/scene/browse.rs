//! The mosaic of windows that can be brought here.

use halley_config::Browse;

use super::picture::{PictureStyle, UnitPicture, border_color, unit_picture};
use super::*;
use crate::render::overlays::preview::OverlayPreviewRenderers;
use crate::render::overlays::shell::{
    OverlayRgb, OverlayVisuals, label_card_element, resolve_text,
};
use crate::shell::browse::{Choice, search};

/// The keys that do something now, and how many windows are marked.
fn hints(choice: Choice) -> String {
    let mut parts = Vec::new();
    if choice.marked > 0 {
        parts.push(format!("{} selected", choice.marked));
    }
    match choice.brings {
        0 => {}
        1 => parts.push("Enter  bring".into()),
        count => parts.push(format!("Enter  bring {count}")),
    }
    // Enter goes to a pinned window, which cannot come here.
    if choice.goes {
        let key = if choice.brings > 0 {
            "Shift+Enter"
        } else {
            "Enter"
        };
        parts.push(format!("{key}  go to"));
    }
    if let Some(marked) = choice.here {
        let key = if choice.in_bar { "Tab" } else { "Space" };
        let what = if marked { "unmark" } else { "mark" };
        parts.push(format!("{key}  {what}"));
        if choice.in_bar {
            parts.push("Down  windows".into());
        }
    }
    parts.push("Esc  cancel".into());
    parts.join("     ")
}

/// Strength of the titles of pictures that are not selected.
const QUIET: f32 = 0.7;
/// Space between text and the edge of its label.
const TEXT_PADDING: (i32, i32) = (8, 4);
/// Space between a picture and its title, and a place name and its corner.
const TITLE_GAP: i32 = 6;
const MARK_RADIUS: i32 = 3;
/// What matches in a title: a tint behind it, and a line under it.
const TINT: f32 = 0.3;
const UNDERLINE: i32 = 2;
const PLACE_INSET: i32 = 8;

pub(super) struct BrowseRenderContext<'a> {
    pub state: &'a crate::shell::browse::BrowseState,
    pub config: &'a Browse,
    pub pins: &'a halley_config::Pins,
    pub windows: &'a crate::window::records::WindowRecords,
    pub style: PictureStyle<'a>,
    pub shadow: halley_config::ShadowLayer,
    /// The monitor in the pixels the scene is built in.
    pub screen: Rectangle<i32, Physical>,
    pub now: std::time::Duration,
}

/// Which point of a label's top edge is given.
#[derive(Clone, Copy)]
enum Anchor {
    Middle,
    Left,
    Right,
}

struct Label<'a> {
    text: &'a str,
    at: (i32, i32),
    anchor: Anchor,
    color: OverlayRgb,
    fill: Option<OverlayRgb>,
    alpha: f32,
}

/// Front to back.
pub(super) fn browse_elements(
    renderer: &mut GlesRenderer,
    output: &Output,
    context: BrowseRenderContext<'_>,
    mut renderers: OverlayPreviewRenderers<'_>,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
    pin_renderer: &mut crate::render::pin::PinRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let BrowseRenderContext {
        state,
        config,
        pins,
        windows,
        style,
        shadow,
        screen,
        now,
    } = context;
    let name = output.name();
    let mut elements = Vec::new();
    let visuals = crate::render::overlays::shell::resolve_visuals(style.overlays);
    let color = |own: Option<[f32; 3]>, usual| own.unwrap_or_else(|| border_color(usual));
    let quiet = color(
        config.border_color,
        style.decorations.border_color_unfocused,
    );
    let active = color(
        config.active_border_color,
        style.decorations.border_color_focused,
    );
    let marked = color(
        config.marked_border_color,
        style.decorations.border_color_focused,
    );

    let shade = state.shade(&name, now);
    let query = shade.map_or("", |(_, line)| line.query);
    let highlight = config
        .highlight_color
        .unwrap_or(style.overlays.palette.accent)
        .into();

    for picture in state.pictures(&name, now) {
        let window = picture.window;
        let Some(root) = windows.record(window.id) else {
            continue;
        };
        if !picture.rect.overlaps(screen) {
            continue;
        }
        let mut card = Vec::new();
        let rect = picture.rect;
        let right = rect.loc.x + rect.size.w;
        if window.pinned
            && let Some(pin) = pin_renderer.element(
                renderer,
                &name,
                crate::render::pin::PinSlot::Picture(window.id.as_u64()),
                crate::render::pin::window_badge_rect(pins, rect, 1.0),
                picture.alpha,
                pins,
                style.overlays,
            )
        {
            card.push(SceneElement::Closing(pin));
        }
        if picture.marked {
            card.extend(mark(
                renderer,
                &mut renderers,
                style.overlays,
                rect,
                marked,
                picture.alpha,
            )?);
        }
        if let Some(place) = window.place.as_deref() {
            card.extend(label(
                renderer,
                &mut renderers,
                visuals,
                Label {
                    text: place,
                    at: (right - PLACE_INSET, rect.loc.y + PLACE_INSET),
                    anchor: Anchor::Right,
                    color: visuals.text,
                    fill: Some(visuals.fill),
                    alpha: picture.alpha,
                },
            )?);
        }
        let dialogs = window
            .members
            .iter()
            .filter(|id| **id != window.id)
            .filter_map(|id| windows.record(*id))
            .collect();
        let border = if picture.marked {
            marked
        } else if picture.selected {
            active
        } else if root.urgent {
            border_color(style.decorations.border_color_attention)
        } else {
            quiet
        };
        card.extend(unit_picture(
            renderer,
            &style,
            UnitPicture {
                root,
                dialogs,
                rect,
                alpha: picture.alpha,
                border,
                border_alpha: picture.alpha
                    * if picture.marked {
                        1.0
                    } else {
                        config.selected_strength(picture.stepped_back)
                    },
            },
            &mut renderers,
        )?);
        append_overlay_shadows(
            renderer,
            output,
            &format!("browse-{}", window.id.as_u64()),
            shadow,
            shadow_renderer,
            &mut card,
        )?;
        elements.extend(card);
        if config.titles
            && !style
                .privacy
                .redact_window(Some(&style.window_rules.applied(&root.surface)), false)
        {
            elements.extend(title_under(
                renderer,
                &mut renderers,
                visuals,
                highlight,
                &picture,
                query,
                config.border_width,
            )?);
        }
    }

    let Some((strength, line)) = shade else {
        return Ok(elements);
    };
    let usable = line.area;
    let middle = usable.loc.x + usable.size.w / 2;
    elements.extend(super::browse_search::search_elements(
        renderer,
        output,
        super::browse_search::SearchContext {
            line,
            config,
            visuals,
            palette: &style.overlays.palette,
            shadow,
            usable,
            strength,
        },
        &mut renderers,
        shadow_renderer,
    )?);
    if config.hints {
        let bottom = usable.loc.y + usable.size.h - config.gap / 2;
        crate::render::draw::DrawContext {
            renderer,
            ui: &mut *renderers.ui,
            text: &mut *renderers.text,
        }
        .push_hints(
            &mut elements,
            (middle, bottom).into(),
            &hints(line.choice),
            visuals,
            strength,
        )?;
    }
    elements.push(SceneElement::Border(crate::render::solid_color_element(
        renderers
            .ui
            .active_slot_id(crate::render::ui::UiSlot::BrowseBackdrop),
        screen,
        visuals.backdrop(strength),
    )));
    Ok(elements)
}

/// The tick on a marked window.
pub(super) fn mark(
    renderer: &mut GlesRenderer,
    renderers: &mut OverlayPreviewRenderers<'_>,
    overlays: &halley_config::Overlays,
    rect: Rectangle<i32, Physical>,
    fill: [f32; 3],
    alpha: f32,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    label(
        renderer,
        renderers,
        crate::render::overlays::shell::resolve_visuals(overlays),
        Label {
            text: "✓",
            at: (rect.loc.x + PLACE_INSET, rect.loc.y + PLACE_INSET),
            anchor: Anchor::Left,
            color: resolve_text(
                &overlays.palette,
                halley_config::OverlayColorMode::Auto,
                fill.into(),
            ),
            fill: Some(fill.into()),
            alpha,
        },
    )
}

fn label(
    renderer: &mut GlesRenderer,
    renderers: &mut OverlayPreviewRenderers<'_>,
    visuals: OverlayVisuals,
    label: Label<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = Vec::new();
    let rgb = label.color.bytes();
    let Some(text) = renderers.text.measure(renderer, label.text, rgb)? else {
        return Ok(elements);
    };
    let (pad_x, pad_y) = TEXT_PADDING;
    let size = (text.w + 2 * pad_x, text.h + 2 * pad_y);
    let x = match label.anchor {
        Anchor::Left => label.at.0,
        Anchor::Middle => label.at.0 - size.0 / 2,
        Anchor::Right => label.at.0 - size.0,
    };
    let origin = (x + pad_x, label.at.1 + pad_y).into();
    if let Some(text) = renderers
        .text
        .element(renderer, origin, label.text, rgb, label.alpha)?
    {
        elements.push(SceneElement::UiText(text.element));
    }
    if let Some(fill) = label.fill {
        elements.push(SceneElement::UiCard(label_card_element(
            renderer,
            renderers.ui,
            Rectangle::new((x, label.at.1).into(), size.into()),
            visuals,
            fill,
            label.alpha,
        )?));
    }
    Ok(elements)
}

/// A window's title under its picture, cut short where the picture ends, with
/// what was typed standing out.
fn title_under(
    renderer: &mut GlesRenderer,
    renderers: &mut OverlayPreviewRenderers<'_>,
    visuals: OverlayVisuals,
    highlight: OverlayRgb,
    picture: &crate::shell::browse::Picture<'_>,
    query: &str,
    border: i32,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let rect = picture.rect;
    // While searching, everything that matches is worth reading.
    let alpha = if picture.selected || !query.is_empty() {
        picture.alpha
    } else {
        picture.alpha * QUIET
    };
    let app = picture.window.app.as_deref();
    let title = match picture.window.title.trim() {
        "" => app.unwrap_or("Untitled window"),
        title => title,
    };
    // The width of one letter is near enough: the font is usually monospace.
    let rgb = visuals.text.bytes();
    let letter = renderers
        .text
        .measure(renderer, "n", rgb)?
        .map_or(8, |size| size.w.max(1));
    let room = (rect.size.w - 2 * TEXT_PADDING.0) / letter - 1;
    let caption = search::caption(title, app, query, room.max(3) as usize);
    let whole = format!("{}{}{}", caption.before, caption.hit, caption.after);
    let at = (
        rect.loc.x + rect.size.w / 2,
        rect.loc.y + rect.size.h + border + TITLE_GAP / 2,
    );
    let whole_label = Label {
        text: &whole,
        at,
        anchor: Anchor::Middle,
        color: visuals.text,
        fill: Some(visuals.fill),
        alpha,
    };
    if caption.hit.is_empty() {
        return label(renderer, renderers, visuals, whole_label);
    }

    let mut width = |text: &str| -> Result<i32, Box<dyn Error>> {
        let size = renderers.text.measure(renderer, text, rgb)?;
        Ok(size.map_or(0, |size| size.w))
    };
    // Measured from the start, since spaces at an end may have no width.
    let total = width(&whole)?;
    let hit_width = width(&caption.hit)?;
    let hit_start = width(&format!("{}{}", caption.before, caption.hit))? - hit_width;
    let after = caption.after.trim_start();
    let after_start = total - width(after)?;
    let left = at.0 - (total + 2 * TEXT_PADDING.0) / 2 + TEXT_PADDING.0;
    let top = at.1 + TEXT_PADDING.1;

    let mut elements = Vec::new();
    for (text, start, color) in [
        (caption.before.as_str(), 0, visuals.text),
        (caption.hit.as_str(), hit_start, visuals.text),
        (after, after_start, visuals.text),
    ] {
        let part = Label {
            text,
            at: (left + start - TEXT_PADDING.0, at.1),
            anchor: Anchor::Left,
            color,
            fill: None,
            alpha,
        };
        elements.extend(label(renderer, renderers, visuals, part)?);
    }
    let line = renderers.text.measure(renderer, &whole, rgb)?;
    let height = line.map_or(0, |size| size.h);
    let mark = (left + hit_start - 1, hit_width + 2);
    // The letters keep their colour, which reads on any theme.
    for (rect, fill, radius) in [
        (
            Rectangle::new((mark.0, top + height).into(), (mark.1, UNDERLINE).into()),
            highlight,
            1,
        ),
        (
            Rectangle::new((mark.0, top - 1).into(), (mark.1, height + 1).into()),
            visuals.fill.mix(highlight, TINT),
            MARK_RADIUS,
        ),
    ] {
        elements.push(SceneElement::UiCard(label_card_element(
            renderer,
            renderers.ui,
            rect,
            visuals.outlined(fill, 0, radius),
            fill,
            alpha,
        )?));
    }
    elements.push(SceneElement::UiCard(label_card_element(
        renderer,
        renderers.ui,
        Rectangle::new(
            (left - TEXT_PADDING.0, at.1).into(),
            (total + 2 * TEXT_PADDING.0, height + 2 * TEXT_PADDING.1).into(),
        ),
        visuals,
        visuals.fill,
        alpha,
    )?));
    Ok(elements)
}
