//! Rectangles that ease to wherever they were last told to go, always from
//! what is on screen.

use halley_config::AnimationMotion;
use smithay::utils::Logical;

use super::*;

/// One rectangle on a monitor, in its logical pixels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RectGlide {
    transition: RectTransition,
    target: Rectangle<i32, Physical>,
}

const STILL: VisualRect = VisualRect {
    x: 0.0,
    y: 0.0,
    width: 0.0,
    height: 0.0,
};

/// Reaches its target at once.
const AT_ONCE: AnimationMotion = AnimationMotion::Easing(halley_config::EasingMotion {
    duration_ms: 0,
    curve: halley_config::AnimationCurve::Linear,
});

/// How Halley moves things the user takes from one place to another.
pub(crate) fn motion(duration_ms: u32, animate: bool) -> AnimationMotion {
    AnimationMotion::Easing(halley_config::EasingMotion {
        duration_ms: if animate { duration_ms } else { 0 },
        curve: halley_config::AnimationCurve::EaseOutCubic,
    })
}

/// A rectangle grown or shrunk about its middle.
pub(crate) fn scaled(rect: Rectangle<i32, Physical>, scale: f64) -> Rectangle<i32, Physical> {
    let (w, h) = (f64::from(rect.size.w), f64::from(rect.size.h));
    let (grown_w, grown_h) = ((w * scale).round() as i32, (h * scale).round() as i32);
    Rectangle::new(
        (
            rect.loc.x - (grown_w - rect.size.w) / 2,
            rect.loc.y - (grown_h - rect.size.h) / 2,
        )
            .into(),
        (grown_w.max(1), grown_h.max(1)).into(),
    )
}

impl RectGlide {
    pub(crate) fn resting(rect: Rectangle<i32, Physical>) -> Self {
        Self {
            transition: RectTransition::between(
                AT_ONCE,
                Duration::ZERO,
                rect.into(),
                rect.into(),
                STILL,
            ),
            target: rect,
        }
    }

    pub(crate) fn go_to(
        &mut self,
        target: Rectangle<i32, Physical>,
        motion: AnimationMotion,
        now: Duration,
    ) {
        if target == self.target {
            return;
        }
        self.transition = RectTransition::between(
            motion,
            now,
            self.transition.rect_at(now),
            target.into(),
            self.transition.velocity_at(now),
        );
        self.target = target;
    }

    pub(crate) fn rect_at(&self, now: Duration) -> Rectangle<i32, Physical> {
        self.transition.rect_at(now).round()
    }

    pub(crate) fn finished(&self, now: Duration) -> bool {
        self.transition.is_finished_at(now)
    }
}

/// A window growing from a picture of it on screen into its place. The place
/// may move meanwhile, with the camera or a drag.
#[derive(Clone, Copy, Debug)]
pub(super) struct Landing {
    from: Rectangle<i32, Physical>,
    motion: MotionTimeline,
    /// Where in the Field it goes, for as long as the window itself is not
    /// there yet.
    ahead: Option<Rectangle<i32, Logical>>,
    /// Whether the window is still to follow.
    waiting: bool,
}

impl Landing {
    pub(super) fn finished(self, now: Duration) -> bool {
        !self.waiting && self.motion.is_finished_at(now)
    }

    fn rect(self, now: Duration, place: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        let (from, to) = (VisualRect::from(self.from), VisualRect::from(place));
        let progress = self.motion.value_at(now);
        let mix = |from: f64, to: f64| from + (to - from) * progress;
        VisualRect {
            x: mix(from.x, to.x),
            y: mix(from.y, to.y),
            width: mix(from.width, to.width),
            height: mix(from.height, to.height),
        }
        .round()
    }
}

impl WindowAnimations {
    /// Start `surface` at `from`, in its monitor's logical pixels.
    pub(crate) fn land(
        &mut self,
        surface: WlSurface,
        now: Duration,
        from: Rectangle<i32, Physical>,
        motion: AnimationMotion,
    ) {
        self.opening.remove(&surface);
        self.moving.remove(&surface);
        let motion = MotionTimeline::new(motion, now);
        if !motion.is_finished_at(now) {
            self.landing.insert(
                surface,
                Landing {
                    from,
                    motion,
                    ahead: None,
                    waiting: false,
                },
            );
        }
    }

    /// Start `surface` on its way to `to` in the Field before the window is
    /// there, or has the size it will have. It must be told when it has
    /// [`arrived`](Self::arrived).
    pub(crate) fn land_ahead(
        &mut self,
        surface: WlSurface,
        now: Duration,
        from: Rectangle<i32, Physical>,
        to: Rectangle<i32, Logical>,
        motion: AnimationMotion,
    ) {
        self.opening.remove(&surface);
        self.moving.remove(&surface);
        self.landing.insert(
            surface,
            Landing {
                from,
                motion: MotionTimeline::new(motion, now),
                ahead: Some(to),
                waiting: true,
            },
        );
    }

    /// The window is where it was going. One that does not have its new size
    /// yet keeps the picture of it until the motion ends.
    pub(crate) fn arrived(&mut self, surface: &WlSurface, right_size: bool) {
        if let Some(landing) = self.landing.get_mut(surface) {
            landing.waiting = false;
            if right_size {
                landing.ahead = None;
            }
        }
    }

    /// Where a window that is on its way ahead of itself goes.
    pub(crate) fn landing_ahead(&self, surface: &WlSurface) -> Option<Rectangle<i32, Logical>> {
        self.landing.get(surface)?.ahead
    }

    pub(crate) fn landing_visual(
        &self,
        surface: &WlSurface,
        now: Duration,
        place: Rectangle<i32, Physical>,
    ) -> Option<Rectangle<i32, Physical>> {
        self.landing
            .get(surface)
            .filter(|landing| !landing.finished(now))
            .map(|landing| landing.rect(now, place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::{AnimationCurve, EasingMotion};

    const MOTION: AnimationMotion = AnimationMotion::Easing(EasingMotion {
        duration_ms: 200,
        curve: AnimationCurve::EaseOutCubic,
    });

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn a_new_target_never_jumps() {
        let mut glide = RectGlide::resting(rect(0, 0, 800, 600));
        let start = Duration::from_secs(1);
        glide.go_to(rect(2000, 100, 200, 150), MOTION, start);
        assert_eq!(glide.rect_at(start), rect(0, 0, 800, 600));
        let half = start + Duration::from_millis(70);
        let seen = glide.rect_at(half);
        glide.go_to(rect(0, 0, 10, 10), MOTION, half);
        assert_eq!(glide.rect_at(half), seen);
        let end = half + Duration::from_millis(200);
        assert!(glide.finished(end));
        assert_eq!(glide.rect_at(end), rect(0, 0, 10, 10));
    }

    #[test]
    fn a_landing_follows_a_place_that_moves() {
        let landing = Landing {
            from: rect(1000, 0, 100, 100),
            motion: MotionTimeline::new(MOTION, Duration::ZERO),
            ahead: None,
            waiting: false,
        };
        assert_eq!(
            landing.rect(Duration::ZERO, rect(0, 0, 800, 600)),
            rect(1000, 0, 100, 100)
        );
        let end = Duration::from_millis(200);
        assert!(landing.finished(end));
        let waiting = Landing {
            waiting: true,
            ..landing
        };
        assert!(!waiting.finished(end), "the window is not there yet");
        assert_eq!(
            landing.rect(end, rect(40, 50, 800, 600)),
            rect(40, 50, 800, 600)
        );
    }
}
