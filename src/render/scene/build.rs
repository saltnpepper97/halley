//! Scene entry points, capture privacy, and output scaling.

use super::*;

pub fn build(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: RenderRequest<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    build_with_privacy(
        renderer,
        output,
        primary_output,
        output_geometry,
        request,
        false,
    )
}

pub(crate) fn build_with_privacy(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: RenderRequest<'_>,
    block_screencast: bool,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    build_with_capture_privacy(
        renderer,
        output,
        primary_output,
        output_geometry,
        request,
        block_screencast,
        false,
    )
}

pub(crate) fn build_with_screenshot_privacy(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    request: RenderRequest<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let protect = request.desktop.window_rules.has_capture_blocks(true);
    build_with_capture_privacy(
        renderer,
        output,
        primary_output,
        output_geometry,
        request,
        protect,
        true,
    )
}

/// The windows and nodes on an output, without the wallpaper, panels or
/// overlays, at the output's pixel size.
pub(crate) fn build_desktop_picture(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    mut request: RenderRequest<'_>,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let scale = begin_scaled_scene(output, &mut request);
    begin_desktop_scene(renderer, output, &mut request);
    let mut elements = Vec::new();
    desktop::append_sliding(
        renderer,
        output,
        primary_output,
        output_geometry,
        &mut request,
        desktop::DesktopPlacement {
            popup: 0,
            privacy: CapturePrivacy::new(false, false, false, false),
        },
        &mut elements,
    )?;
    request
        .resources
        .backdrop_blur_renderer
        .end_scene(&output.name());
    Ok(elements
        .into_iter()
        // There is nothing behind the windows here to blur.
        .filter(|element| !matches!(element, SceneElement::BackdropBlur(_)))
        .map(|element| crate::render::display_scale::element(element, scale, false))
        .collect())
}

fn begin_scaled_scene(output: &Output, request: &mut RenderRequest<'_>) -> f64 {
    let scale = output.current_scale().fractional_scale();
    request.resources.ui_text.set_display_scale(scale);
    request.resources.backdrop_blur_renderer.set_display_scale(
        &output.name(),
        scale,
        crate::render::output_physical_size(output),
    );
    scale
}

fn build_with_capture_privacy(
    renderer: &mut GlesRenderer,
    output: &Output,
    primary_output: &Output,
    output_geometry: Rectangle<i32, Logical>,
    mut request: RenderRequest<'_>,
    block_screencast: bool,
    screenshot: bool,
) -> Result<Vec<SceneElement>, Box<dyn Error>> {
    let scale = begin_scaled_scene(output, &mut request);
    let locked = request.desktop.session_lock.active();
    // Normal presentation is the common path; do not scan capture rules
    // unless a capture requests privacy filtering.
    let window_rules =
        block_screencast && request.desktop.window_rules.has_capture_blocks(screenshot);
    let layer_rules = block_screencast
        && !screenshot
        && !window_rules
        && request
            .desktop
            .layer_rules
            .iter()
            .any(|rule| rule.block_screencast);
    let privacy = CapturePrivacy::new(block_screencast, screenshot, window_rules, layer_rules);
    let elements = build_logical(
        renderer,
        output,
        primary_output,
        output_geometry,
        &mut request,
        privacy,
    )?;
    request
        .resources
        .backdrop_blur_renderer
        .end_scene(&output.name());
    let elements = if privacy.redact_cached_scene() {
        elements
            .into_iter()
            .filter(|element| {
                !matches!(
                    element,
                    SceneElement::ScreenshotPreview(_) | SceneElement::BackdropBlur(_)
                )
            })
            .collect::<Vec<_>>()
    } else {
        elements
    };
    Ok(elements
        .into_iter()
        .map(|element| crate::render::display_scale::element(element, scale, locked))
        .collect())
}
