//! Which panels are opening, and the pictures of those that are closing.

use std::collections::HashMap;
use std::time::Duration;

use halley_config::{Animations, PanelAnimation};
use smithay::backend::renderer::element::Id;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::shell::wlr_layer::Layer;

use super::window_texture::WindowTexture;
use crate::animation::panel::{PanelTimeline, PanelVisual};

/// A panel as it was when its app took it away.
pub(crate) struct PanelPicture {
    pub(crate) texture: WindowTexture,
    pub(crate) output: String,
    pub(crate) namespace: String,
    pub(crate) layer: Layer,
    /// On its monitor.
    pub(crate) geometry: Rectangle<i32, Logical>,
    /// The parts whose background the app wanted blurred.
    pub(crate) blur: Vec<Rectangle<i32, Logical>>,
}

pub(crate) struct ClosingPanel {
    pub(crate) id: Id,
    pub(crate) picture: PanelPicture,
    timeline: PanelTimeline,
}

impl ClosingPanel {
    pub(crate) fn visual_at(&self, now: Duration) -> PanelVisual {
        self.timeline.visual_at(now)
    }
}

struct Open {
    output: String,
    timeline: PanelTimeline,
}

pub(crate) struct PanelAnimations {
    /// `None` while they are turned off.
    config: Option<PanelAnimation>,
    /// Those that opened with the animation, for as long as they are there.
    open: HashMap<WlSurface, Open>,
    closing: Vec<ClosingPanel>,
}

impl PanelAnimations {
    pub(crate) fn new(animations: &Animations) -> Self {
        Self {
            config: wanted(animations),
            open: HashMap::new(),
            closing: Vec::new(),
        }
    }

    pub(crate) fn reload(&mut self, animations: &Animations) {
        self.config = wanted(animations);
    }

    pub(crate) fn opened(&mut self, surface: WlSurface, output: String, now: Duration) {
        if let Some(config) = &self.config {
            let timeline = PanelTimeline::opening(config, now);
            self.open.insert(surface, Open { output, timeline });
        }
    }

    /// Forget a panel that goes away, and say how it is to go: `None` if it just
    /// disappears.
    pub(crate) fn leaving(&mut self, surface: &WlSurface, now: Duration) -> Option<PanelTimeline> {
        let open = self.open.remove(surface)?;
        let config = self.config.as_ref()?;
        Some(PanelTimeline::closing(config, now, open.timeline))
    }

    pub(crate) fn closed(&mut self, picture: PanelPicture, timeline: PanelTimeline) {
        self.closing.push(ClosingPanel {
            id: Id::new(),
            picture,
            timeline,
        });
    }

    /// How an opening panel looks, or `None` once it is there.
    pub(crate) fn opening(&self, surface: &WlSurface, now: Duration) -> Option<PanelVisual> {
        let timeline = self.open.get(surface)?.timeline;
        (!timeline.is_finished_at(now)).then(|| timeline.visual_at(now))
    }

    /// The closing panels of a layer, the last to go first.
    pub(crate) fn closing_on<'a>(
        &'a self,
        output: &'a str,
        layer: Layer,
        now: Duration,
    ) -> impl Iterator<Item = &'a ClosingPanel> {
        self.closing.iter().rev().filter(move |panel| {
            panel.picture.output == output
                && panel.picture.layer == layer
                && !panel.timeline.is_finished_at(now)
        })
    }

    pub(crate) fn is_animating_on_output(&self, output: &str, now: Duration) -> bool {
        let opening = self
            .open
            .values()
            .map(|panel| (&panel.output, panel.timeline));
        let closing = self
            .closing
            .iter()
            .map(|panel| (&panel.picture.output, panel.timeline));
        opening
            .chain(closing)
            .any(|(on, timeline)| on == output && !timeline.is_finished_at(now))
    }

    pub(crate) fn cleanup(&mut self, now: Duration) {
        self.closing
            .retain(|panel| !panel.timeline.is_finished_at(now));
    }
}

fn wanted(animations: &Animations) -> Option<PanelAnimation> {
    (animations.enabled && animations.panel.enabled).then_some(animations.panel)
}
