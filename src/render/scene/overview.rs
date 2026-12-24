use super::*;

pub(super) fn preview_content_radius(overlay_radius: f32) -> f32 {
    overlay_radius.max(0.0)
}

fn push_preview_texture(
    elements: &mut Vec<SceneElement>,
    renderer: &mut GlesRenderer,
    window_decoration_renderer: &mut crate::render::window_decoration::WindowDecorationRenderer,
    preview: smithay::backend::renderer::element::texture::TextureRenderElement<
        smithay::backend::renderer::gles::GlesTexture,
    >,
    texture: smithay::backend::renderer::gles::GlesTexture,
    destination: Rectangle<i32, Physical>,
    overlay_radius: f32,
) {
    let radius = preview_content_radius(overlay_radius);
    if radius > 0.0 && window_decoration_renderer.available(renderer) {
        let preview = window_decoration_renderer
            .texture_element(renderer, preview, texture, destination, radius)
            .expect("rounded resources were checked above");
        elements.push(SceneElement::RoundedTexture(preview));
    } else {
        elements.push(SceneElement::Closing(preview));
    }
}

/// Render a mapped preview from the client's surface tree, the same approach
/// Niri uses for its MRU switcher. This avoids two full-window offscreen passes
/// for every live update and preserves Smithay's real surface damage instead
/// of trying to infer damage after mutating a cached texture.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_live_preview(
    elements: &mut Vec<SceneElement>,
    renderer: &mut GlesRenderer,
    window: &smithay::desktop::Window,
    destination: Rectangle<i32, Physical>,
    alpha: f32,
    overlay_radius: f32,
    decorations: &halley_config::Decorations,
    font: &halley_config::Font,
    chrome_visible: bool,
    border_visible: bool,
    maximized: bool,
    titlebar_renderer: &mut crate::render::titlebar::TitlebarRenderer,
    window_decoration_renderer: &mut crate::render::window_decoration::WindowDecorationRenderer,
    ui_renderer: &mut crate::render::ui::UiRenderer,
    ui_text: &mut crate::render::text::UiTextRenderer,
) -> Result<bool, Box<dyn Error>> {
    let Some(surface) = window.wl_surface() else {
        return Ok(false);
    };
    let geometry = window.geometry();
    if geometry.size.w <= 0 || geometry.size.h <= 0 {
        return Ok(false);
    }

    let native_client = Rectangle::<i32, Physical>::from_size(geometry.size.to_physical(1));
    let mut chrome = crate::titlebar::WindowChrome::for_window(window, decorations, font);
    if !border_visible {
        // Whatever frames the preview stands in for the border, so the
        // titlebar has to end where the content does.
        chrome.border_width = 0;
    }
    let native_outer = if chrome_visible {
        chrome
            .outer_rect(Rectangle::<i32, Logical>::from_size(geometry.size))
            .to_physical(1)
    } else {
        native_client
    };
    let content = crate::animation::map_rect(native_client, native_outer, destination);
    if content.size.w <= 0 || content.size.h <= 0 {
        return Ok(false);
    }

    let location = smithay::utils::Point::from((-geometry.loc.x, -geometry.loc.y)).to_physical(1);
    let surface_elements: Vec<
        smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement<GlesRenderer>,
    > = smithay::backend::renderer::element::surface::render_elements_from_surface_tree(
        renderer,
        surface.as_ref(),
        location,
        1.0,
        alpha,
        Kind::Unspecified,
    );
    if surface_elements.is_empty() {
        return Ok(false);
    }

    let server_titlebar = chrome_visible && chrome.has_server_titlebar();
    let scale = content.size.h as f32 / native_client.size.h.max(1) as f32;
    // The preview is framed by overlay chrome, so its mask must use the
    // overlay's radius in output pixels. Scaling the window's native radius
    // down with the thumbnail made the texture visibly squarer than its card.
    let content_radius = preview_content_radius(overlay_radius);
    let rounded = content_radius > 0.0 && window_decoration_renderer.available(renderer);

    if server_titlebar {
        let metrics = crate::titlebar::rendered_metrics(&decorations.titlebars, font.size, scale);
        let height = if border_visible {
            metrics.height
        } else {
            // Rounded any other way it would miss the top of its frame.
            (content.loc.y - destination.loc.y).max(1)
        };
        append_titlebar_elements(
            renderer,
            window,
            Some("live-preview"),
            content,
            height,
            crate::titlebar::glyph_size(&decorations.titlebars, height),
            scale,
            maximized,
            crate::render::window_decoration::scaled_metric(chrome.border_width, scale),
            content_radius,
            Some(destination),
            crate::render::Standing::Unfocused,
            alpha,
            decorations,
            None,
            None,
            false,
            titlebar_renderer,
            window_decoration_renderer,
            ui_renderer,
            ui_text,
            elements,
        )?;
    }

    for surface_element in surface_elements {
        let native_geometry = surface_element.geometry(Scale::from(1.0));
        let target = crate::animation::map_rect(native_geometry, native_client, content);
        if rounded {
            // Without a border the content shares the shape of the whole.
            let clip = if border_visible { content } else { destination };
            let radii = if server_titlebar && border_visible {
                crate::render::window_decoration::CornerRadii::bottom(content_radius)
            } else {
                crate::render::window_decoration::CornerRadii::all(content_radius)
            };
            let rounded = window_decoration_renderer
                .surface_element_with_radii(renderer, surface_element, target, clip, radii)
                .expect("rounded resources were checked above");
            if let Some(cropped) = CropRenderElement::from_element(rounded, 1.0, content) {
                elements.push(SceneElement::RoundedCropped(cropped));
            }
        } else {
            let rescaled = crate::render::rescale::RescaledElement::new(surface_element, target);
            if let Some(cropped) = CropRenderElement::from_element(rescaled, 1.0, content) {
                elements.push(SceneElement::Cropped(cropped));
            }
        }
    }

    Ok(true)
}

pub(super) struct FocusCycleRenderContext<'a> {
    pub state: &'a crate::shell::focus_cycle::FocusCycleState,
    pub output: &'a str,
    pub windows: &'a crate::window::records::WindowRecords,
    pub overlay_config: &'a halley_config::Overlays,
    pub decorations: &'a halley_config::Decorations,
    pub font: &'a halley_config::Font,
    pub fullscreen: &'a crate::wayland::fullscreen::FullscreenManager,
    pub maximize: &'a crate::presentation::maximize::FieldMaximizeManager,
    pub now: std::time::Duration,
}

/// How large the cards beside the selected one are next to it.
const SIDE_SCALE: f32 = 0.82;
const CARD_GAP: f32 = 9.0;

pub(super) fn focus_cycle_elements(
    renderer: &mut GlesRenderer,
    output_geometry: Rectangle<i32, Logical>,
    context: FocusCycleRenderContext<'_>,
    overlay_previews: &mut crate::render::overlays::preview::OverlayPreviewCache,
    renderers: crate::render::overlays::preview::OverlayPreviewRenderers<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let crate::render::overlays::preview::OverlayPreviewRenderers {
        titlebar: titlebar_renderer,
        decoration: window_decoration_renderer,
        ui: ui_renderer,
        text: ui_text,
    } = renderers;
    let Some(session) = context
        .state
        .session()
        .filter(|session| session.covers(context.output))
    else {
        return Ok(Vec::new());
    };
    let open = session.open_progress(context.now);
    let close = session.close_progress(context.now);
    let alpha = (open * (1.0 - close)).clamp(0.0, 1.0);
    if alpha <= 0.001 {
        return Ok(Vec::new());
    }

    let screen = output_geometry.size.to_physical(1);
    let overlay_visuals = crate::render::overlays::shell::resolve_visuals(context.overlay_config);
    let mut rail_step = (screen.w as f32 * 0.28).clamp(260.0, 440.0) + CARD_GAP;
    let mut base_h = (screen.h as f32 * 0.46).clamp(240.0, 480.0);
    let aspect = |record: &crate::window::records::WindowRecord| {
        let size = record.geometry.size;
        (size.w.max(1) as f32 / size.h.max(1) as f32).clamp(0.7, 2.0)
    };
    if session.candidates.len() == 2 {
        // There is room for both side by side, so neither has to pass in front
        // of the other.
        let widest = session
            .candidates
            .iter()
            .filter_map(|id| context.windows.record(*id))
            .map(aspect)
            .fold(0.7, f32::max);
        let apart = (1.0 + SIDE_SCALE) / 2.0;
        let room = screen.w as f32 / 2.0 - 3.0 * CARD_GAP;
        base_h = base_h.min(room / (widest * (apart + SIDE_SCALE / 2.0)));
        rail_step = base_h * widest * apart + 2.0 * CARD_GAP;
    }
    let center_y = screen.h as f32 * 0.5;
    let mut cards = session
        .candidates
        .iter()
        .enumerate()
        .filter_map(|(index, id)| {
            let id = *id;
            let record = context.windows.record(id)?;
            let (offset, strength) = session.place(index, context.now)?;
            let distance = offset.abs().min(2.0);
            let scale = if distance <= 1.0 {
                1.0 + (SIDE_SCALE - 1.0) * distance
            } else {
                SIDE_SCALE + (0.64 - SIDE_SCALE) * (distance - 1.0)
            };
            let preview_h = (base_h * scale).round().max(1.0) as i32;
            let preview_w = (preview_h as f32 * aspect(record)).round().max(1.0) as i32;
            let cx = screen.w as f32 * 0.5 + offset * rail_step;
            let cy = center_y + distance * 22.0 + (1.0 - open) * 22.0 + close * 18.0;
            let pose_scale = 0.88 + 0.12 * open - 0.08 * close;
            let card_w = (preview_w as f32 * pose_scale).round().max(1.0) as i32;
            let card_h = (preview_h as f32 * pose_scale).round().max(1.0) as i32;
            Some((
                distance,
                alpha * strength,
                id,
                Rectangle::<i32, Physical>::new(
                    (
                        (cx - card_w as f32 * 0.5).round() as i32,
                        (cy - card_h as f32 * 0.5).round() as i32,
                    )
                        .into(),
                    (card_w, card_h).into(),
                ),
            ))
        })
        .collect::<Vec<_>>();
    cards.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut elements = Vec::new();
    overlay_previews.retain(session.candidates.iter().copied());
    for (distance, alpha, id, card) in cards {
        let Some(record) = context.windows.record(id) else {
            continue;
        };
        let selected = distance < 0.45;
        let distance_step = distance.round().clamp(0.0, 2.0) as i32;
        let pad = if distance_step >= 2 { 4 } else { 6 };
        let body_bounds = Rectangle::<i32, Physical>::new(
            (card.loc.x + pad, card.loc.y + pad).into(),
            (
                (card.size.w - pad * 2).max(1),
                (card.size.h - pad * 2).max(1),
            )
                .into(),
        );
        let chrome_visible = preview_chrome_visible(&record.window, context.fullscreen);
        let fallback_size = preview_outer_size(
            &record.window,
            record.geometry.size,
            context.decorations,
            context.font,
            chrome_visible,
        );
        let (source_width, source_height) = overlay_previews
            .source_dimensions(id)
            .unwrap_or((fallback_size.w, fallback_size.h));
        let body = aspect_fit_rect(body_bounds, source_width, source_height);
        let card_visuals = if selected {
            overlay_visuals
        } else {
            overlay_visuals.informing()
        };
        let card = preview_card_rect(body, card_visuals.border_px);

        // Top-right monitor badge, over the preview, when they can differ.
        let monitor = truncate_chars(&record.output, 10);
        if session.output.is_none()
            && let Some(size) = ui_text.measure(renderer, &monitor, overlay_visuals.text.bytes())?
        {
            let badge = Rectangle::<i32, Physical>::new(
                (body.loc.x + body.size.w - size.w - 22, body.loc.y + 8).into(),
                (size.w + 14, size.h + 8).into(),
            );
            if let Some(text) = ui_text.element(
                renderer,
                (badge.loc.x + 7, badge.loc.y + 4).into(),
                &monitor,
                overlay_visuals.text.bytes(),
                alpha,
            )? {
                elements.push(SceneElement::UiText(text.element));
            }
            elements.push(SceneElement::UiCard(
                crate::render::overlays::shell::label_card_element(
                    renderer,
                    ui_renderer,
                    badge,
                    overlay_visuals,
                    overlay_visuals.fill.mix(overlay_visuals.border, 0.12),
                    if selected { 0.95 * alpha } else { 0.78 * alpha },
                )?,
            ));
        }

        // Old Halley put the title and app icon in a caption band over the
        // bottom of the thumbnail instead of growing a giant footer.
        let title = truncate_chars(
            &record.title,
            match distance_step {
                0 => 42,
                1 => 30,
                _ => 20,
            },
        );
        let text_size = ui_text
            .measure(renderer, &title, overlay_visuals.text.bytes())?
            .unwrap_or_default();
        let band_margin = 6;
        let band_h = (text_size.h + 10)
            .max(24)
            .min((body.size.h - band_margin * 2).max(1));
        let band = Rectangle::<i32, Physical>::new(
            (
                body.loc.x + band_margin,
                body.loc.y + body.size.h - band_h - band_margin,
            )
                .into(),
            ((body.size.w - band_margin * 2).max(1), band_h).into(),
        );
        let mut text_x = band.loc.x + 10;
        if distance_step < 2 {
            let icon_size = (band_h - 6).clamp(14, 30);
            let icon_rect = Rectangle::<i32, Physical>::new(
                (band.loc.x + 5, band.loc.y + (band_h - icon_size) / 2).into(),
                (icon_size, icon_size).into(),
            );
            if let Some(app_id) = record.app_id.as_deref()
                && let Some(icon) = ui_renderer.app_icon_element(renderer, app_id, icon_rect, alpha)
            {
                elements.push(SceneElement::UiTexture(icon));
                text_x = icon_rect.loc.x + icon_rect.size.w + 8;
            }
        }
        if let Some(text) = ui_text.element(
            renderer,
            (text_x, band.loc.y + (band_h - text_size.h) / 2).into(),
            &title,
            overlay_visuals.text.bytes(),
            alpha,
        )? {
            elements.push(SceneElement::UiText(text.element));
        }
        elements.push(SceneElement::UiCard(
            crate::render::overlays::shell::label_card_element(
                renderer,
                ui_renderer,
                band,
                overlay_visuals,
                if selected {
                    overlay_visuals.fill.mix(overlay_visuals.border, 0.18)
                } else {
                    overlay_visuals.fill
                },
                if selected { 0.96 * alpha } else { 0.88 * alpha },
            )?,
        ));

        let maximized = record
            .window
            .wl_surface()
            .is_some_and(|surface| context.maximize.contains(surface.as_ref()));
        let direct = push_live_preview(
            &mut elements,
            renderer,
            &record.window,
            body,
            alpha,
            overlay_visuals.radius,
            context.decorations,
            context.font,
            chrome_visible,
            true,
            maximized,
            titlebar_renderer,
            window_decoration_renderer,
            ui_renderer,
            ui_text,
        )?;
        if !direct {
            match overlay_previews.element_with_texture(
                renderer,
                crate::render::overlays::preview::OverlayPreviewRequest {
                    id,
                    window: &record.window,
                    destination: body,
                    alpha,
                    live: false,
                    decorations: context.decorations,
                    font: context.font,
                    chrome_visible,
                    maximized,
                },
                crate::render::overlays::preview::OverlayPreviewRenderers {
                    titlebar: titlebar_renderer,
                    decoration: window_decoration_renderer,
                    ui: ui_renderer,
                    text: ui_text,
                },
            ) {
                Ok((preview, texture)) => push_preview_texture(
                    &mut elements,
                    renderer,
                    window_decoration_renderer,
                    preview,
                    texture,
                    body,
                    overlay_visuals.radius,
                ),
                Err(_) => {
                    if let Some(app_id) = record.app_id.as_deref()
                        && let Some(icon) =
                            ui_renderer.app_icon_element(renderer, app_id, body, alpha)
                    {
                        elements.push(SceneElement::UiTexture(icon));
                    }
                }
            }
        }
        elements.push(SceneElement::UiCard(
            crate::render::overlays::shell::card_element(
                renderer,
                ui_renderer,
                card,
                card_visuals,
                if selected {
                    overlay_visuals.fill.mix(overlay_visuals.border, 0.12)
                } else {
                    overlay_visuals.fill
                },
                if selected { 0.99 * alpha } else { 0.82 * alpha },
            )?,
        ));
    }

    let hints = "Tab  next     Shift+Tab  previous     Esc  cancel";
    crate::render::draw::DrawContext {
        renderer,
        ui: &mut *ui_renderer,
        text: &mut *ui_text,
    }
    .push_hints(
        &mut elements,
        (screen.w / 2, screen.h - 24).into(),
        hints,
        overlay_visuals,
        alpha,
    )?;
    let backdrop_color = overlay_visuals.backdrop(alpha);
    elements.push(SceneElement::Border(crate::render::solid_color_element(
        ui_renderer.active_slot_id(crate::render::ui::UiSlot::FocusCycleBackdrop),
        Rectangle::from_size(screen),
        backdrop_color,
    )));
    Ok(elements)
}

pub(super) fn preview_chrome_visible(
    window: &smithay::desktop::Window,
    fullscreen: &crate::wayland::fullscreen::FullscreenManager,
) -> bool {
    !fullscreen.suppresses_window_chrome(window)
}

fn preview_outer_size(
    window: &smithay::desktop::Window,
    client: smithay::utils::Size<i32, Logical>,
    decorations: &halley_config::Decorations,
    font: &halley_config::Font,
    chrome_visible: bool,
) -> smithay::utils::Size<i32, Logical> {
    if chrome_visible {
        crate::titlebar::WindowChrome::for_window(window, decorations, font)
            .outer_rect(Rectangle::from_size(client))
            .size
    } else {
        client
    }
}

pub(super) fn aspect_fit_rect(
    bounds: Rectangle<i32, Physical>,
    source_width: i32,
    source_height: i32,
) -> Rectangle<i32, Physical> {
    let source_width = source_width.max(1) as f32;
    let source_height = source_height.max(1) as f32;
    let scale = (bounds.size.w as f32 / source_width).min(bounds.size.h as f32 / source_height);
    let width = (source_width * scale).round().max(1.0) as i32;
    let height = (source_height * scale).round().max(1.0) as i32;
    Rectangle::new(
        (
            bounds.loc.x + (bounds.size.w - width) / 2,
            bounds.loc.y + (bounds.size.h - height) / 2,
        )
            .into(),
        (width, height).into(),
    )
}

pub(super) fn preview_card_rect(
    body: Rectangle<i32, Physical>,
    border_px: f32,
) -> Rectangle<i32, Physical> {
    let outset = border_px.max(0.0).ceil() as i32;
    Rectangle::new(
        (body.loc.x - outset, body.loc.y - outset).into(),
        (
            body.size.w + outset.saturating_mul(2),
            body.size.h + outset.saturating_mul(2),
        )
            .into(),
    )
}

pub(super) fn truncate_chars(text: &str, max: usize) -> String {
    let mut chars = text.trim().chars();
    let prefix = chars.by_ref().take(max).collect::<String>();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}
