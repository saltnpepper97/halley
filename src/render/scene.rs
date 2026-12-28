mod build;
pub use build::build;
pub(crate) use build::{build_desktop_picture, build_with_privacy, build_with_screenshot_privacy};

use std::error::Error;

use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::surface::WaylandSurfaceRenderElement;
use smithay::backend::renderer::element::utils::CropRenderElement;
use smithay::backend::renderer::element::{Element, Id, Kind, render_elements};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::utils::{CommitCounter, with_renderer_surface_state};
use smithay::desktop::{PopupManager, layer_map_for_output};
use smithay::output::Output;
use smithay::reexports::wayland_server::Resource;
use smithay::utils::{Logical, Physical, Rectangle, Scale};
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::wlr_layer::Layer;

use super::RenderRequest;
use crate::presentation::window::window_visual_state;
#[cfg(test)]
mod animation_pixels;
mod attention;
mod behind;
mod browse;
mod browse_search;
mod capture_ui;
mod carry;
mod chrome;
mod close_stack;
mod decay_card;
mod desktop;
mod effects;
mod live_collection;
mod overview;
mod picture;
mod pins;
mod privacy;
mod surround;
mod tiling;
mod window_stack;
mod windows;

use capture_ui::capture_overlay_elements;
use effects::{
    LayerSceneStyle, OverlayEffectStyle, append_compositor_overlay_blur, append_overlay_shadows,
    layer_surface_scene_elements,
};
use overview::{FocusCycleRenderContext, focus_cycle_elements};
use privacy::CapturePrivacy;
pub(crate) use windows::append_titlebar_elements;
use windows::{
    LiveWindowContext, LiveWindowRenderers, LiveWindowScene, StackGroup, live_window_elements,
    sort_stack_groups,
};

#[cfg(test)]
use capture_ui::picker_layout;
#[cfg(test)]
use overview::aspect_fit_rect;

#[cfg(test)]
use smithay::utils::Point;

render_elements! {
    /// The complete front-to-back scene consumed by both presentation
    /// backends. Keeping one element type and one builder prevents nested and
    /// real-hardware sessions from drifting in z-order or visual policy.
    pub SceneElement<=GlesRenderer>;
    Cursor=crate::cursor::render::CursorRenderElement,
    Background=super::background::BackgroundElement,
    Rescaled=super::rescale::RescaledElement,
    Cropped=CropRenderElement<super::rescale::RescaledElement>,
    RoundedCropped=CropRenderElement<super::window_decoration::RoundedSurfaceElement>,
    WindowResize=super::resize::ResizeRenderElement,
    WindowShader=super::window_shader::WindowShaderRenderElement,
    WindowOpen=super::window_open::WindowOpenElement,
    WindowBorder=super::window_decoration::RoundedBorderElement,
    RoundedTexture=super::window_decoration::RoundedTextureElement,
    UiCard=super::ui::LabelRenderElement,
    UiCardCropped=CropRenderElement<super::ui::LabelRenderElement>,
    UiTexture=super::ui::UiTextureElement,
    DashedOutline=super::ui::DashedOutlineElement,
    UiText=super::text::UiTextElement,
    UiTextCropped=CropRenderElement<super::text::UiTextElement>,
    BackdropBlur=super::effects::backdrop_blur::BackdropBlurElement,
    Shadow=super::effects::shadow::ShadowElement,
    Closing=smithay::backend::renderer::element::texture::TextureRenderElement<
        smithay::backend::renderer::gles::GlesTexture
    >,
    ScreenshotPreview=smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement<GlesRenderer>,
    CaptureOverlay=super::overlays::capture::CaptureOverlayElement,
    Border=SolidColorRenderElement,
    Sliding=super::workspace_slide::SlidingElement,
    Shrunk=super::shrink::ShrunkElement,
    DisplayScaled=super::display_scale::DisplayScaledElement,
    Layer=WaylandSurfaceRenderElement<GlesRenderer>,
}

fn indicate_window_cast(scene: &mut LiveWindowScene, decorations: &halley_config::Decorations) {
    let bounds = scene
        .elements
        .iter()
        .filter(|element| {
            !matches!(
                element,
                SceneElement::Shadow(_) | SceneElement::BackdropBlur(_)
            )
        })
        .map(|element| element.geometry(Scale::from(1.0)))
        .reduce(|a, b| a.merge(b));
    if let Some(bounds) = bounds {
        let width = decorations
            .screencast_indicator_size
            .min(bounds.size.w / 2)
            .min(bounds.size.h / 2);
        if width == 0 {
            return;
        }
        let inner = Rectangle::new(
            (bounds.loc.x + width, bounds.loc.y + width).into(),
            (bounds.size.w - 2 * width, bounds.size.h - 2 * width).into(),
        );
        let border = super::border_strips(
            std::array::from_fn(|_| Id::new()),
            inner,
            width,
            super::decoration_color(decorations.screencast_indicator_color),
        );
        scene
            .elements
            .splice(0..0, border.into_iter().map(SceneElement::Border));
    }
}

fn omit_elements(elements: &mut Vec<SceneElement>) {
    elements.clear();
}

fn omit_window_scene(scene: &mut LiveWindowScene) {
    omit_elements(&mut scene.elements);
    omit_elements(&mut scene.popup_elements);
}

/// Load the icons of the windows on this output while they are only windows, so
/// Alt+Tab shows them at once instead of a moment late.
fn preload_app_icons(
    renderer: &mut GlesRenderer,
    output: &Output,
    request: &mut RenderRequest<'_>,
) {
    let name = output.name();
    for record in request.desktop.windows.records() {
        // One that asks for attention can get an icon on any monitor.
        if (record.urgent || record.shown() && record.output == name)
            && let Some(app_id) = record.app_id.as_deref()
        {
            request
                .resources
                .ui_renderer
                .request_app_icon(renderer, app_id);
        }
    }
}

/// Ready the renderers that windows draw with for a new scene.
fn begin_desktop_scene(
    renderer: &mut GlesRenderer,
    output: &Output,
    request: &mut RenderRequest<'_>,
) {
    request.resources.ui_renderer.poll_icons(renderer);
    request
        .resources
        .window_shaders
        .ensure(renderer, request.visuals.background_base);
    request
        .resources
        .backdrop_blur_renderer
        .begin_scene(&output.name());
    request.resources.ui_renderer.begin_scene(&output.name());
    preload_app_icons(renderer, output, request);
    request.resources.pin_renderer.begin_scene(&output.name());
    request.resources.ui_text.begin_scene();
}

fn build_logical(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: &mut RenderRequest<'_>,
    privacy: CapturePrivacy,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    begin_desktop_scene(renderer, output, request);
    if request.desktop.session_lock.active() {
        let scale = Scale::from(output.current_scale().fractional_scale());
        let mut elements = request
            .desktop
            .session_lock
            .surfaces_for_output(output)
            .flat_map(|surface| {
                smithay::backend::renderer::element::surface::render_elements_from_surface_tree(
                    renderer,
                    surface.wl_surface(),
                    (0, 0),
                    scale,
                    1.0,
                    Kind::ScanoutCandidate,
                )
            })
            .map(SceneElement::Layer)
            .collect::<Vec<_>>();
        let backdrop_size = crate::render::output_physical_size(output);
        elements.push(SceneElement::Border(super::solid_color_element(
            request
                .resources
                .ui_renderer
                .slot_id(&output.name(), super::ui::UiSlot::SessionLockBackdrop),
            Rectangle::from_size(backdrop_size),
            super::SESSION_LOCK_COLOR,
        )));
        prepend_pointer_elements(
            renderer,
            output,
            output_geometry,
            &request.cursor,
            request.frame.target_presentation_time,
            false,
            &mut elements,
        )?;
        return Ok(elements);
    }

    request
        .desktop
        .cameras
        .view(&output.name())
        .ok_or_else(|| format!("output {:?} has no camera", output.name()))?;
    if request.visuals.decorations.border_radius_px > 0 {
        // Compile both programs as one capability before any window needs
        // them. A bad driver/compiler therefore selects the coherent square
        // fallback at startup instead of halfway through a transition.
        request
            .resources
            .window_decoration_renderer
            .available(renderer);
    }
    // These replacement scenes render cached previews that may have been
    // captured before a privacy rule was enabled. Fail closed during them.
    if privacy.redact_cached_scene() && request.overlays.focus_cycle.visible(&output.name()) {
        return Ok(vec![SceneElement::Border(super::solid_color_element(
            Id::new(),
            Rectangle::from_size(output_geometry.size.to_physical(1)),
            smithay::backend::renderer::Color32F::BLACK,
        ))]);
    }
    let overlay_snapshot = request
        .overlays
        .overlays
        .snapshot(&output.name(), request.frame.target_presentation_time);

    let mut elements = capture_overlay_elements(
        renderer,
        output,
        output_geometry,
        request.overlays.capture_overlay,
        request.resources.ui_renderer,
        request.overlays.overlay_config,
        request.visuals.decorations,
    )?;
    elements.extend(layer_surface_scene_elements(
        renderer,
        output,
        Layer::Overlay,
        LayerSceneStyle {
            output_geometry,

            layer_rules: request.desktop.layer_rules,

            block_screencast: privacy.redact_layers(),

            blur: request.visuals.blur,
        },
        request.resources.backdrop_blur_renderer,
    )?);
    let mut focus_cycle = focus_cycle_elements(
        renderer,
        output_geometry,
        FocusCycleRenderContext {
            state: request.overlays.focus_cycle,
            output: &output.name(),
            windows: request.desktop.windows,
            overlay_config: request.overlays.overlay_config,
            decorations: request.visuals.decorations,
            font: request.visuals.font,
            fullscreen: request.desktop.fullscreen,
            maximize: request.desktop.maximize,
            now: request.frame.target_presentation_time,
        },
        request.resources.overlay_previews,
        crate::render::overlays::preview::OverlayPreviewRenderers {
            titlebar: request.resources.titlebar_renderer,
            decoration: request.resources.window_decoration_renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
        },
    )?;
    append_compositor_overlay_blur(
        renderer,
        output,
        OverlayEffectStyle {
            output_size: output_geometry.size,
            identity: "focus-cycle",
            blur: request.visuals.blur,
            shadow: request.visuals.shadows.overlay,
        },
        request.resources.backdrop_blur_renderer,
        request.resources.shadow_renderer,
        &mut focus_cycle,
    )?;
    elements.extend(focus_cycle);
    // While windows are chosen, the drawer is part of that and in front.
    let browsing = request
        .overlays
        .browse
        .shade(&output.name(), request.frame.target_presentation_time)
        .is_some();
    let mut drawer = carry::carry_elements(
        renderer,
        output,
        carry::CarryRenderContext {
            state: request.overlays.carry,
            config: request.visuals.carry,
            browse: request.overlays.browse,
            browse_config: request.visuals.browse,
            windows: request.desktop.windows,
            style: picture::PictureStyle {
                window_rules: request.desktop.window_rules,
                decorations: request.visuals.decorations,
                font: request.visuals.font,
                overlays: request.overlays.overlay_config,
                fullscreen: request.desktop.fullscreen,
                privacy,
                radius: request.visuals.carry.radius,
                border_width: request.visuals.carry.border_width,
            },
            shadow: request.visuals.shadows.overlay,
            screen: Rectangle::from_size(output_geometry.size.to_physical(1)),
            now: request.frame.target_presentation_time,
        },
        crate::render::overlays::preview::OverlayPreviewRenderers {
            titlebar: request.resources.titlebar_renderer,
            decoration: request.resources.window_decoration_renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
        },
        request.resources.shadow_renderer,
    )?;
    if browsing {
        elements.append(&mut drawer);
    }
    elements.extend(browse::browse_elements(
        renderer,
        output,
        browse::BrowseRenderContext {
            state: request.overlays.browse,
            config: request.visuals.browse,
            pins: request.visuals.pins,
            windows: request.desktop.windows,
            style: picture::PictureStyle {
                window_rules: request.desktop.window_rules,
                decorations: request.visuals.decorations,
                font: request.visuals.font,
                overlays: request.overlays.overlay_config,
                fullscreen: request.desktop.fullscreen,
                privacy,
                radius: request.visuals.browse.radius,
                border_width: request.visuals.browse.border_width,
            },
            shadow: request.visuals.shadows.overlay,
            screen: Rectangle::from_size(output_geometry.size.to_physical(1)),
            now: request.frame.target_presentation_time,
        },
        crate::render::overlays::preview::OverlayPreviewRenderers {
            titlebar: request.resources.titlebar_renderer,
            decoration: request.resources.window_decoration_renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
        },
        request.resources.shadow_renderer,
        request.resources.pin_renderer,
    )?);
    elements.extend(tiling::tiling_elements(
        &mut crate::render::draw::DrawContext {
            renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
        },
        tiling::TilingRenderContext {
            state: request.overlays.tiling,
            config: request.visuals.tiling,
            overlays: request.overlays.overlay_config,
            decorations: request.visuals.decorations,
            output: &output.name(),
        },
    )?);
    // Native XDG and X11 override-redirect popups use a desktop popup plane.
    // It sits in front of panels (`Layer::Top`) so menus are not clipped by a
    // status bar, while overlay surfaces and compositor UI remain authoritative.
    let popup_foreground_index = elements.len();
    if !request.desktop.fullscreen.covers_top(
        request.desktop.focused,
        output,
        request.frame.target_presentation_time,
    ) {
        elements.extend(layer_surface_scene_elements(
            renderer,
            output,
            Layer::Top,
            LayerSceneStyle {
                output_geometry,

                layer_rules: request.desktop.layer_rules,

                block_screencast: privacy.redact_layers(),

                blur: request.visuals.blur,
            },
            request.resources.backdrop_blur_renderer,
        )?);
    }
    if !browsing {
        elements.append(&mut drawer);
    }
    if !request
        .desktop
        .fullscreen
        .presents_immersive_on_output(output)
        && let Some(sign) = crate::shell::pins::sign(
            request.desktop.windows,
            request.visuals.pins,
            request.visuals.font.size,
            output,
            |record| {
                request.desktop.window_animations.sign_strength(
                    &record.surface,
                    record.tucked,
                    request.frame.target_presentation_time,
                )
            },
        )
    {
        elements.extend(pins::sign_elements(
            &mut crate::render::draw::DrawContext {
                renderer,
                ui: request.resources.ui_renderer,
                text: request.resources.ui_text,
            },
            request.resources.pin_renderer,
            &output.name(),
            sign,
            request.visuals.pins,
            request.overlays.overlay_config,
            request.visuals.decorations,
        )?);
    }
    elements.extend(behind::sign_elements(
        &mut crate::render::draw::DrawContext {
            renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
        },
        behind::BehindRenderContext {
            state: &request.overlays.tiling.behind,
            windows: request.desktop.windows,
            window_rules: request.desktop.window_rules,
            privacy,
            overlays: request.overlays.overlay_config,
            output: &output.name(),
            now: request.frame.target_presentation_time,
        },
    )?);
    elements.extend(attention::attention_elements(
        &mut crate::render::draw::DrawContext {
            renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
        },
        attention::AttentionRenderContext {
            state: request.overlays.attention,
            windows: request.desktop.windows,
            window_rules: request.desktop.window_rules,
            privacy,
            overlays: request.overlays.overlay_config,
            decorations: request.visuals.decorations,
            output: &output.name(),
            now: request.frame.target_presentation_time,
        },
    )?);
    let shrunk = request
        .overlays
        .overview
        .shrunk(&output.name(), request.frame.target_presentation_time);
    let desktop_index = elements.len();
    request
        .resources
        .backdrop_blur_renderer
        .set_shrunk(&output.name(), shrunk);
    desktop::append_sliding(
        renderer,
        output,
        primary_output,
        output_geometry,
        request,
        desktop::DesktopPlacement {
            popup: if shrunk.is_some() {
                desktop_index
            } else {
                popup_foreground_index
            },
            privacy,
        },
        &mut elements,
    )?;

    elements.extend(layer_surface_scene_elements(
        renderer,
        output,
        Layer::Bottom,
        LayerSceneStyle {
            output_geometry,

            layer_rules: request.desktop.layer_rules,

            block_screencast: privacy.redact_layers(),

            blur: request.visuals.blur,
        },
        request.resources.backdrop_blur_renderer,
    )?);
    elements.extend(layer_surface_scene_elements(
        renderer,
        output,
        Layer::Background,
        LayerSceneStyle {
            output_geometry,

            layer_rules: request.desktop.layer_rules,

            block_screencast: privacy.redact_layers(),

            blur: request.visuals.blur,
        },
        request.resources.backdrop_blur_renderer,
    )?);
    append_background(
        renderer,
        request.resources.background_renderer,
        BackgroundSceneRequest {
            output,
            output_geometry,
            cameras: request.desktop.cameras,
            config: request.visuals.background,
            config_dir: request.visuals.background_base,
            now: request.frame.target_presentation_time,
        },
        &mut elements,
    );
    if let Some(shrunk) = shrunk {
        request
            .resources
            .backdrop_blur_renderer
            .set_shrunk(&output.name(), None);
        let desktop = elements.split_off(desktop_index);
        elements.push(SceneElement::UiCard(surround::surround(
            renderer,
            request.resources.ui_renderer,
            output_geometry.size.to_physical(1),
            shrunk,
            request.visuals.overview,
        )?));
        elements.extend(
            desktop
                .into_iter()
                .map(|element| crate::render::shrink::element(element, shrunk)),
        );
    }

    chrome::prepend_common_overlays(
        renderer,
        output,
        output_geometry,
        request,
        overlay_snapshot,
        &mut elements,
    )?;

    prepend_pointer_elements(
        renderer,
        output,
        output_geometry,
        &request.cursor,
        request.frame.target_presentation_time,
        true,
        &mut elements,
    )?;

    Ok(elements)
}

fn prepend_pointer_elements(
    renderer: &mut GlesRenderer,
    output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    cursor_context: &super::CursorContext<'_>,
    time: std::time::Duration,
    show_dnd_icon: bool,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    if show_dnd_icon {
        let dnd = crate::wayland::dnd::elements(
            renderer,
            cursor_context.dnd_icon,
            output,
            output_geometry,
            cursor_context.cursor_position,
        );
        elements.splice(0..0, dnd.into_iter().map(SceneElement::Layer));
    }
    if cursor_context.show_cursor {
        let cursor = crate::cursor::render::elements(
            renderer,
            cursor_context.cursor,
            output,
            output_geometry,
            cursor_context.cursor_position,
            time,
            cursor_context.cursor_override,
        )?;
        // Element lists are front-to-back, so cursor surface trees belong
        // immediately in front of the drag icon and every other element.
        elements.splice(0..0, cursor.into_iter().map(SceneElement::Cursor));
    }
    Ok(())
}

struct BackgroundSceneRequest<'a> {
    output: &'a Output,
    output_geometry: Rectangle<i32, Logical>,
    cameras: &'a crate::presentation::camera::OutputCameras,
    config: &'a halley_config::Background,
    config_dir: Option<&'a std::path::Path>,
    now: std::time::Duration,
}

fn append_background(
    renderer: &mut GlesRenderer,
    background_renderer: &mut super::background::BackgroundRenderer,
    request: BackgroundSceneRequest<'_>,
    elements: &mut Vec<SceneElement>,
) {
    let output_name = request.output.name();
    let Some(camera) = request.cameras.get(&output_name) else {
        return;
    };
    let center = crate::presentation::camera::global_center(
        smithay::utils::Point::from((camera.center.x, camera.center.y)),
        request.output_geometry,
    );
    if let Some(background) = background_renderer.element(
        renderer,
        super::background::BackgroundRequest {
            output_name: &output_name,
            output_size: request.output_geometry.size.to_physical(1),
            camera_center: center,
            camera_size: (camera.view_size.x, camera.view_size.y),
            now: request.now,
            config: request.config,
            config_dir: request.config_dir,
        },
    ) {
        // Scene lists are front-to-back. Appending after the protocol
        // background layer makes compositor backgrounds the absolute back.
        elements.push(SceneElement::Background(background));
    }
}
#[cfg(test)]
mod tests;
