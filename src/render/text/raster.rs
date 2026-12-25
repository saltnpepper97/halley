//! Turns a line of text into pixels with cosmic-text: finds the font, shapes
//! the text and draws its glyphs.
use cosmic_text::{
    Attrs, Buffer as TextBuffer, Color, Family, FontSystem, Hinting, Metrics, Shaping, Style,
    SwashCache, Weight,
};

const HINTING_MAX_SIZE_PX: u16 = 16;
/// Spare room after every text.
pub(in crate::render) const TRAILING_PAD: i32 = 2;

/// Premultiplied RGBA.
pub(super) struct TextRaster {
    pub(super) pixels: Vec<u8>,
    pub(super) width: i32,
    pub(super) height: i32,
}

pub(super) struct TextSystem {
    fonts: FontSystem,
    glyphs: SwashCache,
}

impl TextSystem {
    pub(super) fn new() -> Self {
        Self {
            fonts: FontSystem::new(),
            glyphs: SwashCache::new(),
        }
    }

    /// Nothing is kept: the caller caches the finished textures.
    pub(super) fn raster(
        &mut self,
        family: &str,
        size_px: u16,
        text: &str,
        rgb: [u8; 3],
    ) -> Option<TextRaster> {
        if text.is_empty() {
            return None;
        }
        let Self { fonts, glyphs } = self;
        let font_size = size_px.max(1) as f32;
        let mut buffer = shape_buffer(fonts, text, size_px, family);
        buffer.shape_until_scroll(fonts, true);

        let mut width = 0_i32;
        let mut height = 0_i32;
        for run in buffer.layout_runs() {
            width = width.max(run.line_w.ceil() as i32);
            height = height.max((run.line_top + run.line_height).ceil() as i32);
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                if let Some(image) = glyphs.get_image(fonts, physical.cache_key).as_ref() {
                    let glyph_width = i32::try_from(image.placement.width).unwrap_or(i32::MAX);
                    let right = physical
                        .x
                        .saturating_add(image.placement.left)
                        .saturating_add(glyph_width);
                    width = width.max(right);
                }
            }
        }
        width = width.max(1).saturating_add(TRAILING_PAD);
        height = height.max((font_size * 1.25).ceil() as i32).max(1);

        let mut pixels = vec![0_u8; width as usize * height as usize * 4];
        let color = Color::rgba(rgb[0], rgb[1], rgb[2], 255);
        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                let physical = glyph.physical((0.0, run.line_y), 1.0);
                glyphs.with_pixels(fonts, physical.cache_key, color, |gx, gy, pixel| {
                    let x = physical.x + gx;
                    let y = physical.y + gy;
                    if x < 0 || y < 0 || x >= width || y >= height {
                        return;
                    }
                    let index = ((y as usize * width as usize) + x as usize) * 4;
                    let alpha = pixel.a() as f32 / 255.0;
                    // Smithay's GLES path expects premultiplied RGBA.
                    pixels[index] = (pixel.r() as f32 * alpha).round() as u8;
                    pixels[index + 1] = (pixel.g() as f32 * alpha).round() as u8;
                    pixels[index + 2] = (pixel.b() as f32 * alpha).round() as u8;
                    pixels[index + 3] = pixel.a();
                });
            }
        }
        Some(TextRaster {
            pixels,
            width,
            height,
        })
    }
}

fn shape_buffer(
    font_system: &mut FontSystem,
    text: &str,
    size_px: u16,
    family: &str,
) -> TextBuffer {
    let font_size = size_px.max(1) as f32;
    let mut buffer = TextBuffer::new(
        font_system,
        Metrics::new(font_size, (font_size * 1.25).ceil()),
    );
    buffer.set_hinting(if size_px <= HINTING_MAX_SIZE_PX {
        Hinting::Enabled
    } else {
        Hinting::Disabled
    });
    buffer.set_size(None, None);
    let request = parse_font_request(family);
    let resolved = resolve_named_family(font_system, request.family);
    buffer.set_text(
        text,
        &Attrs::new()
            .family(resolve_family(
                resolved.as_deref().unwrap_or(request.family),
            ))
            .style(request.style)
            .weight(request.weight),
        Shaping::Advanced,
        None,
    );
    buffer
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FontRequest<'a> {
    family: &'a str,
    style: Style,
    weight: Weight,
}

fn parse_font_request(requested: &str) -> FontRequest<'_> {
    let trimmed = requested.trim();
    let mut family = if trimmed.is_empty() {
        "monospace"
    } else {
        trimmed
    };
    let mut style = Style::Normal;
    let mut weight = Weight::NORMAL;
    loop {
        if style == Style::Normal {
            if let Some(stripped) = strip_suffix(family, &[" italic"]) {
                family = stripped;
                style = Style::Italic;
                continue;
            }
            if let Some(stripped) = strip_suffix(family, &[" oblique"]) {
                family = stripped;
                style = Style::Oblique;
                continue;
            }
        }
        if weight == Weight::NORMAL {
            for (suffixes, parsed) in [
                (
                    &[" extra bold", " extra-bold", " extrabold"][..],
                    Weight::EXTRA_BOLD,
                ),
                (
                    &[" semi bold", " semi-bold", " semibold"][..],
                    Weight::SEMIBOLD,
                ),
                (
                    &[" extra light", " extra-light", " extralight"][..],
                    Weight::EXTRA_LIGHT,
                ),
                (&[" bold"][..], Weight::BOLD),
                (&[" medium"][..], Weight::MEDIUM),
                (&[" light"][..], Weight::LIGHT),
                (&[" thin"][..], Weight::THIN),
                (&[" black"][..], Weight::BLACK),
            ] {
                if let Some(stripped) = strip_suffix(family, suffixes) {
                    family = stripped;
                    weight = parsed;
                    break;
                }
            }
            if weight != Weight::NORMAL {
                continue;
            }
        }
        break;
    }
    FontRequest {
        family,
        style,
        weight,
    }
}

fn strip_suffix<'a>(family: &'a str, suffixes: &[&str]) -> Option<&'a str> {
    let folded = family.to_ascii_lowercase();
    suffixes.iter().find_map(|suffix| {
        folded
            .ends_with(suffix)
            .then(|| family[..family.len() - suffix.len()].trim_end())
    })
}

fn resolve_family(family: &str) -> Family<'_> {
    match family.trim().to_ascii_lowercase().as_str() {
        "serif" => Family::Serif,
        "sans-serif" | "sans_serif" | "sansserif" | "sans" => Family::SansSerif,
        "cursive" => Family::Cursive,
        "fantasy" => Family::Fantasy,
        "monospace" => Family::Monospace,
        _ => Family::Name(family),
    }
}

fn resolve_named_family(font_system: &FontSystem, requested: &str) -> Option<String> {
    if matches!(
        resolve_family(requested),
        Family::Serif | Family::SansSerif | Family::Cursive | Family::Fantasy | Family::Monospace
    ) {
        return None;
    }
    let requested = fold_font_name(requested);
    font_system.db().faces().find_map(|face| {
        face.families
            .iter()
            .map(|(family, _)| family.as_str())
            .find(|family| fold_font_name(family) == requested)
            .map(str::to_string)
            .or_else(|| {
                (fold_font_name(&face.post_script_name) == requested)
                    .then(|| face.families.first().map(|(family, _)| family.clone()))
                    .flatten()
            })
    })
}

fn fold_font_name(name: &str) -> String {
    name.chars()
        .filter(|character| !matches!(character, ' ' | '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn family_suffixes_select_weight_and_style_without_losing_the_name() {
        let parsed = parse_font_request("CommitMono Nerd Font Semi-Bold Italic");
        assert_eq!(parsed.family, "CommitMono Nerd Font");
        assert_eq!(parsed.weight, Weight::SEMIBOLD);
        assert_eq!(parsed.style, Style::Italic);
    }
}
