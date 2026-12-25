//! What an app showed at its old size fading out over what it shows at its new
//! one, for windows that change size without a fullscreen or maximize
//! transition.
//!
//! The live window is always underneath, so it keeps updating.

use std::collections::HashMap;
use std::error::Error;
use std::time::Duration;

use halley_config::AnimationMotion;
use smithay::backend::renderer::Renderer;
use smithay::backend::renderer::element::Id;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::utils::{CommitCounter, with_renderer_surface_state};
use smithay::desktop::Window;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Physical, Rectangle, Size};
use smithay::wayland::seat::WaylandFocus;

use super::resize::{ResizeRenderElement, ResizeRenderer};
use super::window_decoration::CornerRadii;
use super::window_texture::{ResizeWindowTexture, capture_for_resize};
use crate::animation::MotionTimeline;

/// How long the old picture is kept for an app that has not drawn at its new
/// size.
const PATIENCE: Duration = Duration::from_secs(1);

struct Fade {
    id: Id,
    previous: ResizeWindowTexture,
    size: Option<Size<i32, Logical>>,
    motion: AnimationMotion,
    since: Duration,
    /// Runs from the first frame with contents of another size.
    timeline: Option<MotionTimeline>,
}

impl Fade {
    fn finished(&self, now: Duration) -> bool {
        self.timeline.map_or_else(
            || now.saturating_sub(self.since) > PATIENCE,
            |timeline| timeline.is_finished_at(now),
        )
    }
}

#[derive(Default)]
pub struct ContentFades {
    fades: HashMap<WlSurface, Fade>,
    renderer: ResizeRenderer,
}

fn surface_size(surface: &WlSurface) -> Option<Size<i32, Logical>> {
    with_renderer_surface_state(surface, |state| state.surface_size()).flatten()
}

impl ContentFades {
    /// Keep what a window shows now, just before its app may draw at another
    /// size.
    pub fn capture(
        &mut self,
        renderer: &mut GlesRenderer,
        window: &Window,
        motion: AnimationMotion,
        now: Duration,
    ) -> Result<(), Box<dyn Error>> {
        let surface = window
            .wl_surface()
            .ok_or("a window that changes size has no surface")?
            .into_owned();
        let previous = capture_for_resize(renderer, window, None)?;
        let fade = Fade {
            id: Id::new(),
            previous,
            size: surface_size(&surface),
            motion,
            since: now,
            timeline: None,
        };
        self.fades.insert(surface, fade);
        Ok(())
    }

    pub fn remove(&mut self, surface: &WlSurface) {
        self.fades.remove(surface);
    }

    /// Drop the fades that are over. Returns whether any is under way.
    pub fn cleanup(&mut self, now: Duration) -> bool {
        self.fades.retain(|_, fade| !fade.finished(now));
        self.fades.values().any(|fade| fade.timeline.is_some())
    }

    /// The old contents to draw over the live window, if they still show.
    pub fn element(
        &mut self,
        renderer: &mut GlesRenderer,
        surface: &WlSurface,
        destination: Rectangle<i32, Physical>,
        alpha: f32,
        radii: CornerRadii,
        now: Duration,
    ) -> Result<Option<ResizeRenderElement>, Box<dyn Error>> {
        let Some(fade) = self.fades.get_mut(surface) else {
            return Ok(None);
        };
        if fade.previous.context != renderer.context_id() {
            self.fades.remove(surface);
            return Ok(None);
        }
        if fade.timeline.is_none() {
            if surface_size(surface) == fade.size {
                return Ok(None);
            }
            fade.timeline = Some(MotionTimeline::new(fade.motion, now));
        }
        let gone = fade
            .timeline
            .map_or(0.0, |timeline| timeline.value_at(now))
            .clamp(0.0, 1.0);
        if gone >= 1.0 {
            return Ok(None);
        }
        let element = self.renderer.element(
            renderer,
            fade.id.clone(),
            &fade.previous,
            fade.previous.clone(),
            destination,
            0.0,
            alpha * (1.0 - gone) as f32,
            radii,
            CommitCounter::default(),
        )?;
        Ok(Some(element))
    }
}
