use std::time::Duration;

use halley_config::{WindowCloseAnimation, WindowCloseAnimationType};
use smithay::utils::{Physical, Rectangle};

use super::motion::MotionTimeline;
use super::rise::Rise;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CloseVisual {
    pub(crate) scale: f64,
    pub(crate) alpha: f32,
    pub(crate) progress: f64,
    /// Custom shaders shape their own motion, so they get even time from 0 to 1.
    /// Halley's own follow the curve.
    pub(crate) shader_progress: f64,
    sink: Option<Rise>,
}

impl CloseVisual {
    pub(crate) fn destination(self, bounds: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        match self.sink {
            Some(sink) => sink.rect(bounds, 1.0 - self.progress).round(),
            None => super::scale_rect_from_center(bounds, bounds, self.scale),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CloseTimeline {
    motion: MotionTimeline,
    sink: Rise,
    animation_type: WindowCloseAnimationType,
    start_alpha: f32,
    custom_shader: bool,
}

impl CloseTimeline {
    pub(crate) fn new(
        config: WindowCloseAnimation,
        started_at: Duration,
        start_alpha: f32,
    ) -> Self {
        Self {
            motion: MotionTimeline::new(config.motion, started_at),
            sink: Rise::new(config.scale, config.distance),
            animation_type: config.animation_type,
            start_alpha: start_alpha.clamp(0.0, 1.0),
            custom_shader: config.custom_shader.is_some(),
        }
    }

    pub(crate) fn shader_pixels(self) -> bool {
        self.custom_shader || self.animation_type == WindowCloseAnimationType::Fold
    }

    pub(crate) fn visual_at(self, now: Duration) -> CloseVisual {
        let linear_progress = self.motion.linear_progress_at(now);
        let progress = self.motion.value_at(now);
        let gone = progress.clamp(0.0, 1.0);
        let visual = CloseVisual {
            scale: 1.0,
            alpha: self.start_alpha,
            progress,
            shader_progress: if self.custom_shader {
                linear_progress
            } else {
                gone
            },
            sink: None,
        };
        match self.animation_type {
            WindowCloseAnimationType::Shrink => CloseVisual {
                scale: (1.0 - progress).max(0.0),
                ..visual
            },
            // Folding only fades when its shader did not load.
            WindowCloseAnimationType::Fade | WindowCloseAnimationType::Fold => CloseVisual {
                alpha: self.start_alpha * (1.0 - gone) as f32,
                ..visual
            },
            WindowCloseAnimationType::Sink => CloseVisual {
                alpha: self.start_alpha * (1.0 - gone) as f32,
                sink: Some(self.sink),
                ..visual
            },
        }
    }

    pub(crate) fn is_finished_at(self, now: Duration) -> bool {
        self.motion.is_finished_at(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::{AnimationCurve, AnimationMotion};

    fn config(animation_type: WindowCloseAnimationType) -> WindowCloseAnimation {
        WindowCloseAnimation {
            enabled: true,
            animation_type,
            motion: AnimationMotion::easing(200, AnimationCurve::EaseInOutCubic),
            ..WindowCloseAnimation::default()
        }
    }

    #[test]
    fn zero_duration_finishes_immediately() {
        let mut config = config(WindowCloseAnimationType::Shrink);
        config.motion = AnimationMotion::IMMEDIATE;
        let now = Duration::from_secs(1);
        let timeline = CloseTimeline::new(config, now, 1.0);

        assert!(timeline.is_finished_at(now));
        assert_eq!(timeline.visual_at(now).scale, 0.0);
    }

    #[test]
    fn shader_clock_is_linear_while_cpu_envelopes_stay_eased() {
        let timeline = CloseTimeline::new(
            WindowCloseAnimation {
                custom_shader: Some("close.frag".into()),
                ..config(WindowCloseAnimationType::Shrink)
            },
            Duration::from_secs(1),
            1.0,
        );
        let early = timeline.visual_at(Duration::from_millis(1050));
        assert!((early.shader_progress - 0.25).abs() < 1e-9);
        assert!(
            early.progress < 0.1,
            "ease-in-out stays near zero at 25% time"
        );
        assert_eq!(early.scale, 1.0 - early.progress);
    }

    #[test]
    fn sinking_goes_down_and_fades_and_folding_follows_its_curve() {
        let bounds = Rectangle::new((500, 300).into(), (800, 600).into());
        let start = Duration::from_secs(1);
        let sink = CloseTimeline::new(config(WindowCloseAnimationType::Sink), start, 1.0);
        assert!(!sink.shader_pixels());
        assert_eq!(sink.visual_at(start).destination(bounds), bounds);
        let end = sink.visual_at(Duration::from_millis(1200));
        let below = end.destination(bounds);
        assert!(below.size.w < 800 && below.loc.y > 312, "{below:?}");
        assert_eq!(end.alpha, 0.0);

        let fold = CloseTimeline::new(config(WindowCloseAnimationType::Fold), start, 1.0);
        assert!(fold.shader_pixels());
        let early = fold.visual_at(Duration::from_millis(1050));
        assert_eq!(early.shader_progress, early.progress);
    }
}
