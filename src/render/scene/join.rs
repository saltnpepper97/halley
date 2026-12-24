//! Choosing a window to join: letters on the ones that can be, and everything
//! else dimmed.

use std::error::Error;

use halley_core::join::Side;
use smithay::backend::renderer::Color32F;
use smithay::backend::renderer::element::utils::CropRenderElement;
use smithay::utils::{Physical, Point, Rectangle};

use crate::render::draw::DrawContext;
use crate::render::overlays::shell::{OverlayRgb, OverlayVisuals, resolve_text, resolve_visuals};
use crate::render::scene::SceneElement;
use crate::shell::join::{Choosing, LocalRect, Window};

/// How much of the dimming the wallpaper gets.
const BACKGROUND_DIM: f32 = 0.45;
/// Space between a letter and the edge of its card.
const PADDING: (i32, i32) = (10, 5);
/// Distance of the direction marks from where the drag began.
const COMPASS: i32 = 34;

pub(super) struct JoinRenderContext<'a> {
    pub state: &'a crate::shell::join::JoinState,
    pub config: &'a halley_config::Join,
    pub overlays: &'a halley_config::Overlays,
    pub decorations: &'a halley_config::Decorations,
    pub output: &'a str,
    pub font_size: u16,
}

pub(super) fn join_elements(
    ctx: &mut DrawContext<'_>,
    context: JoinRenderContext<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = Vec::new();
    if let Some(rect) = context.state.handle {
        let color = context
            .config
            .handle_color
            .map_or_else(|| focused_border(context.decorations), OverlayRgb::from);
        let style =
            resolve_visuals(context.overlays).outlined(color, 0, rect.size.w.min(rect.size.h) / 2);
        elements.push(SceneElement::UiCard(ctx.card(rect, style, color, 1.0)?));
    }
    let Some(choosing) = context
        .state
        .choosing()
        .filter(|choosing| choosing.output == context.output)
    else {
        return Ok(elements);
    };
    let config = context.config;
    let accent = config
        .outline_color
        .map_or_else(|| focused_border(context.decorations), OverlayRgb::from);
    let visuals = resolve_visuals(context.overlays);
    let on_accent = resolve_text(
        &context.overlays.palette,
        halley_config::OverlayColorMode::Auto,
        accent,
    );
    let size = config.hint_size.unwrap_or(context.font_size);

    if let Some(drag) = choosing.drag {
        let from: Point<i32, Physical> = drag.from.to_i32_round();
        for (side, mark, offset) in [
            (Side::Left, "←", (-COMPASS, 0)),
            (Side::Right, "→", (COMPASS, 0)),
            (Side::Up, "↑", (0, -COMPASS)),
            (Side::Down, "↓", (0, COMPASS)),
        ] {
            let chosen = drag.side == Some(side);
            let (color, fill) = if chosen {
                (on_accent, accent)
            } else {
                (visuals.subtext, visuals.fill)
            };
            let at = (from.x + offset.0, from.y + offset.1).into();
            chip(ctx, &mut elements, at, mark, size, visuals, color, fill)?;
        }
    }
    for candidate in &choosing.candidates {
        if choosing.shows_hint(candidate) && !candidate.hint.is_empty() {
            let hint = candidate.hint.to_uppercase();
            let picked = choosing.partner == Some(candidate.id);
            let (color, fill) = if picked {
                (on_accent, accent)
            } else {
                (visuals.text, visuals.fill)
            };
            chip(
                ctx,
                &mut elements,
                candidate.spot,
                &hint,
                size,
                visuals,
                color,
                fill,
            )?;
        }
    }
    let hints = if choosing.partner.is_some() {
        "Arrows  pick a side     Backspace  choose again     Esc  cancel"
    } else {
        "Letter or mouse  pick a window     Esc  cancel"
    };
    let usable = choosing.view.usable;
    let bottom = (
        usable.loc.x + usable.size.w / 2,
        usable.loc.y + usable.size.h - 24,
    );
    ctx.push_hints(&mut elements, bottom.into(), hints, visuals, 1.0)?;

    // Front to back, so that no outline shows through a window above it.
    for (index, window) in choosing.view.windows.iter().enumerate() {
        let chosen = window.id == choosing.anchor || Some(window.id) == choosing.partner;
        if window.main && chosen {
            let above = &choosing.view.windows[..index];
            outline(
                ctx,
                &mut elements,
                window.rect,
                above,
                &context,
                visuals,
                accent,
            )?;
        }
    }
    dim(ctx, &mut elements, choosing, config.dim);
    Ok(elements)
}

fn focused_border(decorations: &halley_config::Decorations) -> OverlayRgb {
    let halley_config::BorderColor { r, g, b } = decorations.border_color_focused;
    [r, g, b].into()
}

#[allow(clippy::too_many_arguments)]
fn chip(
    ctx: &mut DrawContext<'_>,
    elements: &mut Vec<SceneElement>,
    middle: Point<i32, Physical>,
    text: &str,
    size_px: u16,
    visuals: OverlayVisuals,
    color: OverlayRgb,
    fill: OverlayRgb,
) -> Result<(), Box<dyn Error>> {
    let Some(size) = ctx
        .text
        .measure_at_size(ctx.renderer, text, color.bytes(), size_px)?
    else {
        return Ok(());
    };
    // Never narrower than tall, so single letters look alike.
    let height = size.h + 2 * PADDING.1;
    let width = (size.w + 2 * PADDING.0).max(height);
    let card = Rectangle::<i32, Physical>::new(
        (middle.x - width / 2, middle.y - height / 2).into(),
        (width, height).into(),
    );
    let origin = (middle.x - size.w / 2, middle.y - size.h / 2).into();
    if let Some(text) =
        ctx.text
            .element_at_size(ctx.renderer, origin, text, color.bytes(), 1.0, size_px)?
    {
        elements.push(SceneElement::UiText(text.element));
    }
    elements.push(SceneElement::UiCard(ctx.card(
        card,
        visuals.label_chrome(),
        fill,
        0.97,
    )?));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn outline(
    ctx: &mut DrawContext<'_>,
    elements: &mut Vec<SceneElement>,
    rect: LocalRect,
    above: &[Window],
    context: &JoinRenderContext<'_>,
    visuals: OverlayVisuals,
    color: OverlayRgb,
) -> Result<(), Box<dyn Error>> {
    let width = context.config.outline_width;
    if width <= 0 {
        return Ok(());
    }
    let around = Rectangle::new(
        (rect.loc.x - width, rect.loc.y - width).into(),
        (rect.size.w + 2 * width, rect.size.h + 2 * width).into(),
    );
    let style = visuals.outlined(color, width, context.decorations.border_radius_px);
    let nothing = OverlayRgb {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    };
    for part in around.subtract_rects(above.iter().map(|window| window.rect)) {
        let card = ctx.card(around, style, nothing, 1.0)?;
        if let Some(card) = CropRenderElement::from_element(card, 1.0, part) {
            elements.push(SceneElement::UiCardCropped(card));
        }
    }
    Ok(())
}

/// Darken what cannot be chosen, and the wallpaper a little.
fn dim(ctx: &mut DrawContext<'_>, elements: &mut Vec<SceneElement>, choosing: &Choosing, dim: f32) {
    let screen = choosing.view.screen;
    let mut covered = Vec::<LocalRect>::new();
    let mut slot = 0;
    let mut shade = |rects: Vec<LocalRect>, strength: f32| {
        for rect in rects {
            let id = ctx
                .ui
                .active_slot_id(crate::render::ui::UiSlot::JoinShade(slot));
            slot += 1;
            elements.push(SceneElement::Border(crate::render::solid_color_element(
                id,
                rect,
                Color32F::new(0.0, 0.0, 0.0, strength),
            )));
        }
    };
    for window in &choosing.view.windows {
        let Some(rect) = window.rect.intersection(screen) else {
            continue;
        };
        if !choosing.stands_out(window) {
            shade(rect.subtract_rects(covered.iter().copied()), dim);
        }
        covered.push(rect);
    }
    shade(screen.subtract_rects(covered), dim * BACKGROUND_DIM);
}
