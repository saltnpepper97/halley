use std::error::Error;

use resvg::{tiny_skia, usvg};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::texture::TextureRenderElement;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{ContextId, ImportMem, Renderer};
use smithay::utils::{Physical, Rectangle};

use super::ids::OutputElementIds;
use super::overlays::shell::{resolve_fill, resolve_text, resolve_visuals};
use super::window_texture::WindowTexture;

const RASTER_SIZE: u32 = 64;
const GLYPH_DIAMETER_FRACTION: f32 = 0.62;
const PIN_SVG: &[u8] = include_bytes!("../../assets/pin.svg");

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PinSlot {
    Window(u64),
    /// A window's picture in Browse.
    Picture(u64),
    /// The sign that the pinned windows are hidden.
    Hidden,
}

#[derive(Default)]
pub struct PinRenderer {
    context: Option<ContextId<GlesTexture>>,
    palette: Option<([u8; 3], [u8; 3])>,
    texture: Option<WindowTexture>,
    ids: OutputElementIds<PinSlot>,
    failed: bool,
}

impl PinRenderer {
    pub fn begin_scene(&mut self, output: &str) {
        self.ids.advance(output);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn element(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &str,
        slot: PinSlot,
        destination: Rectangle<i32, Physical>,
        alpha: f32,
        pins: &halley_config::Pins,
        overlays: &halley_config::Overlays,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        if destination.size.w <= 0 || destination.size.h <= 0 || alpha <= 0.0 {
            return None;
        }
        if let Err(err) = self.ensure(renderer, pins, overlays) {
            if !self.failed {
                tracing::warn!("pins: failed to prepare bundled pin badge: {err}");
                self.failed = true;
            }
            return None;
        }
        let id = self.ids.for_output(output).id(slot);
        self.texture
            .as_ref()
            .map(|texture| texture.render_element(id, destination, alpha))
    }

    fn ensure(
        &mut self,
        renderer: &mut GlesRenderer,
        pins: &halley_config::Pins,
        overlays: &halley_config::Overlays,
    ) -> Result<(), Box<dyn Error>> {
        let context = renderer.context_id();
        let palette = pin_palette(pins, overlays);
        if self.context.as_ref() == Some(&context)
            && self.palette == Some(palette)
            && self.texture.is_some()
        {
            return Ok(());
        }
        let pixels = raster_badge(palette.0, palette.1)
            .ok_or("bundled pin SVG did not produce an alpha mask")?;
        let texture = renderer.import_memory(
            &pixels,
            Fourcc::Abgr8888,
            (RASTER_SIZE as i32, RASTER_SIZE as i32).into(),
            false,
        )?;
        self.context = Some(context.clone());
        self.palette = Some(palette);
        self.texture = Some(WindowTexture { texture, context });
        self.failed = false;
        Ok(())
    }
}

pub fn scaled_radius(pins: &halley_config::Pins, radius: i32) -> i32 {
    ((radius as f32) * pins.size.clamp(0.5, 3.0))
        .round()
        .max(1.0) as i32
}

pub fn window_badge_rect(
    pins: &halley_config::Pins,
    bounds: Rectangle<i32, Physical>,
    render_scale: f32,
) -> Rectangle<i32, Physical> {
    let radius = scaled_radius(
        pins,
        ((14.0 * render_scale.sqrt().clamp(0.85, 1.25)).round() as i32).clamp(10, 18),
    );
    let outset = (radius as f32 * 0.25).round() as i32;
    let cx = match pins.corner {
        halley_config::PinBadgeCorner::TopLeft => bounds.loc.x - outset,
        halley_config::PinBadgeCorner::TopRight => bounds.loc.x + bounds.size.w.max(1) + outset,
    };
    let cy = bounds.loc.y - outset;
    Rectangle::new(
        (cx - radius, cy - radius).into(),
        (radius * 2, radius * 2).into(),
    )
}

/// Place a window pin inside its server titlebar, opposite the configured
/// control side. Titlebar ownership takes precedence over the Field corner
/// preference because the badge is part of that window's chrome here.
pub fn window_titlebar_badge_rect(
    pins: &halley_config::Pins,
    titlebar: Rectangle<i32, Physical>,
    button_position: halley_config::TitlebarButtonPosition,
    render_scale: f32,
) -> Rectangle<i32, Physical> {
    let preferred = scaled_radius(
        pins,
        ((14.0 * render_scale.sqrt().clamp(0.85, 1.25)).round() as i32).clamp(10, 18),
    );
    let radius = preferred.min((titlebar.size.h.saturating_sub(4) / 2).max(1));
    let inset = radius + 2;
    let cx = match button_position {
        halley_config::TitlebarButtonPosition::Left => {
            titlebar.loc.x + titlebar.size.w.max(1) - inset
        }
        halley_config::TitlebarButtonPosition::Right => titlebar.loc.x + inset,
    };
    let cy = titlebar.loc.y + titlebar.size.h / 2;
    Rectangle::new(
        (cx - radius, cy - radius).into(),
        (radius * 2, radius * 2).into(),
    )
}

fn pin_palette(
    pins: &halley_config::Pins,
    overlays: &halley_config::Overlays,
) -> ([u8; 3], [u8; 3]) {
    use halley_config::OverlayColorMode::{Auto, System};

    let shared = resolve_visuals(overlays);
    let own_fill = !matches!(pins.background_color, Auto | System);
    let fill = if own_fill {
        resolve_fill(&overlays.palette, pins.background_color)
    } else {
        shared.fill
    };
    let glyph = if !own_fill && matches!(pins.color, Auto | System) {
        shared.text
    } else {
        resolve_text(&overlays.palette, pins.color, fill)
    };
    (glyph.bytes(), fill.bytes())
}

fn raster_badge(glyph: [u8; 3], fill: [u8; 3]) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_data(PIN_SVG, &usvg::Options::default()).ok()?;
    let size = tree.size().to_int_size();
    if size.width() == 0 || size.height() == 0 {
        return None;
    }

    let mut background = tiny_skia::Pixmap::new(RASTER_SIZE, RASTER_SIZE)?;
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(fill[0], fill[1], fill[2], 230);
    let mut path = tiny_skia::PathBuilder::new();
    path.push_circle(
        RASTER_SIZE as f32 / 2.0,
        RASTER_SIZE as f32 / 2.0,
        RASTER_SIZE as f32 / 2.0,
    );
    background.fill_path(
        &path.finish()?,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );

    let mut mask = tiny_skia::Pixmap::new(RASTER_SIZE, RASTER_SIZE)?;
    let diameter = RASTER_SIZE as f32 * GLYPH_DIAMETER_FRACTION;
    let scale = (diameter / size.width() as f32).min(diameter / size.height() as f32);
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(
        (RASTER_SIZE as f32 - size.width() as f32 * scale) / 2.0,
        (RASTER_SIZE as f32 - size.height() as f32 * scale) / 2.0,
    );
    resvg::render(&tree, transform, &mut mask.as_mut());

    let mut pixels = background.data().to_vec();
    for (pixel, mask_pixel) in pixels
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(mask.data().as_chunks::<4>().0.iter())
    {
        let glyph_alpha = mask_pixel[3] as u16;
        let inverse = 255 - glyph_alpha;
        for channel in 0..3 {
            pixel[channel] = (glyph[channel] as u16 * glyph_alpha / 255
                + pixel[channel] as u16 * inverse / 255) as u8;
        }
        pixel[3] = (glyph_alpha + pixel[3] as u16 * inverse / 255) as u8;
    }
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titlebar_badge_uses_the_side_opposite_window_controls() {
        let pins = halley_config::Pins::default();
        let titlebar = Rectangle::new((100, 40).into(), (500, 32).into());

        let opposite_left = window_titlebar_badge_rect(
            &pins,
            titlebar,
            halley_config::TitlebarButtonPosition::Left,
            1.0,
        );
        let opposite_right = window_titlebar_badge_rect(
            &pins,
            titlebar,
            halley_config::TitlebarButtonPosition::Right,
            1.0,
        );

        assert!(opposite_left.loc.x > titlebar.loc.x + titlebar.size.w / 2);
        assert!(opposite_right.loc.x < titlebar.loc.x + titlebar.size.w / 2);
        assert!(titlebar.contains_rect(opposite_left));
        assert!(titlebar.contains_rect(opposite_right));
    }
}
