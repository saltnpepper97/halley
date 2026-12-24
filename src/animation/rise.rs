//! Windows that come up slightly into their place, and sink away from it.

use halley_config::AnimationMotion;
use smithay::utils::{Physical, Rectangle};

use super::{VisualRect, motion::MotionSample};

/// A rising window is opaque after this much of its time, before the last,
/// slowest part of its way.
const OPAQUE_PROGRESS: f64 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rise {
    scale: f64,
    distance: f64,
}

impl Rise {
    pub(super) fn new(scale: f64, distance: u32) -> Self {
        Self {
            scale,
            distance: f64::from(distance),
        }
    }

    /// Where a window is, from below at 0 to in place at 1.
    pub(super) fn rect(self, bounds: Rectangle<i32, Physical>, progress: f64) -> VisualRect {
        let scale = (self.scale + (1.0 - self.scale) * progress).max(0.0);
        let mut rect = VisualRect::scaled(bounds, scale);
        rect.y += self.distance * (1.0 - progress);
        rect
    }

    pub(super) fn velocity(self, bounds: Rectangle<i32, Physical>, velocity: f64) -> VisualRect {
        let mut rect = VisualRect::scaled_velocity(bounds, (1.0 - self.scale) * velocity);
        rect.y -= self.distance * velocity;
        rect
    }
}

pub(super) fn alpha(motion: AnimationMotion, sample: MotionSample) -> f32 {
    let progress = match motion {
        AnimationMotion::Easing(_) => sample.linear_progress / OPAQUE_PROGRESS,
        // Most of a spring's time is spent settling.
        AnimationMotion::Spring(_) => sample.value,
    };
    progress.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_comes_from_below_and_may_go_slightly_past() {
        let rise = Rise::new(0.9, 20);
        let bounds = Rectangle::new((100, 100).into(), (400, 200).into());
        let start = rise.rect(bounds, 0.0).round();
        assert_eq!(start, Rectangle::new((120, 130).into(), (360, 180).into()));
        assert_eq!(rise.rect(bounds, 1.0).round(), bounds);
        let past = rise.rect(bounds, 1.1).round();
        assert!(past.size.w > 400 && past.loc.y < 100);
    }
}
