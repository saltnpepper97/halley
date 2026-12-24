//! The icon card a decayed window turns into.

use super::*;
use crate::animation::DecayVisual;
use crate::render::node::NodeRenderer;
use crate::render::window_decoration::{
    CornerRadii, WindowDecorationRenderer, slot, surface_slot_for_instance,
};
use smithay::backend::renderer::Color32F;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;

/// An icon never takes up more than this much of a small card.
const LARGEST_ICON: f32 = 0.6;

pub(super) struct Card {
    pub(super) silhouette: Rectangle<i32, Physical>,
    pub(super) radius: f32,
    /// Zoom of the Field, which the icon follows.
    pub(super) scale: f32,
    pub(super) alpha: f32,
    pub(super) decay: DecayVisual,
}

/// The whole window inside its border: its contents, and the title bar above
/// them if it has one.
pub(super) fn silhouette(
    contents: Rectangle<i32, Physical>,
    titlebar_height: Option<i32>,
    border_width: i32,
) -> Rectangle<i32, Physical> {
    let above = titlebar_height.map_or(0, |height| (height - border_width.max(0)).max(0));
    Rectangle::new(
        (contents.loc.x, contents.loc.y - above).into(),
        (contents.size.w, contents.size.h + above).into(),
    )
}

fn icon_rect(card: Rectangle<i32, Physical>, size: f32) -> Rectangle<i32, Physical> {
    let shorter = card.size.w.min(card.size.h) as f32;
    let size = (size.min(shorter * LARGEST_ICON).round() as i32).max(1);
    Rectangle::new(
        (
            card.loc.x + (card.size.w - size) / 2,
            card.loc.y + (card.size.h - size) / 2,
        )
            .into(),
        (size, size).into(),
    )
}

impl Card {
    pub(super) fn icon(
        &self,
        renderer: &mut GlesRenderer,
        nodes: &mut NodeRenderer,
        app_id: &str,
        config: &halley_config::Decay,
    ) -> Option<SceneElement> {
        let alpha = self.decay.icon as f32 * self.alpha;
        if alpha <= 0.0 {
            return None;
        }
        let rect = icon_rect(self.silhouette, config.icon_size as f32 * self.scale);
        nodes
            .app_icon_element(renderer, app_id, rect, alpha)
            .map(SceneElement::NodeTexture)
    }

    pub(super) fn background(
        &self,
        renderer: &mut GlesRenderer,
        decoration: &mut WindowDecorationRenderer,
        surface: &WlSurface,
        config: &halley_config::Decay,
    ) -> SceneElement {
        let [r, g, b] = config.background_color;
        let alpha = self.decay.backdrop as f32 * self.alpha * config.background_opacity;
        decoration
            .tint_element_with_radii(
                renderer,
                surface_slot_for_instance(surface, slot::DECAY_CARD, None),
                self.silhouette,
                CornerRadii::all(self.radius),
                Color32F::new(r, g, b, 1.0),
                alpha,
            )
            .map(SceneElement::RoundedTexture)
            .unwrap_or_else(|| {
                SceneElement::Border(crate::render::solid_color_element(
                    surface_slot_for_instance(surface, slot::DECAY_CARD_FALLBACK, None),
                    self.silhouette,
                    Color32F::new(r, g, b, 1.0) * alpha,
                ))
            })
    }

    pub(super) fn border(
        &self,
        renderer: &mut GlesRenderer,
        decoration: &mut WindowDecorationRenderer,
        surface: &WlSurface,
        width: i32,
        color: Color32F,
    ) -> Vec<SceneElement> {
        let alpha = self.decay.backdrop as f32 * self.alpha;
        let rounded = decoration.border_element(
            renderer,
            surface_slot_for_instance(surface, slot::DECAY_BORDER, None),
            self.silhouette,
            width,
            self.radius,
            color,
            alpha,
        );
        match rounded {
            Some(border) => vec![SceneElement::WindowBorder(border)],
            None => crate::render::border_strips(
                std::array::from_fn(|index| {
                    surface_slot_for_instance(surface, slot::BORDER_FALLBACK + index, None)
                }),
                self.silhouette,
                width,
                color * alpha,
            )
            .into_iter()
            .map(SceneElement::Border)
            .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn the_card_is_as_large_as_the_whole_window() {
        let contents = rect(100, 100, 400, 300);
        assert_eq!(silhouette(contents, None, 2), contents);
        // The border goes around the card, where the title bar's top was.
        assert_eq!(silhouette(contents, Some(30), 2), rect(100, 72, 400, 328));
    }

    #[test]
    fn the_icon_is_centred_and_fits_small_cards() {
        assert_eq!(
            icon_rect(rect(0, 0, 400, 300), 64.0),
            rect(168, 118, 64, 64)
        );
        assert_eq!(icon_rect(rect(10, 10, 200, 50), 64.0), rect(95, 20, 30, 30));
    }
}
