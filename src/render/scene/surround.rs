//! The space around the desktop in the overview.

use std::error::Error;

use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Physical, Point, Rectangle, Size};

use crate::render::ui::{LabelRenderElement, OverlayCardStyle, UiRenderer};
use crate::shell::overview::Shrunk;

/// Goes over the desktop, with a hole in the shape of the frame. That also hides what
/// would stick out of it, such as a workspace that slides in.
pub(super) fn surround(
    renderer: &mut GlesRenderer,
    ui: &mut UiRenderer,
    screen: Size<i32, Physical>,
    shrunk: Shrunk,
    config: &halley_config::Overview,
) -> Result<LabelRenderElement, Box<dyn Error>> {
    let hole = shrunk.rect(Rectangle::from_size(screen));
    // One wide border. Its outer corners are round too, so it reaches far enough past
    // the monitor for them to stay out of sight.
    let border = screen.w + screen.h;
    let outside = Rectangle::new(
        hole.loc - Point::from((border, border)),
        hole.size + Size::from((border * 2, border * 2)),
    );
    let [r, g, b] = config.background_color;
    ui.overlay_card_element(
        renderer,
        outside,
        OverlayCardStyle {
            content_radius: (f64::from(config.radius) * shrunk.progress) as f32,
            fill: (0.0, 0.0, 0.0, 0.0),
            border: (r, g, b, 1.0),
            border_px: border as f32,
            alpha: 1.0,
        },
    )
}
