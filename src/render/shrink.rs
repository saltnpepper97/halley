//! The desktop drawn smaller, in its frame in the overview.

use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement, UnderlyingStorage};
use smithay::backend::renderer::gles::{GlesError, GlesFrame, GlesRenderer};
use smithay::backend::renderer::utils::{CommitCounter, DamageSet};
use smithay::utils::{
    Buffer, Physical, Point, Rectangle, Scale, Size, Transform, user_data::UserDataMap,
};

use super::scene::SceneElement;
use crate::shell::overview::Shrunk;

/// A scene element in a smaller desktop.
pub struct ShrunkElement {
    inner: Box<SceneElement>,
    shrunk: Shrunk,
}

pub(super) fn element(mut inner: SceneElement, mut shrunk: Shrunk) -> SceneElement {
    match inner {
        // Blur is made for where it ends up; see `BackdropBlurRenderer::set_shrunk`.
        SceneElement::BackdropBlur(_) => return inner,
        SceneElement::Sliding(sliding) => {
            return sliding.map(|inner| element(inner, shrunk), shrunk.scale);
        }
        // It draws into a picture of its own size first.
        SceneElement::WindowOpen(ref mut opening) => {
            opening.apply_display_scale(shrunk.scale);
            shrunk.scale = 1.0;
        }
        _ => {}
    }
    SceneElement::Shrunk(ShrunkElement {
        inner: Box::new(inner),
        shrunk,
    })
}

impl Element for ShrunkElement {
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
        self.shrunk.rect(self.inner.geometry(scale))
    }
    fn transform(&self) -> Transform {
        self.inner.transform()
    }
    fn alpha(&self) -> f32 {
        self.inner.alpha()
    }
    fn kind(&self) -> Kind {
        // Never on a hardware plane, which would show it at its full size.
        Kind::Unspecified
    }
    fn is_framebuffer_effect(&self) -> bool {
        self.inner.is_framebuffer_effect()
    }
    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        DamageSet::from_slice(
            &self
                .inner
                .damage_since(scale, commit)
                .iter()
                .map(|rect| rect.to_f64().upscale(self.shrunk.scale).to_i32_up())
                .map(|rect: Rectangle<i32, Physical>| {
                    // Rounding can put the element a pixel off to either side.
                    Rectangle::new(
                        rect.loc - Point::from((1, 1)),
                        rect.size + Size::from((2, 2)),
                    )
                })
                .collect::<Vec<_>>(),
        )
    }
    // Opaque regions stay empty, since their edges would have to be rounded inward.
}

impl RenderElement<GlesRenderer> for ShrunkElement {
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
