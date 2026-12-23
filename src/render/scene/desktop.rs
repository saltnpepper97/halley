//! Assemble the Field desktop and its window, node, and popup planes.

use super::*;

/// Where the overlay and top-layer pass wants the popup plane.
pub(super) struct DesktopPlacement {
    pub(super) popup: usize,
    pub(super) privacy: CapturePrivacy,
}

/// [`append`], moved sideways next to the leaving workspace during a switch.
pub(super) fn append_sliding(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: &mut RenderRequest<'_>,
    placement: DesktopPlacement,
    elements: &mut Vec<SceneElement>,
) -> Result<(), Box<dyn Error>> {
    let slide = request.resources.workspace_slides.frame(
        renderer,
        &output.name(),
        output_geometry.size,
        request.frame.target_presentation_time,
    );
    let popup = placement.popup;
    let privacy = placement.privacy;
    let front = elements.len();
    let popups = append(
        renderer,
        output,
        primary_output,
        output_geometry,
        request,
        placement,
        elements,
    )?;
    let Some((offset, leaving)) = slide else {
        return Ok(());
    };
    let desktop = elements.split_off(front + popups);
    let above = elements.split_off(popup + popups);
    let popups = elements.split_off(popup);
    let moved = |element| crate::render::workspace_slide::slide(element, offset);
    elements.extend(popups.into_iter().map(moved));
    elements.extend(above);
    elements.extend(desktop.into_iter().map(moved));
    // The picture may show a window that must not be captured.
    if !privacy.redact_cached_scene() {
        elements.push(leaving);
    }
    Ok(())
}

/// Adds the desktop and returns how many elements went into the popup plane.
fn append(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: &mut RenderRequest<'_>,
    placement: DesktopPlacement,
    elements: &mut Vec<SceneElement>,
) -> Result<usize, Box<dyn Error>> {
    let privacy = placement.privacy;
    let mut hover_preview = hover_preview_elements(
        super::overview::OverviewScene {
            renderer,
            output,
            output_geometry,
            desktop: super::overview::OverviewDesktop::from_request(request),
            draw: super::overview::OverviewRenderers {
                node: request.resources.node_renderer,
                titlebar: request.resources.titlebar_renderer,
                decoration: request.resources.window_decoration_renderer,
                text: request.resources.ui_text,
                previews: request.resources.overlay_previews,
            },
            now: request.frame.target_presentation_time,
        },
        request.overlays.overlay_config,
    )?;
    append_compositor_overlay_blur(
        renderer,
        output,
        OverlayEffectStyle {
            output_size: output_geometry.size,
            identity: "node-hover-preview",
            blur: request.visuals.blur,
            shadow: request.visuals.shadows.overlay,
        },
        request.resources.backdrop_blur_renderer,
        request.resources.shadow_renderer,
        &mut hover_preview,
    )?;
    if !privacy.redact_cached_scene() {
        elements.extend(hover_preview);
    }

    let node_groups = node_elements(
        renderer,
        request.resources.node_renderer,
        request.resources.ui_text,
        NodeElementContext {
            output,
            output_geometry,
            nodes: request.desktop.nodes,
            node_grab_active: request.desktop.node_grab_active,
            cameras: request.desktop.cameras,
            decorations: request.visuals.decorations,
            pins: request.visuals.pins,
            overlays: request.overlays.overlay_config,
            pin_renderer: request.resources.pin_renderer,
            shadow_config: request.visuals.shadows.node,
            shadow_renderer: request.resources.shadow_renderer,
            now: request.frame.target_presentation_time,
        },
    )?;

    let mut stack = close_stack::stack_groups(
        renderer,
        output,
        output_geometry,
        close_stack::ClosingSceneContext {
            animations: request.resources.window_close_animations,
            shaders: request.resources.window_shaders,
            decorations: request.resources.window_decoration_renderer,
            shadow_renderer: request.resources.shadow_renderer,
            shadow_style: request.visuals.shadows.window,
            cameras: request.desktop.cameras,
            now: request.frame.target_presentation_time,
            redact: privacy.redact_cached_windows(),
        },
    )?;
    stack.extend(node_groups);
    let context = LiveWindowContext {
        space: request.desktop.space,
        output,
        output_geometry,
        cameras: request.desktop.cameras,
        nodes: request.desktop.nodes,
        target_presentation_time: request.frame.target_presentation_time,
        focused: request.desktop.focused,
        decorations: request.visuals.decorations,
        pins: request.visuals.pins,
        overlays: request.overlays.overlay_config,
        font: request.visuals.font,
        blur: request.visuals.blur,
        shadow_config: request.visuals.shadows.window,
        window_animations: request.desktop.window_animations,
        fullscreen: request.desktop.fullscreen,
        maximize: request.desktop.maximize,
        window_rules: request.desktop.window_rules,
        titlebar_hovered: request.desktop.titlebar_hovered,
        titlebar_pressed: request.desktop.titlebar_pressed,
    };
    let live_windows = live_collection::collect(
        renderer,
        primary_output,
        context,
        LiveWindowRenderers {
            fullscreen_textures: request.resources.fullscreen_textures,
            backdrop_blur: request.resources.backdrop_blur_renderer,
            shadow: request.resources.shadow_renderer,
            decoration: request.resources.window_decoration_renderer,
            titlebar: request.resources.titlebar_renderer,
            node: request.resources.node_renderer,
            text: request.resources.ui_text,
            pin: request.resources.pin_renderer,
            window_shaders: request.resources.window_shaders,
        },
        request.resources.window_close_animations,
        request.desktop.screencast,
        privacy,
    )?;
    let planes = window_stack::arrange(request.desktop.space, stack, live_windows);
    elements.extend(planes.desktop);
    let mut popup_stack = planes.popups;

    sort_stack_groups(&mut popup_stack);
    crate::window::stacking::sort_above_parents(request.desktop.space, &mut popup_stack, |group| {
        group.window.as_ref()
    });
    let popups = popup_stack
        .into_iter()
        .rev()
        .flat_map(|group| group.elements)
        .collect::<Vec<_>>();
    let popup_count = popups.len();
    elements.splice(placement.popup..placement.popup, popups);

    Ok(popup_count)
}
