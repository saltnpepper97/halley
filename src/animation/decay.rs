//! How a window looks as it decays into an icon card and comes back.
//!
//! Purely visual: nothing here changes a window's size, place or order. Every
//! change starts from what is on screen at that moment, so an animation can be
//! interrupted at any point without a jump.

use smithay::utils::Logical;

use super::*;

/// Parts of the settling animation, as fractions of its duration.
const BACKDROP_IN: (f64, f64) = (0.0, 0.24);
const CONTENT_OUT: (f64, f64) = (0.24, 0.86);
const ICON_IN: (f64, f64) = (0.51, 0.96);
/// Parts of the return, as fractions of the duration without a bounce.
const CONTENT_BACK: f64 = 160.0 / 205.0;
const ICON_AWAY: f64 = 115.0 / 205.0;

const SETTLE_SCALE: CubicBezier = CubicBezier(0.435, 0.0, 0.285, 1.0);
const SETTLE_FADE: CubicBezier = CubicBezier(0.4, 0.0, 0.28, 1.0);
const RETURN_SCALE: CubicBezier = CubicBezier(0.17, 0.72, 0.24, 1.0);
const RETURN_FADE: CubicBezier = CubicBezier(0.15, 0.45, 0.24, 1.0);
const BOUNCE_OUT: CubicBezier = CubicBezier(0.22, 0.63, 0.35, 1.0);
const BOUNCE_SETTLE: CubicBezier = CubicBezier(0.35, 0.0, 0.46, 1.0);
/// When the bounce is at its largest, and how large that is for each unit of
/// scale the window regains.
const BOUNCE_PEAK: f64 = 0.665;
const BOUNCE_AMOUNT: f64 = 0.028;

/// An easing curve from (0, 0) to (1, 1) with two control points, as in CSS.
#[derive(Clone, Copy, Debug)]
struct CubicBezier(f64, f64, f64, f64);

impl CubicBezier {
    fn ease(self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let axis = |a: f64, b: f64, t: f64| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // x always grows with t, so halving the range always closes in on it.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if axis(self.0, self.2, middle) < x {
                low = middle;
            } else {
                high = middle;
            }
        }
        axis(self.1, self.3, (low + high) / 2.0)
    }
}

fn mix(from: f64, to: f64, amount: f64) -> f64 {
    from + (to - from) * amount
}

/// How far `progress` is through a part of the whole.
fn part(progress: f64, (start, end): (f64, f64)) -> f64 {
    ((progress - start) / (end - start)).clamp(0.0, 1.0)
}

/// How a window looks at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecayVisual {
    pub scale: f64,
    /// Opacity of the window's own contents and title bar.
    pub content: f64,
    /// Opacity of the card behind the contents.
    pub backdrop: f64,
    pub icon: f64,
}

impl Default for DecayVisual {
    fn default() -> Self {
        Self {
            scale: 1.0,
            content: 1.0,
            backdrop: 0.0,
            icon: 0.0,
        }
    }
}

/// Where a window settles while another one is being used.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DecayTarget {
    /// The focused window, slightly enlarged.
    Focused { scale: f64 },
    /// An icon card.
    Card { scale: f64 },
}

/// How long windows take to come back.
#[derive(Clone, Copy, Debug)]
pub struct DecayReturn {
    pub duration: Duration,
    /// Set when windows overshoot slightly before they come to rest.
    pub bounce: Option<Duration>,
}

#[derive(Clone, Copy, Debug)]
enum Motion {
    Settle {
        to: DecayVisual,
        duration: Duration,
    },
    Return {
        duration: Duration,
        bounce: Option<Duration>,
    },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct DecayTimeline {
    started: Duration,
    from: DecayVisual,
    motion: Motion,
    /// From the middle of the contents to the point the window changes size
    /// around, at 100%.
    pivot: Point<f64, Logical>,
}

impl DecayTimeline {
    fn settle(from: DecayVisual, target: DecayTarget, now: Duration, duration: Duration) -> Self {
        let to = match target {
            DecayTarget::Focused { scale } => DecayVisual {
                scale,
                ..DecayVisual::default()
            },
            DecayTarget::Card { scale } => DecayVisual {
                scale,
                content: 0.0,
                backdrop: 1.0,
                icon: 1.0,
            },
        };
        Self {
            started: now,
            from,
            motion: Motion::Settle { to, duration },
            pivot: Point::default(),
        }
    }

    fn give_back(from: DecayVisual, now: Duration, back: DecayReturn) -> Self {
        Self {
            started: now,
            from,
            motion: Motion::Return {
                duration: back.duration,
                // Only a window that grows back can overshoot.
                bounce: back.bounce.filter(|_| from.scale < 1.0),
            },
            pivot: Point::default(),
        }
    }

    fn progress(self, now: Duration, duration: Duration) -> f64 {
        if duration.is_zero() {
            return 1.0;
        }
        (now.saturating_sub(self.started).as_secs_f64() / duration.as_secs_f64()).min(1.0)
    }

    pub(super) fn visual(self, now: Duration) -> DecayVisual {
        let from = self.from;
        match self.motion {
            Motion::Settle { to, duration } => {
                let progress = self.progress(now, duration);
                let fade = |window| SETTLE_FADE.ease(part(progress, window));
                DecayVisual {
                    scale: mix(from.scale, to.scale, SETTLE_SCALE.ease(progress)),
                    content: mix(from.content, to.content, fade(CONTENT_OUT)),
                    backdrop: mix(from.backdrop, to.backdrop, fade(BACKDROP_IN)),
                    icon: mix(from.icon, to.icon, fade(ICON_IN)),
                }
            }
            Motion::Return { duration, bounce } => {
                let progress = self.progress(now, duration);
                let fade = |window| RETURN_FADE.ease(part(progress, window));
                let scale = match bounce {
                    None => mix(from.scale, 1.0, RETURN_SCALE.ease(progress)),
                    Some(duration) => {
                        let progress = self.progress(now, duration);
                        let peak = 1.0 + (1.0 - from.scale) * BOUNCE_AMOUNT;
                        if progress < BOUNCE_PEAK {
                            let rise = BOUNCE_OUT.ease(progress / BOUNCE_PEAK);
                            mix(from.scale, peak, rise)
                        } else {
                            let fall = BOUNCE_SETTLE.ease(part(progress, (BOUNCE_PEAK, 1.0)));
                            mix(peak, 1.0, fall)
                        }
                    }
                };
                DecayVisual {
                    scale,
                    content: mix(from.content, 1.0, fade((0.0, CONTENT_BACK))),
                    // The card stays until the contents cover it again.
                    backdrop: mix(from.backdrop, 0.0, fade((CONTENT_BACK, 1.0))),
                    icon: mix(from.icon, 0.0, fade((0.0, ICON_AWAY))),
                }
            }
        }
    }

    fn duration(self) -> Duration {
        match self.motion {
            Motion::Settle { duration, .. } => duration,
            Motion::Return { duration, bounce } => duration.max(bounce.unwrap_or_default()),
        }
    }

    fn moving(self, now: Duration) -> bool {
        now.saturating_sub(self.started) < self.duration()
    }

    /// Back to normal, with nothing left to show.
    pub(super) fn finished(self, now: Duration) -> bool {
        matches!(self.motion, Motion::Return { .. }) && !self.moving(now)
    }
}

/// Scale a window's contents about a point `pivot` away from their middle, in
/// the same pixels as `rect`.
pub(crate) fn scale_about(
    rect: Rectangle<i32, Physical>,
    pivot: Point<f64, Physical>,
    scale: f64,
) -> Rectangle<i32, Physical> {
    if scale == 1.0 {
        return rect;
    }
    let mut scaled = VisualRect::scaled(rect, scale);
    scaled.x -= pivot.x * (scale - 1.0);
    scaled.y -= pivot.y * (scale - 1.0);
    scaled.round()
}

impl WindowAnimations {
    /// Let a window settle, starting from how it looks now.
    pub fn decay(
        &mut self,
        surface: WlSurface,
        target: DecayTarget,
        pivot: Point<f64, Logical>,
        now: Duration,
        duration: Duration,
    ) {
        let duration = self.decay_duration(duration);
        let from = self.decay_visual(&surface, now);
        let mut timeline = DecayTimeline::settle(from, target, now, duration);
        timeline.pivot = pivot;
        self.decaying.insert(surface, timeline);
    }

    /// Bring every window back, each starting from how it looks now.
    pub fn restore_decayed(&mut self, now: Duration, back: DecayReturn) {
        let back = DecayReturn {
            duration: self.decay_duration(back.duration),
            bounce: back
                .bounce
                .filter(|_| self.config.enabled && !back.duration.is_zero()),
        };
        for timeline in self.decaying.values_mut() {
            // One that is already on its way back keeps going.
            if matches!(timeline.motion, Motion::Settle { .. }) {
                let pivot = timeline.pivot;
                *timeline = DecayTimeline::give_back(timeline.visual(now), now, back);
                timeline.pivot = pivot;
            }
        }
    }

    fn decay_duration(&self, duration: Duration) -> Duration {
        if self.config.enabled {
            duration
        } else {
            Duration::ZERO
        }
    }

    pub fn decay_visual(&self, surface: &WlSurface, now: Duration) -> DecayVisual {
        self.decaying
            .get(surface)
            .map(|timeline| timeline.visual(now))
            .unwrap_or_default()
    }

    pub(crate) fn decay_pivot(&self, surface: &WlSurface) -> Point<f64, Logical> {
        self.decaying
            .get(surface)
            .map_or_else(Point::default, |timeline| timeline.pivot)
    }

    pub fn is_decay_moving(&self, surface: &WlSurface, now: Duration) -> bool {
        self.decaying
            .get(surface)
            .is_some_and(|timeline| timeline.moving(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SETTLE: Duration = Duration::from_millis(1500);
    const BACK: DecayReturn = DecayReturn {
        duration: Duration::from_millis(205),
        bounce: None,
    };
    const BOUNCY: DecayReturn = DecayReturn {
        duration: Duration::from_millis(205),
        bounce: Some(Duration::from_millis(264)),
    };

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn card() -> DecayTimeline {
        DecayTimeline::settle(
            DecayVisual::default(),
            DecayTarget::Card { scale: 0.62 },
            Duration::ZERO,
            SETTLE,
        )
    }

    fn close(a: DecayVisual, b: DecayVisual) -> bool {
        [
            (a.scale, b.scale),
            (a.content, b.content),
            (a.backdrop, b.backdrop),
            (a.icon, b.icon),
        ]
        .iter()
        .all(|(a, b)| (a - b).abs() < 1e-6)
    }

    #[test]
    fn curves_match_known_values() {
        let ease = CubicBezier(0.25, 0.1, 0.25, 1.0);
        assert!((ease.ease(0.5) - 0.802_403).abs() < 1e-4);
        let straight = CubicBezier(0.3, 0.3, 0.7, 0.7);
        assert!((straight.ease(0.37) - 0.37).abs() < 1e-6);
        assert_eq!((ease.ease(0.0), ease.ease(1.0)), (0.0, 1.0));
    }

    #[test]
    fn settling_shrinks_first_then_fades_into_the_icon() {
        let timeline = card();
        assert!(close(
            timeline.visual(Duration::ZERO),
            DecayVisual::default()
        ));
        let early = timeline.visual(ms(350));
        assert!(early.scale < 1.0);
        assert_eq!((early.content, early.icon), (1.0, 0.0));
        let late = timeline.visual(ms(1300));
        assert_eq!(late.content, 0.0);
        assert!(late.icon > 0.9 && late.icon < 1.0);
        let settled = DecayVisual {
            scale: 0.62,
            content: 0.0,
            backdrop: 1.0,
            icon: 1.0,
        };
        assert!(close(timeline.visual(SETTLE), settled));
        assert!(close(timeline.visual(ms(60_000)), settled));
        assert!(!timeline.moving(SETTLE));
        assert!(
            !timeline.finished(ms(60_000)),
            "a card stays until restored"
        );
    }

    /// Contents never fade over a hole: the card is whole before they start.
    #[test]
    fn the_card_covers_whatever_the_contents_uncover() {
        let settling = card();
        for at in 0..=1500 {
            let visual = settling.visual(ms(at));
            assert!(visual.content == 1.0 || visual.backdrop == 1.0, "{at} ms");
        }
        let returning = DecayTimeline::give_back(settling.visual(SETTLE), ms(1500), BOUNCY);
        for at in 1500..=1800 {
            let visual = returning.visual(ms(at));
            assert!(
                visual.content > 0.999 || visual.backdrop > 0.999,
                "{at} ms: {visual:?}"
            );
        }
    }

    #[test]
    fn interrupting_never_jumps() {
        for back in [BACK, BOUNCY] {
            for at in (0..=1500).step_by(50) {
                let settling = card();
                let shown = settling.visual(ms(at));
                let returning = DecayTimeline::give_back(shown, ms(at), back);
                assert!(close(returning.visual(ms(at)), shown), "{at} ms");
                // And back again, part of the way home.
                let shown = returning.visual(ms(at + 70));
                let again = DecayTimeline::settle(
                    shown,
                    DecayTarget::Card { scale: 0.62 },
                    ms(at + 70),
                    SETTLE,
                );
                assert!(close(again.visual(ms(at + 70)), shown), "{at} ms");
            }
        }
    }

    #[test]
    fn a_bounce_overshoots_exactly_once() {
        let from = card().visual(SETTLE);
        let returning = DecayTimeline::give_back(from, Duration::ZERO, BOUNCY);
        let scales = (0..=264)
            .map(|at| returning.visual(ms(at)).scale)
            .collect::<Vec<_>>();
        let peak = scales.iter().copied().fold(0.0, f64::max);
        assert!((peak - (1.0 + 0.38 * 0.028)).abs() < 1e-4);
        let turns = scales
            .windows(3)
            .filter(|s| (s[1] - s[0]) * (s[2] - s[1]) < 0.0)
            .count();
        assert_eq!(turns, 1);
        assert!(close(returning.visual(ms(264)), DecayVisual::default()));
        assert!(returning.finished(ms(264)));
    }

    #[test]
    fn without_a_bounce_scale_never_passes_normal() {
        let from = card().visual(SETTLE);
        let returning = DecayTimeline::give_back(from, Duration::ZERO, BACK);
        assert!((0..=205).all(|at| returning.visual(ms(at)).scale <= 1.0));
        assert!(returning.finished(ms(205)));
    }

    #[test]
    fn the_focused_window_grows_and_returns_without_a_bounce() {
        let growing = DecayTimeline::settle(
            DecayVisual::default(),
            DecayTarget::Focused { scale: 1.03 },
            Duration::ZERO,
            SETTLE,
        );
        let shown = growing.visual(SETTLE);
        assert_eq!((shown.scale, shown.content, shown.icon), (1.03, 1.0, 0.0));
        let returning = DecayTimeline::give_back(shown, SETTLE, BOUNCY);
        assert!((0..=264).all(|at| returning.visual(SETTLE + ms(at)).scale >= 1.0));
        assert!(returning.finished(SETTLE + ms(205)));
    }

    #[test]
    fn a_frame_shrinks_about_its_own_centre() {
        // Contents 400x300 under a 40 px title bar: the frame spans y 60..400.
        let contents = Rectangle::new((100, 100).into(), (400, 300).into());
        let half = scale_about(contents, (0.0, -20.0).into(), 0.5);
        assert_eq!(half, Rectangle::new((200, 165).into(), (200, 150).into()));
        // With its title bar at 20 px, the frame spans y 145..315, still
        // centred on 230.
        assert_eq!((half.loc.y - 20 + half.loc.y + half.size.h) / 2, 230);
        assert_eq!(scale_about(contents, (0.0, -20.0).into(), 1.0), contents);
    }

    #[test]
    fn joined_windows_shrink_toward_each_other() {
        let left = Rectangle::new((0, 0).into(), (100, 100).into());
        let right = Rectangle::new((120, 0).into(), (100, 100).into());
        let left = scale_about(left, (60.0, 0.0).into(), 0.5);
        let right = scale_about(right, (-60.0, 0.0).into(), 0.5);
        assert_eq!(left, Rectangle::new((55, 25).into(), (50, 50).into()));
        // The space between them shrinks along with them.
        assert_eq!(right.loc.x, 55 + 50 + 10);
    }
}
