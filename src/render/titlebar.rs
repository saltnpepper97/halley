use std::collections::HashMap;
use std::error::Error;

use resvg::{tiny_skia, usvg};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{ContextId, ImportMem, Renderer};
use smithay::utils::{Physical, Rectangle};

use super::window_decoration::{CornerRadii, RoundedTextureElement, WindowDecorationRenderer};
use super::window_texture::WindowTexture;
use crate::titlebar::Control;

const RASTER_SIZE: u32 = 64;
const CLOSE: &[u8] = include_bytes!("../../assets/titlebars/close.svg");
const MAXIMIZE: &[u8] = include_bytes!("../../assets/titlebars/maximize.svg");
const CARRY: &[u8] = include_bytes!("../../assets/titlebars/carry.svg");
const UNMAXIMIZE: &[u8] = include_bytes!("../../assets/titlebars/unmaximize.svg");

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Icon {
    Close,
    Maximize,
    Unmaximize,
    Carry,
}

const ICONS: [(Icon, &[u8]); 4] = [
    (Icon::Close, CLOSE),
    (Icon::Maximize, MAXIMIZE),
    (Icon::Unmaximize, UNMAXIMIZE),
    (Icon::Carry, CARRY),
];

impl Icon {
    fn for_control(control: Control, maximized: bool) -> Self {
        match control {
            Control::Close => Self::Close,
            Control::Maximize if maximized => Self::Unmaximize,
            Control::Maximize => Self::Maximize,
            Control::Carry => Self::Carry,
        }
    }
}

#[derive(Default)]
pub struct TitlebarRenderer {
    context: Option<ContextId<GlesTexture>>,
    icons: HashMap<Icon, WindowTexture>,
    failed: bool,
}

/// One titlebar button glyph: which icon, drawn where, in what tint.
#[derive(Clone)]
pub struct ControlRequest {
    pub id: Id,
    pub control: Control,
    /// Selects the unmaximize glyph in place of the maximize one.
    pub maximized: bool,
    pub destination: Rectangle<i32, Physical>,
    pub color: halley_config::BorderColor,
    pub alpha: f32,
}

/// How the highlight behind a titlebar button is shaped, in rendered pixels.
#[derive(Clone, Copy, Debug)]
pub struct HighlightShape {
    pub gap: i32,
    pub radius: f32,
    /// The shape the titlebar itself is cut to.
    pub window: Rectangle<i32, Physical>,
    pub window_radii: CornerRadii,
}

/// A fill of `rect`, cut to `clip` with `radii`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlight {
    pub rect: Rectangle<i32, Physical>,
    pub clip: Rectangle<i32, Physical>,
    pub radii: CornerRadii,
}

impl HighlightShape {
    /// The highlight in a button's slot. It never leaves the window's shape.
    pub fn within(&self, slot: Rectangle<i32, Physical>) -> Highlight {
        let gap = self
            .gap
            .clamp(0, (slot.size.h.min(slot.size.w) - 1).max(0) / 2);
        let rect = Rectangle::new(
            (slot.loc.x + gap, slot.loc.y + gap).into(),
            (slot.size.w - gap * 2, slot.size.h - gap * 2).into(),
        );
        let cut_to_window = Highlight {
            rect,
            clip: self.window,
            radii: self.window_radii,
        };
        if self.radius <= 0.0 {
            return cut_to_window;
        }
        // A fill is cut to one shape only, so with corners of its own it takes
        // over as much of the window's corner as reaches it.
        let right = self.window.loc.x + self.window.size.w - rect.loc.x - rect.size.w;
        let side = (rect.loc.x - self.window.loc.x).min(right) as f32;
        let top = (rect.loc.y - self.window.loc.y) as f32;
        let corner = self.window_radii.top;
        let needed = if side.max(top) < corner {
            corner - side.min(top).max(0.0)
        } else {
            0.0
        };
        if needed > rect.size.h.min(rect.size.w) as f32 / 2.0 {
            return cut_to_window;
        }
        Highlight {
            rect,
            clip: rect,
            radii: CornerRadii {
                top: self.radius.max(needed),
                bottom: self.radius,
            },
        }
    }
}

impl TitlebarRenderer {
    pub fn control_element(
        &mut self,
        renderer: &mut GlesRenderer,
        decorations: &mut WindowDecorationRenderer,
        request: ControlRequest,
    ) -> Option<RoundedTextureElement> {
        let ControlRequest {
            id,
            control,
            maximized,
            destination,
            color,
            alpha,
        } = request;
        if destination.size.w <= 0 || destination.size.h <= 0 || alpha <= 0.0 {
            return None;
        }
        if let Err(err) = self.ensure(renderer) {
            if !self.failed {
                tracing::warn!("titlebars: failed to prepare bundled button masks: {err}");
                self.failed = true;
            }
            return None;
        }
        let icon = self.icons.get(&Icon::for_control(control, maximized))?;
        let texture = icon.texture.clone();
        let base = icon.render_element(id, destination, alpha);
        decorations.texture_element_with_radii(
            renderer,
            base,
            texture,
            destination,
            CornerRadii::default(),
            (color.r, color.g, color.b, 1.0),
        )
    }

    fn ensure(&mut self, renderer: &mut GlesRenderer) -> Result<(), Box<dyn Error>> {
        let context = renderer.context_id();
        if self.context.as_ref() == Some(&context) && self.icons.len() == ICONS.len() {
            return Ok(());
        }
        self.context = Some(context.clone());
        self.icons.clear();
        self.failed = false;
        for (icon, source) in ICONS {
            let pixels = raster_mask(source).ok_or("bundled SVG did not produce an alpha mask")?;
            let texture = renderer.import_memory(
                &pixels,
                Fourcc::Abgr8888,
                (RASTER_SIZE as i32, RASTER_SIZE as i32).into(),
                false,
            )?;
            self.icons.insert(
                icon,
                WindowTexture {
                    texture,
                    context: context.clone(),
                },
            );
        }
        Ok(())
    }
}

fn raster_mask(source: &[u8]) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_data(source, &usvg::Options::default()).ok()?;
    let size = tree.size().to_int_size();
    if size.width() == 0 || size.height() == 0 {
        return None;
    }
    let mut pixmap = tiny_skia::Pixmap::new(RASTER_SIZE, RASTER_SIZE)?;
    let scale =
        (RASTER_SIZE as f32 / size.width() as f32).min(RASTER_SIZE as f32 / size.height() as f32);
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(
        (RASTER_SIZE as f32 - size.width() as f32 * scale) / 2.0,
        (RASTER_SIZE as f32 - size.height() as f32 * scale) / 2.0,
    );
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut pixels = pixmap.data().to_vec();
    let mut visible = false;
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        visible |= alpha != 0;
        pixel[0] = alpha;
        pixel[1] = alpha;
        pixel[2] = alpha;
    }
    visible.then_some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_control_has_its_icon() {
        let icon = Icon::for_control;
        assert_eq!(icon(Control::Maximize, false), Icon::Maximize);
        assert_eq!(icon(Control::Maximize, true), Icon::Unmaximize);
        assert_eq!(icon(Control::Close, true), Icon::Close);
        assert_eq!(icon(Control::Carry, false), Icon::Carry);
        for (icon, source) in ICONS {
            assert!(raster_mask(source).is_some(), "{icon:?}");
        }
    }

    fn shape(gap: i32, radius: f32) -> HighlightShape {
        HighlightShape {
            gap,
            radius,
            window: Rectangle::new((100, 50).into(), (400, 32).into()),
            window_radii: CornerRadii::top(10.0),
        }
    }

    fn slot(x: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, 50).into(), (32, 32).into())
    }

    #[test]
    fn a_plain_highlight_fills_its_slot_and_is_cut_to_the_window() {
        let shape = shape(0, 0.0);
        let highlight = shape.within(slot(468));
        assert_eq!(highlight.rect, slot(468));
        assert_eq!(highlight.clip, shape.window);
        assert_eq!(highlight.radii, shape.window_radii);
    }

    #[test]
    fn a_rounded_highlight_has_its_own_corners() {
        let highlight = shape(4, 6.0).within(slot(468));
        let rect = Rectangle::new((472, 54).into(), (24, 24).into());
        assert_eq!(highlight.rect, rect);
        assert_eq!(highlight.clip, rect);
        assert_eq!(highlight.radii, CornerRadii::all(6.0));
    }

    #[test]
    fn a_rounded_highlight_never_sticks_out_of_the_windows_corner() {
        let shape = shape(0, 3.0);
        for edge in [100, 468] {
            assert_eq!(
                shape.within(slot(edge)).radii,
                CornerRadii {
                    top: 10.0,
                    bottom: 3.0
                }
            );
        }
        assert_eq!(shape.within(slot(436)).radii, CornerRadii::all(3.0));
    }

    #[test]
    fn a_corner_bigger_than_the_button_cuts_it() {
        let mut shape = shape(0, 6.0);
        shape.window_radii = CornerRadii::top(30.0);
        assert_eq!(shape.within(slot(468)).clip, shape.window);
    }
}
