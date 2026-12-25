//! Assemble the Field desktop and its window and popup planes.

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
    let Appended { popups, pinned } = append(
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
    // Pinned windows belong to the monitor and stay.
    let desktop = elements.split_off(front + popups + pinned);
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

struct Appended {
    /// How many elements went into the popup plane.
    popups: usize,
    /// How many of the desktop's first are pinned windows.
    pinned: usize,
}

/// Adds the desktop.
fn append(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: &mut RenderRequest<'_>,
    placement: DesktopPlacement,
    elements: &mut Vec<SceneElement>,
) -> Result<Appended, Box<dyn Error>> {
    let privacy = placement.privacy;
    let stack = close_stack::stack_groups(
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
    let context = LiveWindowContext {
        space: request.desktop.space,
        output,
        output_geometry,
        cameras: request.desktop.cameras,
        windows: request.desktop.windows,
        target_presentation_time: request.frame.target_presentation_time,
        focused: request.desktop.focused,
        decorations: request.visuals.decorations,
        pins: request.visuals.pins,
        decay: request.visuals.decay,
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
            content_fades: request.resources.content_fades,
            backdrop_blur: request.resources.backdrop_blur_renderer,
            shadow: request.resources.shadow_renderer,
            decoration: request.resources.window_decoration_renderer,
            titlebar: request.resources.titlebar_renderer,
            ui: request.resources.ui_renderer,
            text: request.resources.ui_text,
            pin: request.resources.pin_renderer,
            window_shaders: request.resources.window_shaders,
        },
        request.resources.window_close_animations,
        request.desktop.screencast,
        privacy,
    )?;
    let planes = window_stack::arrange(request.desktop.space, stack, live_windows);
    let pinned = planes.pinned;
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

    Ok(Appended {
        popups: popup_count,
        pinned,
    })
}
