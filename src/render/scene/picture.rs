//! A window with its dialogs as one small live picture with a border.

use super::overview::{preview_card_rect, preview_chrome_visible, push_live_preview};
use super::*;
use crate::render::overlays::preview::OverlayPreviewRenderers;
use crate::render::ui::OverlayCardStyle;
use crate::window::records::WindowRecord;

pub(super) type Rgb = [f32; 3];

pub(super) fn border_color(color: halley_config::BorderColor) -> Rgb {
    [color.r, color.g, color.b]
}

pub(super) fn opaque([r, g, b]: Rgb) -> (f32, f32, f32, f32) {
    (r, g, b, 1.0)
}

/// What every picture on a monitor has in common.
pub(super) struct PictureStyle<'a> {
    pub window_rules: &'a crate::window::rules::WindowRulesState,
    pub decorations: &'a halley_config::Decorations,
    pub font: &'a halley_config::Font,
    pub overlays: &'a halley_config::Overlays,
    pub fullscreen: &'a crate::wayland::fullscreen::FullscreenManager,
    pub privacy: CapturePrivacy,
    pub radius: i32,
    pub border_width: i32,
}

pub(super) struct UnitPicture<'a> {
    pub root: &'a WindowRecord,
    /// The window it is joined to, which is also among the others.
    pub partner: Option<&'a WindowRecord>,
    /// The windows over it, from front to back.
    pub dialogs: Vec<&'a WindowRecord>,
    pub rect: Rectangle<i32, Physical>,
    pub alpha: f32,
    pub border: Rgb,
    pub border_alpha: f32,
}

/// Front to back.
pub(super) fn unit_picture(
    renderer: &mut GlesRenderer,
    style: &PictureStyle<'_>,
    picture: UnitPicture<'_>,
    renderers: &mut OverlayPreviewRenderers<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let PictureStyle {
        decorations,
        font,
        fullscreen,
        ..
    } = *style;
    let mut card = Vec::new();
    // The picture has a border of its own in place of the window's.
    let body = |record: &WindowRecord| {
        let client = Rectangle::new(record.geometry.loc, record.window.geometry().size);
        if preview_chrome_visible(&record.window, fullscreen) {
            crate::titlebar::body_rect_for_client(&record.window, client, decorations, font)
        } else {
            client
        }
        .to_physical(1)
    };
    let frame = picture
        .partner
        .into_iter()
        .map(body)
        .fold(body(picture.root), |frame, partner| frame.merge(partner));
    // Everything keeps its place within the whole.
    for record in picture.dialogs.into_iter().chain([picture.root]) {
        let rule = style.window_rules.applied(&record.surface);
        if style.privacy.redact_window(Some(&rule), false) {
            continue;
        }
        push_live_preview(
            &mut card,
            renderer,
            &record.window,
            crate::animation::map_rect(body(record), frame, picture.rect),
            picture.alpha,
            style.radius as f32,
            decorations,
            font,
            preview_chrome_visible(&record.window, fullscreen),
            false,
            false,
            renderers.titlebar,
            renderers.decoration,
            renderers.ui,
            renderers.text,
        )?;
    }
    let fill = crate::render::overlays::shell::resolve_visuals(style.overlays).fill;
    card.push(SceneElement::UiCard(renderers.ui.overlay_card_element(
        renderer,
        preview_card_rect(picture.rect, style.border_width as f32),
        OverlayCardStyle {
            content_radius: style.radius as f32,
            fill: (fill.r * fill.a, fill.g * fill.a, fill.b * fill.a, fill.a),
            border: opaque(picture.border),
            border_px: style.border_width as f32,
            alpha: picture.border_alpha,
        },
    )?));
    Ok(card)
}
