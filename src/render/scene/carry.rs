//! The drawer of carried windows: live thumbnails and the handle.

use halley_config::Carry;

use super::overview::{preview_card_rect, preview_chrome_visible, push_live_preview};
use super::*;
use crate::render::ui::OverlayCardStyle;

type Rgb = [f32; 3];

pub(super) struct CarryRenderContext<'a> {
    pub state: &'a crate::shell::carry::CarryState,
    pub config: &'a Carry,
    pub windows: &'a crate::window::records::WindowRecords,
    pub window_rules: &'a crate::window::rules::WindowRulesState,
    pub decorations: &'a halley_config::Decorations,
    pub font: &'a halley_config::Font,
    pub overlays: &'a halley_config::Overlays,
    pub fullscreen: &'a crate::wayland::fullscreen::FullscreenManager,
    pub shadow: halley_config::ShadowLayer,
    pub privacy: CapturePrivacy,
    /// The monitor in the pixels the scene is built in.
    pub screen: Rectangle<i32, Physical>,
    pub now: std::time::Duration,
}

fn border_color(color: halley_config::BorderColor) -> Rgb {
    [color.r, color.g, color.b]
}

fn opaque([r, g, b]: Rgb) -> (f32, f32, f32, f32) {
    (r, g, b, 1.0)
}

/// Front to back.
pub(super) fn carry_elements(
    renderer: &mut GlesRenderer,
    output: &Output,
    context: CarryRenderContext<'_>,
    renderers: crate::render::overlays::preview::OverlayPreviewRenderers<'_>,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let CarryRenderContext {
        state,
        config,
        windows,
        window_rules,
        decorations,
        font,
        overlays,
        fullscreen,
        shadow,
        privacy,
        screen,
        now,
    } = context;
    let crate::render::overlays::preview::OverlayPreviewRenderers {
        titlebar,
        decoration,
        ui,
        text,
    } = renderers;
    let mut elements = Vec::new();
    let Some(strip) = state.strip(&output.name()) else {
        return Ok(elements);
    };
    let quiet = config
        .border_color
        .unwrap_or_else(|| border_color(decorations.border_color_unfocused));
    let active = config
        .active_border_color
        .unwrap_or_else(|| border_color(decorations.border_color_focused));

    if let Some((rect, opacity)) = strip.handle(now) {
        let color = config
            .handle_color
            .unwrap_or_else(|| border_color(decorations.border_color_unfocused));
        elements.push(SceneElement::UiCard(ui.overlay_card_element(
            renderer,
            rect,
            OverlayCardStyle {
                content_radius: rect.size.w as f32 / 2.0,
                fill: opaque(color),
                border: opaque(color),
                border_px: 0.0,
                alpha: opacity,
            },
        )?));
    }

    let fill = crate::render::overlays::shell::resolve_visuals(overlays).fill;
    for thumbnail in strip.thumbnails(now) {
        if !thumbnail.rect.overlaps(screen) {
            continue;
        }
        let Some(root) = windows.record(thumbnail.id) else {
            continue;
        };
        let mut card = Vec::new();
        let outer = |record: &crate::window::records::WindowRecord| {
            let client = Rectangle::new(record.geometry.loc, record.window.geometry().size);
            if preview_chrome_visible(&record.window, fullscreen) {
                crate::titlebar::outer_rect_for_client(&record.window, client, decorations, font)
            } else {
                client
            }
            .to_physical(1)
        };
        // The thumbnail has a border of its own in place of the window's.
        let client = Rectangle::new(root.geometry.loc, root.window.geometry().size);
        let frame = if preview_chrome_visible(&root.window, fullscreen) {
            crate::titlebar::body_rect_for_client(&root.window, client, decorations, font)
        } else {
            client
        }
        .to_physical(1);
        // Dialogs keep their places over the window they belong to.
        let mut unit = windows
            .records()
            .filter(|record| {
                record.id != root.id
                    && record.attached
                    && record
                        .carried
                        .as_ref()
                        .is_some_and(|carried| carried.unit == root.id)
            })
            .collect::<Vec<_>>();
        unit.sort_by_key(|record| {
            std::cmp::Reverse(record.parked.map_or(0, |parked| parked.stack_index))
        });
        unit.push(root);
        for record in unit {
            let rule = window_rules.applied(&record.surface);
            if privacy.redact_window(Some(&rule), false) {
                continue;
            }
            push_live_preview(
                &mut card,
                renderer,
                &record.window,
                crate::animation::map_rect(outer(record), frame, thumbnail.rect),
                thumbnail.alpha,
                config.radius as f32,
                decorations,
                font,
                preview_chrome_visible(&record.window, fullscreen),
                false,
                titlebar,
                decoration,
                ui,
                text,
            )?;
        }
        let border = opaque(if thumbnail.active { active } else { quiet });
        card.push(SceneElement::UiCard(ui.overlay_card_element(
            renderer,
            preview_card_rect(thumbnail.rect, config.border_width as f32),
            OverlayCardStyle {
                content_radius: config.radius as f32,
                fill: (fill.r * fill.a, fill.g * fill.a, fill.b * fill.a, fill.a),
                border,
                border_px: config.border_width as f32,
                alpha: thumbnail.alpha * thumbnail.frame.clamp(0.0, 1.0),
            },
        )?));
        append_overlay_shadows(
            renderer,
            output,
            &format!("carry-{}", thumbnail.id.as_u64()),
            shadow,
            shadow_renderer,
            &mut card,
        )?;
        elements.extend(card);
    }
    Ok(elements)
}
