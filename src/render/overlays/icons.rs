use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::sync::{Mutex, OnceLock};

use resvg::{tiny_skia, usvg};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::memory::MemoryRenderBuffer;
use smithay::utils::{Logical, Rectangle, Transform};

const RASTER_SIZE: u32 = 48;
pub const DISPLAY_SIZE: i32 = 42;
const REGION_SVG: &[u8] = include_bytes!("../../../assets/screenshot/region.svg");
const MONITOR_SVG: &[u8] = include_bytes!("../../../assets/screenshot/screen.svg");
const WINDOW_SVG: &[u8] = include_bytes!("../../../assets/screenshot/window.svg");

const SEARCH_SVG: &[u8] = include_bytes!("../../../assets/search.svg");

type IconCache = Mutex<HashMap<([u8; 3], Icon), Option<MemoryRenderBuffer>>>;

static ICONS: OnceLock<IconCache> = OnceLock::new();

/// Halley's own symbols, drawn in whatever colour the theme asks for.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Icon {
    Region,
    Monitor,
    Window,
    Search,
}

impl Icon {
    fn svg(self) -> &'static [u8] {
        match self {
            Self::Region => REGION_SVG,
            Self::Monitor => MONITOR_SVG,
            Self::Window => WINDOW_SVG,
            Self::Search => SEARCH_SVG,
        }
    }
}

pub fn buffer(rgb: [u8; 3], icon: Icon) -> Result<MemoryRenderBuffer, Box<dyn Error>> {
    let cache = ICONS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache.lock().expect("icon cache poisoned");
    cache
        .entry((rgb, icon))
        .or_insert_with(|| rasterize_svg(icon.svg(), rgb).map(|pixels| memory_buffer(&pixels)))
        .clone()
        .ok_or_else(|| io::Error::other(format!("could not rasterize the {icon:?} icon")).into())
}

/// All of an icon. Without it, a small one would only show a corner.
pub fn whole() -> Rectangle<f64, Logical> {
    Rectangle::from_size((f64::from(RASTER_SIZE), f64::from(RASTER_SIZE)).into())
}

fn memory_buffer(pixels: &[u8]) -> MemoryRenderBuffer {
    MemoryRenderBuffer::from_slice(
        pixels,
        Fourcc::Abgr8888,
        (RASTER_SIZE as i32, RASTER_SIZE as i32),
        1,
        Transform::Normal,
        None,
    )
}

fn rasterize_svg(svg: &[u8], rgb: [u8; 3]) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let svg_size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(RASTER_SIZE, RASTER_SIZE)?;
    let scale_x = RASTER_SIZE as f32 / svg_size.width() as f32;
    let scale_y = RASTER_SIZE as f32 / svg_size.height() as f32;
    let scale = scale_x.min(scale_y);
    let dx = (RASTER_SIZE as f32 - svg_size.width() as f32 * scale) * 0.5;
    let dy = (RASTER_SIZE as f32 - svg_size.height() as f32 * scale) * 0.5;
    let transform = tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let mut pixels = pixmap.take();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = pixel[3];
        pixel[0] = ((u16::from(rgb[0]) * u16::from(alpha)) / 255) as u8;
        pixel[1] = ((u16::from(rgb[1]) * u16::from(alpha)) / 255) as u8;
        pixel[2] = ((u16::from(rgb[2]) * u16::from(alpha)) / 255) as u8;
    }
    Some(pixels)
}
