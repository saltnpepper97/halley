use std::error::Error;

use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::{Kind, render_elements};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Logical, Physical, Rectangle};

pub use super::capture_assets::CaptureIcon;
use super::capture_assets::DISPLAY_SIZE;

render_elements! {
    pub CaptureOverlayElement<=GlesRenderer>;
    Icon=MemoryRenderBufferRenderElement<GlesRenderer>,
    Card=crate::render::node::LabelRenderElement,
}

/// Draws a bar of choices, each an icon and whether it can be chosen.
pub fn choice_bar_elements(
    renderer: &mut GlesRenderer,
    node_renderer: &mut crate::render::node::NodeRenderer,
    output: Rectangle<i32, Logical>,
    layout: &crate::capture::choice_bar::ChoiceBar,
    choices: &[(CaptureIcon, bool)],
    selection: crate::capture::choice_bar::BarSelection,
    visuals: crate::render::overlays::shell::OverlayVisuals,
) -> Result<Vec<CaptureOverlayElement>, Box<dyn Error>> {
    let localize = |rectangle: Rectangle<i32, Logical>| {
        Rectangle::<i32, Physical>::new(
            (rectangle.loc - output.loc).to_physical(1),
            rectangle.size.to_physical(1),
        )
    };
    let mut elements = Vec::new();
    let bar = localize(layout.bar);
    elements.push(CaptureOverlayElement::Card(
        crate::render::overlays::shell::card_element(
            renderer,
            node_renderer,
            bar,
            visuals,
            visuals.fill,
            0.96,
        )?,
    ));

    for (index, (item, (icon, enabled))) in layout.items.iter().zip(choices).enumerate() {
        let disabled = !enabled;
        let active = !disabled && (selection.selected == index || selection.hovered == Some(index));
        let item = localize(*item);
        let fill = if disabled {
            visuals.key_fill.mix(visuals.fill, 0.55)
        } else if active {
            visuals.fill.mix(visuals.border, 0.12)
        } else {
            visuals.key_fill
        };
        let accent = if disabled {
            visuals.subtext.mix(visuals.fill, 0.45)
        } else if active {
            visuals.border
        } else {
            visuals.subtext
        };
        let mut item_visuals = visuals;
        item_visuals.border = accent;
        item_visuals.border_px = if visuals.border_px > 0.0 { 2.0 } else { 0.0 };
        elements.push(CaptureOverlayElement::Card(
            crate::render::overlays::shell::card_element(
                renderer,
                node_renderer,
                item,
                item_visuals,
                fill,
                if disabled {
                    0.50
                } else if active {
                    0.98
                } else {
                    0.94
                },
            )?,
        ));
        let icon_size = DISPLAY_SIZE
            .min(item.size.w - 12)
            .min(item.size.h - 12)
            .max(12);
        let location = (
            f64::from(item.loc.x + (item.size.w - icon_size) / 2),
            f64::from(item.loc.y + (item.size.h - icon_size) / 2),
        );
        let alpha = if disabled {
            0.30
        } else if active {
            1.0
        } else {
            0.72
        };
        let icon_rgb = if active {
            visuals.text.bytes()
        } else {
            visuals.subtext.bytes()
        };
        let icon = super::capture_assets::buffer(icon_rgb, *icon)?;
        let icon = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            location,
            &icon,
            Some(alpha),
            None,
            Some((icon_size, icon_size).into()),
            Kind::Unspecified,
        )?;
        elements.push(CaptureOverlayElement::Icon(icon));
    }
    Ok(elements)
}
