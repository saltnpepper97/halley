//! The slide between two workspaces of a monitor.
//!
//! The workspace that leaves is a picture taken as it left; the one that
//! arrives is live. Only windows and nodes move: the wallpaper and panels
//! belong to the monitor and stay where they are.

use std::collections::HashMap;
use std::error::Error;
use std::time::Duration;

use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::gles::{GlesError, GlesFrame, GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::{
    CommitCounter, DamageSet, OpaqueRegions, draw_render_elements,
};
use smithay::backend::renderer::{Bind, Color32F, Frame, Offscreen, Renderer};
use smithay::utils::{
    Buffer, Logical, Physical, Rectangle, Scale, Size, Transform, user_data::UserDataMap,
};

use super::scene::SceneElement;
use super::window_texture::WindowTexture;
use crate::animation::MotionTimeline;

struct Slide {
    outgoing: WindowTexture,
    id: Id,
    timeline: MotionTimeline,
    /// The new workspace comes in from the right.
    from_right: bool,
}

#[derive(Default)]
pub(crate) struct WorkspaceSlides {
    by_output: HashMap<String, Slide>,
}

impl WorkspaceSlides {
    pub(crate) fn start(
        &mut self,
        output: String,
        outgoing: WindowTexture,
        timeline: MotionTimeline,
        from_right: bool,
    ) {
        self.by_output.insert(
            output,
            Slide {
                outgoing,
                id: Id::new(),
                timeline,
                from_right,
            },
        );
    }

    /// Whether a monitor is sliding. Drops the picture once it is done.
    pub(crate) fn tick(&mut self, output: &str, now: Duration) -> bool {
        let finished = self
            .by_output
            .get(output)
            .is_some_and(|slide| slide.timeline.is_finished_at(now));
        if finished {
            self.by_output.remove(output);
            // One more frame shows everything at rest.
            return true;
        }
        self.by_output.contains_key(output)
    }

    /// How far the arriving workspace still is from its place, and the picture
    /// of the leaving one.
    pub(super) fn frame(
        &self,
        renderer: &GlesRenderer,
        output: &str,
        size: Size<i32, Logical>,
        now: Duration,
    ) -> Option<(i32, SceneElement)> {
        let slide = self.by_output.get(output)?;
        if slide.timeline.is_finished_at(now) || slide.outgoing.context != renderer.context_id() {
            return None;
        }
        let (incoming, outgoing) = offsets(slide.timeline.value_at(now), size.w, slide.from_right);
        let destination = Rectangle::new((outgoing, 0).into(), size.to_physical(1));
        let picture = slide
            .outgoing
            .render_element(slide.id.clone(), destination, 1.0);
        Some((incoming, SceneElement::Closing(picture)))
    }
}

/// Horizontal offsets of the arriving and the leaving workspace.
fn offsets(progress: f64, width: i32, from_right: bool) -> (i32, i32) {
    let start = if from_right { width } else { -width };
    let incoming = (f64::from(start) * (1.0 - progress)).round() as i32;
    (incoming, incoming - start)
}

/// Draw a scene into a transparent picture.
pub(crate) fn picture(
    renderer: &mut GlesRenderer,
    size: Size<i32, Physical>,
    elements: &[SceneElement],
) -> Result<WindowTexture, Box<dyn Error>> {
    let mut texture = <GlesRenderer as Offscreen<GlesTexture>>::create_buffer(
        renderer,
        Fourcc::Abgr8888,
        Size::<i32, Buffer>::from((size.w, size.h)),
    )?;
    let damage = Rectangle::<i32, Physical>::from_size(size);
    {
        let mut target = renderer.bind(&mut texture)?;
        let mut frame = renderer.render(&mut target, size, Transform::Normal)?;
        frame.clear(Color32F::TRANSPARENT, &[damage])?;
        draw_render_elements(&mut frame, 1.0, elements, &[damage])?;
        let _ = frame.finish()?;
    }
    Ok(WindowTexture {
        texture,
        context: renderer.context_id(),
    })
}

/// A scene element moved sideways.
pub struct SlidingElement {
    inner: Box<SceneElement>,
    offset: i32,
}

impl SlidingElement {
    /// Convert the element and how far it is moved to another scale.
    pub(super) fn map(
        self,
        convert: impl FnOnce(SceneElement) -> SceneElement,
        scale: f64,
    ) -> SceneElement {
        slide(
            convert(*self.inner),
            (f64::from(self.offset) * scale).round() as i32,
        )
    }
}

pub(super) fn slide(inner: SceneElement, offset: i32) -> SceneElement {
    SceneElement::Sliding(SlidingElement {
        inner: Box::new(inner),
        offset,
    })
}

impl Element for SlidingElement {
    fn id(&self) -> &Id {
        self.inner.id()
    }
    fn current_commit(&self) -> CommitCounter {
        self.inner.current_commit()
    }
    fn src(&self) -> Rectangle<f64, Buffer> {
        self.inner.src()
    }
    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        let mut geometry = self.inner.geometry(scale);
        geometry.loc.x += self.offset;
        geometry
    }
    fn transform(&self) -> Transform {
        self.inner.transform()
    }
    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }
    fn kind(&self) -> Kind {
        Kind::Unspecified
    }
    fn is_framebuffer_effect(&self) -> bool {
        self.inner.is_framebuffer_effect()
    }
    // Damage and opaque regions are relative to the element, so they move
    // with it.
    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.inner.damage_since(scale, commit)
    }
    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.inner.opaque_regions(scale)
    }
}

impl RenderElement<GlesRenderer> for SlidingElement {
    fn capture_framebuffer(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        cache: &UserDataMap,
    ) -> Result<(), GlesError> {
        self.inner.capture_framebuffer(frame, src, dst, cache)
    }
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque: &[Rectangle<i32, Physical>],
        cache: Option<&UserDataMap>,
    ) -> Result<(), GlesError> {
        self.inner.draw(frame, src, dst, damage, opaque, cache)
    }
    fn underlying_storage(&self, _renderer: &mut GlesRenderer) -> Option<UnderlyingStorage<'_>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_workspaces_move_side_by_side() {
        assert_eq!(offsets(0.0, 1920, true), (1920, 0));
        assert_eq!(offsets(0.5, 1920, true), (960, -960));
        assert_eq!(offsets(1.0, 1920, true), (0, -1920));
        assert_eq!(offsets(0.0, 1920, false), (-1920, 0));
        assert_eq!(offsets(1.0, 1920, false), (0, 1920));
    }
}
