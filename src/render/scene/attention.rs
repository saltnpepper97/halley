//! The icons for windows out of sight that ask for attention.

use super::picture::border_color;
use super::*;
use crate::render::draw::DrawContext;
use crate::render::overlays::shell::resolve_visuals;
use crate::render::text::TRAILING_PAD;
use crate::shell::attention::{AttentionState, Call};

/// The width of the border around an icon.
const BORDER: i32 = 2;

pub(super) struct AttentionRenderContext<'a> {
    pub state: &'a AttentionState,
    pub windows: &'a crate::window::records::WindowRecords,
    pub window_rules: &'a crate::window::rules::WindowRulesState,
    pub privacy: CapturePrivacy,
    pub overlays: &'a halley_config::Overlays,
    pub decorations: &'a halley_config::Decorations,
    pub output: &'a str,
    pub now: std::time::Duration,
}

/// Front to back.
pub(super) fn attention_elements(
    draw: &mut DrawContext<'_>,
    context: AttentionRenderContext<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let mut elements = Vec::new();
    let AttentionRenderContext {
        state, output, now, ..
    } = context;
    let visuals = resolve_visuals(context.overlays);
    let color = visuals.text.bytes();
    let calling = border_color(context.decorations.border_color_attention).into();
    for sign in state.pictures(output, now) {
        let icon = sign.call.app.as_deref().and_then(|app| {
            draw.ui
                .app_icon_element(draw.renderer, app, sign.icon, sign.alpha)
        });
        if let Some(icon) = icon {
            elements.push(SceneElement::UiTexture(icon));
        } else {
            let letter = initial(sign.call);
            let size = draw.text_size(&letter, color)?;
            let origin = middle(sign.icon, size);
            draw.push_text(&mut elements, origin, &letter, color, sign.alpha)?;
        }
        if shows_title(&context, sign.call) {
            let title = &sign.call.title;
            let size = draw.text_size(title, color)?;
            sign.title_width.set(size.w);
            // It comes into view as the sign opens.
            let inside = clip(sign.rect, sign.icon);
            let origin = (sign.title_left, middle(sign.rect, size).y).into();
            if inside.size.w > 0
                && let Some(text) =
                    draw.text
                        .element(draw.renderer, origin, title, color, sign.alpha)?
                && let Some(text) =
                    CropRenderElement::from_element(text.element, Scale::from(1.0), inside)
            {
                elements.push(SceneElement::UiTextCropped(text));
            }
        }
        let card = visuals.outlined(calling, BORDER, sign.rect.size.h / 2);
        let card = draw.card(sign.rect, card, visuals.fill, sign.alpha)?;
        elements.push(SceneElement::UiCard(card));
    }
    if let Some((count, rect)) = state.more(output, now) {
        let text = format!("+{count}");
        let size = draw.text_size(&text, color)?;
        draw.push_text(&mut elements, middle(rect, size), &text, color, 1.0)?;
        let card = visuals.outlined(visuals.fill, 0, rect.size.h / 2);
        let card = draw.card(rect, card, visuals.fill, 1.0)?;
        elements.push(SceneElement::UiCard(card));
    }
    Ok(elements)
}

/// Whether a window rule lets the title be seen in what is being captured.
fn shows_title(context: &AttentionRenderContext<'_>, call: &Call) -> bool {
    context.windows.record(call.id).is_some_and(|record| {
        let rule = context.window_rules.applied(&record.surface);
        !context.privacy.redact_window(Some(&rule), false)
    })
}

/// For a window whose app has no icon.
fn initial(call: &Call) -> String {
    let name = call.app.as_deref().unwrap_or(&call.title);
    // Many are named like `org.mozilla.firefox`.
    let name = name.rsplit('.').next().unwrap_or(name);
    let letter = name.chars().find(|letter| letter.is_alphanumeric());
    letter.map_or_else(|| "?".into(), |letter| letter.to_uppercase().to_string())
}

fn middle(
    rect: Rectangle<i32, Physical>,
    size: smithay::utils::Size<i32, smithay::utils::Buffer>,
) -> smithay::utils::Point<i32, Physical> {
    (
        // Text has spare room after it, which is not to be centred with it.
        rect.loc.x + (rect.size.w - (size.w - TRAILING_PAD) + 1) / 2,
        rect.loc.y + (rect.size.h - size.h) / 2,
    )
        .into()
}

/// The part of a sign beside its icon, clear of its rounded end.
fn clip(
    rect: Rectangle<i32, Physical>,
    icon: Rectangle<i32, Physical>,
) -> Rectangle<i32, Physical> {
    let inset = icon.loc.y - rect.loc.y + BORDER;
    let (left, right) = (rect.loc.x, rect.loc.x + rect.size.w);
    let (icon_left, icon_right) = (icon.loc.x, icon.loc.x + icon.size.w);
    let (from, to) = if icon_left - left > right - icon_right {
        (left + inset, icon_left)
    } else {
        (icon_right, right - inset)
    };
    Rectangle::new(
        (from, rect.loc.y).into(),
        ((to - from).max(0), rect.size.h).into(),
    )
}
