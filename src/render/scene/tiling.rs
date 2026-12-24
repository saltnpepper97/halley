//! Tiling: where a dragged window goes, and the handle of a gap.

use std::error::Error;

use crate::render::draw::DrawContext;
use crate::render::overlays::shell::{OverlayRgb, resolve_visuals};
use crate::render::scene::SceneElement;

pub(super) struct TilingRenderContext<'a> {
    pub state: &'a crate::shell::tiling::TilingState,
    pub config: &'a halley_config::Tiling,
    pub overlays: &'a halley_config::Overlays,
    pub decorations: &'a halley_config::Decorations,
    pub output: &'a str,
}

pub(super) fn tiling_elements(
    ctx: &mut DrawContext<'_>,
    context: TilingRenderContext<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = Vec::new();
    let config = context.config;
    let color = |chosen: Option<[f32; 3]>| {
        chosen.map_or_else(
            || {
                let halley_config::BorderColor { r, g, b } =
                    context.decorations.border_color_focused;
                [r, g, b].into()
            },
            OverlayRgb::from,
        )
    };
    let here = |shown: &Option<(String, _)>| {
        shown
            .as_ref()
            .filter(|(output, _)| output == context.output)
            .map(|(_, rect)| *rect)
    };
    let visuals = resolve_visuals(context.overlays);
    if let Some(rect) = here(&context.state.handle) {
        let color = color(config.handle_color);
        let style = visuals.outlined(color, 0, rect.size.w.min(rect.size.h) / 2);
        elements.push(SceneElement::UiCard(ctx.card(rect, style, color, 1.0)?));
    }
    if let Some(rect) = here(&context.state.outline) {
        let color = color(config.outline_color);
        let radius = context.decorations.border_radius_px;
        let fill = OverlayRgb {
            a: config.outline_fill,
            ..color
        };
        let style = visuals.outlined(color, config.outline_width, radius);
        elements.push(SceneElement::UiCard(ctx.card(rect, style, fill, 1.0)?));
    }
    Ok(elements)
}
