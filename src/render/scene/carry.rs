//! The drawer of carried windows: live thumbnails and the handle.

use halley_config::Carry;

use super::picture::{PictureStyle, UnitPicture, border_color, opaque, unit_picture};
use super::*;
use crate::render::ui::OverlayCardStyle;

/// How much of the close button its cross takes.
const CLOSE_GLYPH: f32 = 0.42;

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
        if let Some(close) = thumbnail.close {
            card.extend(close_button(
                renderer,
                &mut renderers,
                config,
                style.overlays,
                &root.window,
                &output.name(),
                close,
                alpha,
            )?);
        }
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
                border_alpha: alpha
                    * thumbnail.frame.clamp(0.0, 1.0)
                    * look
                        .filter(|look| thumbnail.active && !look.marked)
                        .map_or(1.0, |look| {
                            browse_config.selected_strength(look.stepped_back)
                        }),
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

/// The button that closes a carried window, from front to back.
#[allow(clippy::too_many_arguments)]
fn close_button(
    renderer: &mut GlesRenderer,
    renderers: &mut crate::render::overlays::preview::OverlayPreviewRenderers<'_>,
    config: &Carry,
    overlays: &halley_config::Overlays,
    window: &smithay::desktop::Window,
    output: &str,
    close: crate::shell::carry::CloseButton,
    alpha: f32,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    use crate::render::overlays::shell::{resolve_text, resolve_visuals};

    let visuals = resolve_visuals(overlays);
    let (fill, glyph) = if close.hovered {
        let fill = config
            .close_button_hover_color
            .map_or(visuals.error, Into::into);
        let glyph = resolve_text(
            &overlays.palette,
            halley_config::OverlayColorMode::Auto,
            fill,
        );
        (fill, glyph)
    } else {
        (visuals.fill, visuals.text)
    };
    let side = (close.rect.size.w as f32 * CLOSE_GLYPH).round() as i32;
    let inset = (close.rect.size.w - side) / 2;
    let icon = renderers.titlebar.control_element(
        renderer,
        renderers.decoration,
        crate::render::titlebar::ControlRequest {
            id: super::windows::titlebar_slot(
                window,
                Some(output),
                crate::render::window_decoration::slot::CARRY_CLOSE,
            ),
            control: crate::titlebar::Control::Close,
            maximized: false,
            destination: Rectangle::new(
                close.rect.loc + smithay::utils::Point::from((inset, inset)),
                (side, side).into(),
            ),
            color: halley_config::BorderColor {
                r: glyph.r,
                g: glyph.g,
                b: glyph.b,
            },
            alpha,
        },
    );
    let mut elements = Vec::new();
    elements.extend(icon.map(SceneElement::RoundedTexture));
    elements.push(SceneElement::UiCard(renderers.ui.overlay_card_element(
        renderer,
        close.rect,
        OverlayCardStyle {
            content_radius: close.rect.size.w as f32 / 2.0,
            fill: opaque([fill.r, fill.g, fill.b]),
            border: opaque([fill.r, fill.g, fill.b]),
            border_px: 0.0,
            alpha,
        },
    )?));
    Ok(elements)
}
