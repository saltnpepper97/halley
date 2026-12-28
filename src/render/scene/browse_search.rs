//! The search field above the mosaic, and the note that nothing was found.

use halley_config::Browse;
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::utils::Point;

use super::*;
use crate::render::overlays::icons::{self, Icon};
use crate::render::overlays::preview::OverlayPreviewRenderers;
use crate::render::overlays::shell::{OverlayRgb, OverlayVisuals, card_element};
use crate::shell::browse::{Bar, Line, search};

const PROMPT: &str = "Type to find a window";
const NOTHING_LEFT: (&str, &str) = (
    "Nothing is out of sight",
    "Every window is already in front of you",
);
const TRY_AGAIN: &str = "Backspace to change it, Esc to close";

/// Space between the icon, the text and the count.
const GAP: i32 = 12;
const CARET_WIDTH: i32 = 2;
/// How strongly the accent marks selected text.
const SELECTION: f32 = 0.4;
/// Most of the monitor's width the field takes for a long search.
const WIDEST: f32 = 0.7;
const NOTE_PADDING: (i32, i32) = (36, 28);
const NOTE_ICON: i32 = 44;
/// The most letters of a search the note repeats.
const NOTE_LETTERS: usize = 28;

pub(super) struct SearchContext<'a> {
    pub line: Line<'a>,
    pub config: &'a Browse,
    pub visuals: OverlayVisuals,
    pub palette: &'a halley_config::Palette,
    pub shadow: halley_config::ShadowLayer,
    /// The part of the monitor panels leave free.
    pub usable: Rectangle<i32, Physical>,
    pub strength: f32,
}

/// Grows everything in the field about its middle.
#[derive(Clone, Copy)]
struct Swell {
    middle: Point<f64, Physical>,
    scale: f64,
}

impl Swell {
    fn rect(self, rect: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        let edge = |at: i32, middle: f64| ((f64::from(at) - middle) * self.scale + middle).round();
        let (left, top) = (
            edge(rect.loc.x, self.middle.x) as i32,
            edge(rect.loc.y, self.middle.y) as i32,
        );
        let right = edge(rect.loc.x + rect.size.w, self.middle.x) as i32;
        let bottom = edge(rect.loc.y + rect.size.h, self.middle.y) as i32;
        Rectangle::new((left, top).into(), (right - left, bottom - top).into())
    }
}

/// Front to back.
pub(super) fn search_elements(
    renderer: &mut GlesRenderer,
    output: &Output,
    context: SearchContext<'_>,
    renderers: &mut OverlayPreviewRenderers<'_>,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = field(renderer, output, &context, renderers, shadow_renderer)?;
    elements.extend(note(
        renderer,
        output,
        &context,
        renderers,
        shadow_renderer,
    )?);
    Ok(elements)
}

fn field(
    renderer: &mut GlesRenderer,
    output: &Output,
    context: &SearchContext<'_>,
    renderers: &mut OverlayPreviewRenderers<'_>,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let SearchContext {
        line,
        config,
        visuals,
        palette,
        shadow,
        usable,
        strength,
    } = *context;
    let usual = renderers.text.font_size();
    let size = search::text_size(config, usual);
    let height = search::height(config, usual);
    let icon = i32::from(size) * 5 / 4;
    let missed = !line.query.is_empty() && line.found == 0;
    // Whether the keys are for it, or that it finds nothing.
    let mood = if missed {
        visuals.error
    } else if line.choice.in_bar {
        palette.accent.into()
    } else {
        visuals.subtext
    };
    let count = match (line.query, line.found, line.total) {
        (_, _, 0) => String::new(),
        ("", _, 1) => "1 window".to_string(),
        ("", _, total) => format!("{total} windows"),
        (_, found, total) => format!("{found} of {total}"),
    };
    let count_rgb = visuals.subtext.bytes();
    let count_size = renderers
        .text
        .measure(renderer, &count, count_rgb)?
        .map_or((0, 0), |size| (size.w, size.h));

    let (pad_x, _) = search::PADDING;
    let around = 2 * pad_x + icon + 2 * GAP + CARET_WIDTH + count_size.0;
    let widest =
        ((usable.size.w as f32 * WIDEST) as i32).max(config.search_width.min(usable.size.w));
    let text_rgb = if line.query.is_empty() {
        visuals.subtext
    } else {
        visuals.text
    }
    .bytes();
    let letter = renderers
        .text
        .measure_at_size(renderer, "n", text_rgb, size)?
        .map_or(8, |size| size.w.max(1));
    let room = ((widest - around) / letter - 1).max(3) as usize;
    let seen = line.search.window(room);
    let text = if line.query.is_empty() {
        PROMPT
    } else {
        &line.query[seen.clone()]
    };
    let text_size = renderers
        .text
        .measure_at_size(renderer, text, text_rgb, size)?
        .map_or((0, 0), |size| (size.w, size.h));
    let width = (around + text_size.0).clamp(config.search_width.min(widest), widest);
    let place = Rectangle::<i32, Physical>::new(
        (
            usable.loc.x + (usable.size.w - width) / 2,
            usable.loc.y + search::top(config, usual),
        )
            .into(),
        (width, height).into(),
    );
    let swell = Swell {
        middle: (
            f64::from(place.loc.x) + f64::from(width) / 2.0,
            f64::from(place.loc.y) + f64::from(height) / 2.0,
        )
            .into(),
        scale: f64::from(1.0 + (config.search_grow - 1.0) * line.swell),
    };
    let centered = |height: i32| place.loc.y + (place.size.h - height) / 2;

    let mut elements = Vec::new();
    let text_x = place.loc.x + pad_x + icon + GAP;
    let text_place = Rectangle::new((text_x, centered(text_size.1)).into(), text_size.into());
    if let Some(text) = renderers.text.element_scaled_at_size(
        renderer,
        swell.rect(text_place),
        text,
        text_rgb,
        strength,
        size,
    )? {
        elements.push(SceneElement::UiText(text.element));
    }
    let count_place = Rectangle::new(
        (
            place.loc.x + width - pad_x - count_size.0,
            centered(count_size.1),
        )
            .into(),
        count_size.into(),
    );
    if let Some(count) = renderers.text.element_scaled(
        renderer,
        swell.rect(count_place),
        &count,
        count_rgb,
        strength,
    )? {
        elements.push(SceneElement::UiText(count.element));
    }
    elements.push(symbol(
        renderer,
        mood,
        swell.rect(Rectangle::new(
            (place.loc.x + pad_x, centered(icon)).into(),
            (icon, icon).into(),
        )),
        strength,
    )?);
    // How far into the field a place in the search is.
    let mut reach = |renderer: &mut GlesRenderer, at: usize| -> Result<i32, Box<dyn Error>> {
        let before = &line.query[seen.start..at.clamp(seen.start, seen.end)];
        let width = renderers
            .text
            .measure_at_size(renderer, before, text_rgb, size)?;
        Ok(width.map_or(0, |size| size.w))
    };
    let selected = line.search.selection();
    let selected = (
        reach(renderer, selected.start)?,
        reach(renderer, selected.end)?,
    );
    // Where the next letter goes: before the hint, or in what was typed.
    let caret_x = if line.query.is_empty() {
        text_x - CARET_WIDTH * 2
    } else {
        text_x + reach(renderer, line.search.caret())?
    };
    let caret_height = i32::from(size) * 5 / 4;
    let caret = OverlayRgb::from(palette.accent);
    // Where a click goes.
    let letters = line.query[seen.clone()]
        .char_indices()
        .map(|(at, _)| seen.start + at)
        .chain([seen.end])
        .map(|at| {
            let x = f64::from(text_x + reach(renderer, at)?);
            Ok((at, (x - swell.middle.x) * swell.scale + swell.middle.x))
        })
        .collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    *line.bar.borrow_mut() = Bar {
        rect: swell.rect(place),
        letters,
    };
    if line.choice.in_bar {
        elements.push(SceneElement::UiCard(card_element(
            renderer,
            renderers.ui,
            swell.rect(Rectangle::new(
                (caret_x, centered(caret_height)).into(),
                (CARET_WIDTH, caret_height).into(),
            )),
            visuals.outlined(caret, 0, 1),
            caret,
            strength,
        )?));
    }

    if line.choice.in_bar && selected.1 > selected.0 {
        let fill = visuals.fill.mix(caret, SELECTION);
        elements.push(SceneElement::UiCard(card_element(
            renderer,
            renderers.ui,
            swell.rect(Rectangle::new(
                (text_x + selected.0, centered(caret_height)).into(),
                (selected.1 - selected.0, caret_height).into(),
            )),
            visuals.outlined(fill, 0, 3),
            fill,
            strength,
        )?));
    }

    let border = visuals.border_px.round() as i32;
    let radius = visuals.radius.round() as i32;
    let mut card = vec![SceneElement::UiCard(card_element(
        renderer,
        renderers.ui,
        swell.rect(place),
        visuals.outlined(mood, border, radius),
        visuals.fill,
        strength,
    )?)];
    append_overlay_shadows(
        renderer,
        output,
        "browse-search",
        shadow,
        shadow_renderer,
        &mut card,
    )?;
    elements.extend(card);
    Ok(elements)
}

/// A card in the middle that says nothing was found.
fn note(
    renderer: &mut GlesRenderer,
    output: &Output,
    context: &SearchContext<'_>,
    renderers: &mut OverlayPreviewRenderers<'_>,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let SearchContext {
        line,
        config,
        visuals,
        shadow,
        usable,
        strength,
        ..
    } = *context;
    let alpha = strength * line.nothing;
    let mut elements = Vec::new();
    if alpha <= 0.001 {
        return Ok(elements);
    }
    let (title, detail) = if line.missed.is_empty() {
        (NOTHING_LEFT.0.to_string(), NOTHING_LEFT.1)
    } else {
        let missed = search::tail(line.missed, NOTE_LETTERS);
        (
            format!("No window matches \u{201c}{missed}\u{201d}"),
            TRY_AGAIN,
        )
    };
    let size = search::text_size(config, renderers.text.font_size());
    let title_rgb = visuals.text.bytes();
    let detail_rgb = visuals.subtext.bytes();
    let title_size = renderers
        .text
        .measure_at_size(renderer, &title, title_rgb, size)?
        .map_or((0, 0), |size| (size.w, size.h));
    let detail_size = renderers
        .text
        .measure(renderer, detail, detail_rgb)?
        .map_or((0, 0), |size| (size.w, size.h));
    let width = title_size.0.max(detail_size.0) + 2 * NOTE_PADDING.0;
    let height = NOTE_ICON + title_size.1 + detail_size.1 + 2 * GAP + 2 * NOTE_PADDING.1;
    let place = Rectangle::<i32, Physical>::new(
        (
            usable.loc.x + (usable.size.w - width) / 2,
            usable.loc.y + (usable.size.h - height) / 2,
        )
            .into(),
        (width, height).into(),
    );
    let middle = |width: i32| place.loc.x + (place.size.w - width) / 2;
    let icon_y = place.loc.y + NOTE_PADDING.1;
    let title_y = icon_y + NOTE_ICON + GAP;
    let detail_y = title_y + title_size.1 + GAP;
    elements.push(symbol(
        renderer,
        visuals.subtext,
        Rectangle::new(
            (middle(NOTE_ICON), icon_y).into(),
            (NOTE_ICON, NOTE_ICON).into(),
        ),
        alpha,
    )?);
    if let Some(text) = renderers.text.element_at_size(
        renderer,
        (middle(title_size.0), title_y).into(),
        &title,
        title_rgb,
        alpha,
        size,
    )? {
        elements.push(SceneElement::UiText(text.element));
    }
    if let Some(text) = renderers.text.element(
        renderer,
        (middle(detail_size.0), detail_y).into(),
        detail,
        detail_rgb,
        alpha,
    )? {
        elements.push(SceneElement::UiText(text.element));
    }
    let mut card = vec![SceneElement::UiCard(card_element(
        renderer,
        renderers.ui,
        place,
        visuals.informing(),
        visuals.fill,
        alpha,
    )?)];
    append_overlay_shadows(
        renderer,
        output,
        "browse-nothing",
        shadow,
        shadow_renderer,
        &mut card,
    )?;
    elements.extend(card);
    Ok(elements)
}

fn symbol(
    renderer: &mut GlesRenderer,
    color: OverlayRgb,
    place: Rectangle<i32, Physical>,
    alpha: f32,
) -> Result<SceneElement, Box<dyn Error>> {
    let icon = icons::buffer(color.bytes(), Icon::Search)?;
    let icon = MemoryRenderBufferRenderElement::from_buffer(
        renderer,
        place.loc.to_f64(),
        &icon,
        Some(alpha),
        Some(icons::whole()),
        Some(place.size.to_logical(1)),
        Kind::Unspecified,
    )?;
    Ok(SceneElement::ScreenshotPreview(icon))
}
