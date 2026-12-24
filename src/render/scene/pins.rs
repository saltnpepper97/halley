//! The small sign that the pinned windows of a monitor are hidden.

use super::picture::border_color;
use super::*;
use crate::render::draw::DrawContext;
use crate::render::overlays::shell::resolve_visuals;
use crate::render::pin::{PinRenderer, PinSlot};
use crate::shell::pins::Sign;

/// Front to back.
pub(super) fn sign_elements(
    draw: &mut DrawContext<'_>,
    pin: &mut PinRenderer,
    output: &str,
    sign: Sign,
    pins: &halley_config::Pins,
    overlays: &halley_config::Overlays,
    decorations: &halley_config::Decorations,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = Vec::new();
    let visuals = resolve_visuals(overlays);
    if let Some(pin) = pin.element(
        draw.renderer,
        output,
        PinSlot::Hidden,
        sign.pin,
        sign.alpha,
        pins,
        overlays,
    ) {
        elements.push(SceneElement::Closing(pin));
    }
    let count = sign.count.to_string();
    let color = visuals.text.bytes();
    let size = draw.text_size(&count, color)?;
    let left = sign.pin.loc.x + sign.pin.size.w;
    let room = sign.rect.loc.x + sign.rect.size.w - left;
    let origin = (
        left + (room - size.w) / 2,
        sign.rect.loc.y + (sign.rect.size.h - size.h) / 2,
    );
    draw.push_text(&mut elements, origin.into(), &count, color, sign.alpha)?;
    let (border, width) = if sign.urgent {
        (border_color(decorations.border_color_attention).into(), 2)
    } else {
        (visuals.fill, 0)
    };
    let visuals = visuals.outlined(border, width, sign.rect.size.h / 2);
    let card = draw.card(sign.rect, visuals, visuals.fill, sign.alpha)?;
    elements.push(SceneElement::UiCard(card));
    Ok(elements)
}
