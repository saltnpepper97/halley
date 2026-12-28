use smithay::backend::renderer::Renderer as _;

use super::*;

#[derive(Clone, Copy)]
pub(super) struct OverlayEffectStyle {
    pub output_size: smithay::utils::Size<i32, Logical>,
    pub identity: &'static str,
    pub blur: halley_config::Blur,
    pub shadow: halley_config::ShadowLayer,
}

pub(super) fn append_compositor_overlay_blur(
    renderer: &mut GlesRenderer,
    output: &Output,
    style: OverlayEffectStyle,
    backdrop_blur_renderer: &mut crate::render::effects::backdrop_blur::BackdropBlurRenderer,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    if style.blur.overlays {
        let patches = elements
            .iter()
            .filter_map(|element| match element {
                SceneElement::UiCard(card) => {
                    Some(crate::render::effects::backdrop_blur::BlurPatch {
                        rect: card.geometry(Scale::from(1.0)),
                        radius: card.corner_radius(),
                        alpha: card.alpha(),
                        clip: None,
                    })
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        if let Some(blur) = backdrop_blur_renderer.blur_element(
            renderer,
            &output.name(),
            crate::render::effects::backdrop_blur::BlurIdentity::Overlay(style.identity),
            style.output_size,
            patches,
            style.blur,
            0,
        )? {
            elements.push(SceneElement::BackdropBlur(blur));
        }
    }
    append_overlay_shadows(
        renderer,
        output,
        style.identity,
        style.shadow,
        shadow_renderer,
        elements,
    )?;
    Ok(())
}

pub(super) fn append_overlay_shadows(
    renderer: &mut GlesRenderer,
    output: &Output,
    identity: &str,
    shadow_config: halley_config::ShadowLayer,
    shadow_renderer: &mut crate::render::effects::shadow::ShadowRenderer,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let casters = elements
        .iter()
        .filter_map(|element| match element {
            SceneElement::UiCard(card) => Some((
                card.geometry(Scale::from(1.0)),
                card.corner_radius(),
                card.alpha(),
            )),
            _ => None,
        })
        .collect::<Vec<_>>();
    for (index, (caster, radius, alpha)) in casters.into_iter().enumerate() {
        if let Some(shadow) = shadow_renderer.element(
            renderer,
            format!("{}:overlay:{identity}:{index}", output.name()),
            caster,
            radius,
            alpha,
            shadow_config,
        )? {
            elements.push(SceneElement::Shadow(shadow));
        }
    }
    Ok(())
}

pub(super) struct LayerSceneStyle<'a> {
    pub output_geometry: Rectangle<i32, Logical>,
    pub layer_rules: &'a [halley_config::LayerRule],
    pub block_screencast: bool,
    pub blur: halley_config::Blur,
    pub panels: &'a crate::render::panel::PanelAnimations,
    pub now: std::time::Duration,
}

pub(super) fn layer_surface_scene_elements(
    renderer: &mut GlesRenderer,
    output: &Output,
    layer: Layer,
    style: LayerSceneStyle<'_>,
    backdrop_blur_renderer: &mut crate::render::effects::backdrop_blur::BackdropBlurRenderer,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let LayerSceneStyle {
        output_geometry,
        layer_rules,
        block_screencast,
        blur: blur_config,
        panels,
        now,
    } = style;
    let map = layer_map_for_output(output);
    let scale = Scale::from(1.0);
    let mut elements = Vec::new();
    let rule_for = |namespace: &str| {
        layer_rules
            .iter()
            .find(|rule| rule.matches(namespace, layer_shell_layer(layer)))
    };

    let output_name = output.name();
    for panel in panels.closing_on(&output_name, layer, now) {
        let picture = &panel.picture;
        let rule = rule_for(&picture.namespace);
        if block_screencast && rule.is_some_and(|rule| rule.block_screencast)
            || picture.texture.context != renderer.context_id()
        {
            continue;
        }
        let bounds = picture.geometry.to_physical(1);
        let visual = panel.visual_at(now);
        elements.push(SceneElement::Closing(picture.texture.render_element(
            panel.id.clone(),
            visual.place(bounds, bounds),
            visual.alpha,
        )));
        append_backdrop_blur(
            renderer,
            output,
            output_geometry.size,
            panel.id.clone(),
            blurred_rects(
                rule.and_then(|rule| rule.blur),
                picture.geometry.size,
                || picture.blur.clone(),
            )
            .into_iter()
            .map(|rect| Rectangle::new(picture.geometry.loc + rect.loc, rect.size)),
            Some((visual, bounds)),
            blur_config,
            backdrop_blur_renderer,
            &mut elements,
        )?;
    }

    for surface in map.layers_on(layer).rev() {
        // A layer-shell object remains in Smithay's map after a null-buffer
        // commit so it can be configured and mapped again. Its cached surface
        // size also remains available, so without this mapped-state check we
        // would keep emitting the backdrop blur after the client disappeared.
        let has_buffer =
            with_renderer_surface_state(surface.wl_surface(), |state| state.buffer().is_some())
                .unwrap_or(false);
        if !has_buffer {
            continue;
        }
        let Some(geometry) = map.layer_geometry(surface) else {
            continue;
        };
        let rule = rule_for(surface.namespace());
        if block_screencast && rule.is_some_and(|rule| rule.block_screencast) {
            continue;
        }
        let rule_blur = rule.and_then(|rule| rule.blur);
        let opening = panels
            .opening(surface.wl_surface(), now)
            .map(|visual| (visual, geometry.to_physical(1)));
        let alpha = opening.map_or(1.0, |(visual, _)| visual.alpha);
        let place = |element: WaylandSurfaceRenderElement<GlesRenderer>| match opening {
            Some((visual, bounds)) => {
                let place = visual.place(element.geometry(scale), bounds);
                SceneElement::Rescaled(crate::render::rescale::RescaledElement::new(element, place))
            }
            None => SceneElement::Layer(element),
        };
        for (popup, popup_offset) in PopupManager::popups_for_surface(surface.wl_surface()) {
            let popup_origin = geometry.loc + popup_offset - popup.geometry().loc;
            let location = popup_origin.to_f64().to_physical(scale).to_i32_round();
            elements.extend(
                smithay::backend::renderer::element::surface::render_elements_from_surface_tree(
                    renderer,
                    popup.wl_surface(),
                    location,
                    scale,
                    alpha,
                    Kind::ScanoutCandidate,
                )
                .into_iter()
                .map(place),
            );
            append_surface_backdrop_blur(
                renderer,
                output,
                output_geometry.size,
                popup.wl_surface(),
                popup_origin,
                rule_blur,
                opening,
                blur_config,
                backdrop_blur_renderer,
                &mut elements,
            )?;
        }

        let location = geometry.loc.to_f64().to_physical(scale).to_i32_round();
        elements.extend(
            smithay::backend::renderer::element::surface::render_elements_from_surface_tree(
                renderer,
                surface.wl_surface(),
                location,
                scale,
                alpha,
                Kind::ScanoutCandidate,
            )
            .into_iter()
            .map(place),
        );
        append_surface_backdrop_blur(
            renderer,
            output,
            output_geometry.size,
            surface.wl_surface(),
            geometry.loc,
            rule_blur,
            opening,
            blur_config,
            backdrop_blur_renderer,
            &mut elements,
        )?;
    }

    Ok(elements)
}

fn layer_shell_layer(layer: Layer) -> halley_config::LayerShellLayer {
    match layer {
        Layer::Background => halley_config::LayerShellLayer::Background,
        Layer::Bottom => halley_config::LayerShellLayer::Bottom,
        Layer::Top => halley_config::LayerShellLayer::Top,
        Layer::Overlay => halley_config::LayerShellLayer::Overlay,
    }
}

/// How a panel looks while it opens or closes, and its bounds at rest.
type Moving = Option<(
    crate::animation::panel::PanelVisual,
    Rectangle<i32, Physical>,
)>;

/// The parts of a surface that blur what is behind them. A rule goes before
/// what the app asks for.
fn blurred_rects(
    rule: Option<bool>,
    size: smithay::utils::Size<i32, Logical>,
    asked: impl FnOnce() -> Vec<Rectangle<i32, Logical>>,
) -> Vec<Rectangle<i32, Logical>> {
    let mut rects = if rule != Some(false) {
        asked()
    } else {
        Vec::new()
    };
    if rects.is_empty() && rule == Some(true) {
        rects.push(Rectangle::from_size(size));
    }
    rects
}

#[allow(clippy::too_many_arguments)]
fn append_surface_backdrop_blur(
    renderer: &mut GlesRenderer,
    output: &Output,
    output_size: smithay::utils::Size<i32, Logical>,
    surface: &smithay::reexports::wayland_server::protocol::wl_surface::WlSurface,
    surface_origin: smithay::utils::Point<i32, Logical>,
    rule_blur: Option<bool>,
    moving: Moving,
    blur_config: halley_config::Blur,
    backdrop_blur_renderer: &mut crate::render::effects::backdrop_blur::BackdropBlurRenderer,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let Some(surface_size) =
        with_renderer_surface_state(surface, |state| state.surface_size()).flatten()
    else {
        return Ok(());
    };
    let rects = blurred_rects(rule_blur, surface_size, || {
        crate::wayland::background_effect::blur_rects(surface, surface_size)
    });
    append_backdrop_blur(
        renderer,
        output,
        output_size,
        Id::from_wayland_resource(surface),
        rects
            .into_iter()
            .map(|rect| Rectangle::new(surface_origin + rect.loc, rect.size)),
        moving,
        blur_config,
        backdrop_blur_renderer,
        elements,
    )
}

/// Blur what is behind some parts of a monitor.
#[allow(clippy::too_many_arguments)]
fn append_backdrop_blur(
    renderer: &mut GlesRenderer,
    output: &Output,
    output_size: smithay::utils::Size<i32, Logical>,
    id: Id,
    rects: impl Iterator<Item = Rectangle<i32, Logical>>,
    moving: Moving,
    blur_config: halley_config::Blur,
    backdrop_blur_renderer: &mut crate::render::effects::backdrop_blur::BackdropBlurRenderer,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let output_bounds = Rectangle::<i32, Physical>::from_size(output_size.to_physical(1));
    let patches = rects
        .filter_map(|rect| {
            let rect = rect.to_physical(1);
            let (rect, alpha) = match moving {
                Some((visual, bounds)) => (visual.place(rect, bounds), visual.alpha),
                None => (rect, 1.0),
            };
            rect.intersection(output_bounds).map(|rect| {
                crate::render::effects::backdrop_blur::BlurPatch {
                    rect,
                    radius: 0.0,
                    alpha,
                    clip: None,
                }
            })
        })
        .collect::<Vec<_>>();
    if let Some(blur) = backdrop_blur_renderer.blur_element(
        renderer,
        &output.name(),
        crate::render::effects::backdrop_blur::BlurIdentity::Layer(id),
        output_size,
        patches,
        blur_config,
        0,
    )? {
        elements.push(SceneElement::BackdropBlur(blur));
    }
    Ok(())
}
