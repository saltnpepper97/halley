//! The small sign that windows wait behind the tiles of a monitor.

use smithay::utils::Point;

use super::*;
use crate::render::draw::DrawContext;
use crate::render::overlays::shell::resolve_visuals;
use crate::render::text::TRAILING_PAD;
use crate::shell::behind::{BehindState, Waiting};

pub(super) struct BehindRenderContext<'a> {
    pub state: &'a BehindState,
    pub windows: &'a crate::window::records::WindowRecords,
    pub window_rules: &'a crate::window::rules::WindowRulesState,
    pub privacy: CapturePrivacy,
    pub overlays: &'a halley_config::Overlays,
    pub output: &'a str,
    pub now: std::time::Duration,
}

/// Front to back.
pub(super) fn sign_elements(
    draw: &mut DrawContext<'_>,
    context: BehindRenderContext<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = Vec::new();
    let Some(sign) = context.state.picture(context.output, context.now) else {
        return Ok(elements);
    };
    let visuals = resolve_visuals(context.overlays);
    let color = visuals.text.bytes();
    let fixed = sign.fixed;

    // One tile in front of another.
    let inset = fixed.size.h / 4;
    let side = fixed.size.h - 2 * inset;
    let tile = side * 7 / 10;
    let corner = fixed.loc + Point::from((inset + inset / 2, inset));
    let at = |shift: i32| Rectangle::new(corner + Point::from((shift, shift)), (tile, tile).into());
    let radius = (tile / 5).max(1);
    let front = visuals.outlined(visuals.text, 1, radius);
    elements.push(SceneElement::UiCard(draw.card(
        at(side - tile),
        front,
        visuals.fill,
        sign.alpha,
    )?));
    let accent = context.overlays.palette.accent.into();
    let back = visuals.outlined(accent, 0, radius);
    elements.push(SceneElement::UiCard(draw.card(
        at(0),
        back,
        accent,
        sign.alpha,
    )?));

    let count = sign.waiting.count.to_string();
    let size = draw.text_size(&count, color)?;
    let left = corner.x + side;
    let room = fixed.loc.x + fixed.size.w - left;
    let origin = (
        left + (room - (size.w - TRAILING_PAD)) / 2,
        fixed.loc.y + (fixed.size.h - size.h) / 2,
    );
    draw.push_text(&mut elements, origin.into(), &count, color, sign.alpha)?;

    if shows_title(&context, sign.waiting) {
        let text = label(sign.waiting);
        let size = draw.text_size(&text, color)?;
        sign.text_width.set(size.w);
        let origin = (sign.text.loc.x, fixed.loc.y + (fixed.size.h - size.h) / 2).into();
        if sign.text.size.w > 0
            && let Some(text) =
                draw.text
                    .element(draw.renderer, origin, &text, color, sign.alpha)?
            && let Some(text) =
                CropRenderElement::from_element(text.element, Scale::from(1.0), sign.text)
        {
            elements.push(SceneElement::UiTextCropped(text));
        }
    }
    let card = visuals.outlined(visuals.fill, 0, sign.rect.size.h / 2);
    let card = draw.card(sign.rect, card, visuals.fill, sign.alpha)?;
    elements.push(SceneElement::UiCard(card));
    Ok(elements)
}

fn label(waiting: &Waiting) -> String {
    match &waiting.key {
        Some(key) => format!("{}   {key}", waiting.title),
        None => waiting.title.clone(),
    }
}

/// Whether a window rule lets the title be seen in what is being captured.
fn shows_title(context: &BehindRenderContext<'_>, waiting: &Waiting) -> bool {
    context.windows.record(waiting.next).is_some_and(|record| {
        let rule = context.window_rules.applied(&record.surface);
        !context.privacy.redact_window(Some(&rule), false)
    })
}
