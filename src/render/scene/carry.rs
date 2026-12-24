//! The drawer of carried windows: live thumbnails and the handle.

use halley_config::Carry;

use super::picture::{PictureStyle, UnitPicture, border_color, opaque, unit_picture};
use super::*;
use crate::render::ui::OverlayCardStyle;

pub(super) struct CarryRenderContext<'a> {
    pub state: &'a crate::shell::carry::CarryState,
    pub config: &'a Carry,
    /// Its windows can be chosen there.
    pub browse: &'a crate::shell::browse::BrowseState,
    pub browse_config: &'a halley_config::Browse,
    pub windows: &'a crate::window::records::WindowRecords,
    pub style: PictureStyle<'a>,
    pub shadow: halley_config::ShadowLayer,
    /// The monitor in the pixels the scene is built in.
    pub screen: Rectangle<i32, Physical>,
    pub now: std::time::Duration,
}

/// Front to back.
pub(super) fn carry_elements(
    renderer: &mut GlesRenderer,
    output: &Output,
    context: CarryRenderContext<'_>,
    mut renderers: crate::render::overlays::preview::OverlayPreviewRenderers<'_>,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let CarryRenderContext {
        state,
        config,
        browse,
        browse_config,
        windows,
        style,
        shadow,
        screen,
        now,
    } = context;
    let decorations = style.decorations;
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
        elements.push(SceneElement::UiCard(renderers.ui.overlay_card_element(
            renderer,
            rect,
            OverlayCardStyle {
                content_radius: rect.size.w.min(rect.size.h) as f32 / 2.0,
                fill: opaque(color),
                border: opaque(color),
                border_px: 0.0,
                alpha: opacity,
            },
        )?));
    }

    for thumbnail in strip.thumbnails(now) {
        if !thumbnail.rect.overlaps(screen) {
            continue;
        }
        let Some(root) = windows.record(thumbnail.id) else {
            continue;
        };
        let mut dialogs = windows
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
        dialogs.sort_by_key(|record| {
            std::cmp::Reverse(record.parked.map_or(0, |parked| parked.stack_index))
        });
        let look = browse.in_drawer(thumbnail.id, now);
        let alpha = thumbnail.alpha
            * look.map_or(1.0, |look| {
                let least = browse_config.unmatched_opacity;
                least + (1.0 - least) * look.matches
            });
        let marked = look.is_some_and(|look| look.marked).then(|| {
            browse_config
                .marked_border_color
                .unwrap_or_else(|| border_color(decorations.border_color_focused))
        });
        let mut card = Vec::new();
        if let Some(marked) = marked {
            card.extend(super::browse::mark(
                renderer,
                &mut renderers,
                style.overlays,
                thumbnail.rect,
                marked,
                alpha,
            )?);
        }
        card.extend(unit_picture(
            renderer,
            &style,
            UnitPicture {
                root,
                dialogs,
                rect: thumbnail.rect,
                alpha,
                border: if let Some(marked) = marked {
                    marked
                } else if thumbnail.active {
                    active
                } else if thumbnail.urgent {
                    border_color(decorations.border_color_attention)
                } else {
                    quiet
                },
                border_alpha: alpha * thumbnail.frame.clamp(0.0, 1.0),
            },
            &mut renderers,
        )?);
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
