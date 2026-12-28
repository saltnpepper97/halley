//! Launchers and other panels fading in and out, growing and shrinking a
//! little as they do.

use std::time::Duration;

use halley_config::PanelAnimation;
use smithay::utils::{Physical, Rectangle};

use super::motion::MotionTimeline;

/// How a panel looks at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PanelVisual {
    pub(crate) alpha: f32,
    scale: f64,
}

impl PanelVisual {
    const RESTING: Self = Self {
        alpha: 1.0,
        scale: 1.0,
    };

    /// Where a part of a panel with these bounds is drawn.
    pub(crate) fn place(
        self,
        part: Rectangle<i32, Physical>,
        bounds: Rectangle<i32, Physical>,
    ) -> Rectangle<i32, Physical> {
        super::scale_rect_from_center(part, bounds, self.scale)
    }
}

/// A panel on its way from one look to another.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PanelTimeline {
    motion: MotionTimeline,
    from: PanelVisual,
    to: PanelVisual,
}

impl PanelTimeline {
    pub(crate) fn opening(config: &PanelAnimation, now: Duration) -> Self {
        Self {
            motion: MotionTimeline::new(config.open, now),
            from: gone(config),
            to: PanelVisual::RESTING,
        }
    }

    /// Goes away from how it looks now, which may be half open.
    pub(crate) fn closing(config: &PanelAnimation, now: Duration, opening: Self) -> Self {
        Self {
            motion: MotionTimeline::new(config.close, now),
            from: opening.visual_at(now),
            to: gone(config),
        }
    }

    pub(crate) fn visual_at(self, now: Duration) -> PanelVisual {
        let progress = self.motion.value_at(now);
        let faded = progress.clamp(0.0, 1.0) as f32;
        PanelVisual {
            alpha: self.from.alpha + (self.to.alpha - self.from.alpha) * faded,
            scale: self.from.scale + (self.to.scale - self.from.scale) * progress,
        }
    }

    pub(crate) fn is_finished_at(self, now: Duration) -> bool {
        self.motion.is_finished_at(now)
    }
}

fn gone(config: &PanelAnimation) -> PanelVisual {
    PanelVisual {
        alpha: 0.0,
        scale: config.scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::{AnimationCurve, AnimationMotion};

    #[test]
    fn a_panel_grows_into_place_and_closes_from_wherever_it_is() {
        let config = PanelAnimation {
            enabled: true,
            scale: 0.9,
            open: AnimationMotion::easing(100, AnimationCurve::Linear),
            close: AnimationMotion::easing(100, AnimationCurve::Linear),
        };
        let at = Duration::from_millis;
        let bounds = Rectangle::new((100, 100).into(), (400, 200).into());
        let opening = PanelTimeline::opening(&config, at(0));
        assert_eq!(opening.visual_at(at(0)).alpha, 0.0);
        assert_eq!(
            opening.visual_at(at(0)).place(bounds, bounds),
            Rectangle::new((120, 110).into(), (360, 180).into())
        );
        assert_eq!(opening.visual_at(at(100)), PanelVisual::RESTING);
        assert_eq!(opening.visual_at(at(100)).place(bounds, bounds), bounds);

        let closing = PanelTimeline::closing(&config, at(50), opening);
        assert_eq!(closing.visual_at(at(50)), opening.visual_at(at(50)));
        assert_eq!(closing.visual_at(at(150)), gone(&config));
        assert!(closing.is_finished_at(at(150)));
    }
}
