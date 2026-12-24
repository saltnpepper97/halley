//! Windows fading away and back: pinned ones to the nearest edge of their
//! monitor, and others on the spot as they go behind the tiles.

use super::*;

/// How a window goes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    pub motion: AnimationMotion,
    /// How far from its place it is when it is gone.
    pub away: Point<f64, Physical>,
    /// Its size when it is gone.
    pub scale: f64,
    /// Whether it counts in the sign that pins are hidden: only for a pin that
    /// the user hid or showed, rather than a fullscreen window.
    pub counts: bool,
}

/// One window on its way. It goes on from wherever it is when it turns round.
#[derive(Clone, Copy, Debug)]
pub(super) struct Fade {
    motion: MotionTimeline,
    from: f64,
    to: f64,
    away: Point<f64, Physical>,
    scale: f64,
    counts: bool,
}

impl Fade {
    fn shown(&self, now: Duration) -> f64 {
        self.from + (self.to - self.from) * self.motion.value_at(now)
    }

    fn leaving(&self) -> bool {
        self.to == 0.0
    }
}

impl WindowAnimations {
    /// Let a window fade away, or come back.
    pub(crate) fn fade(&mut self, surface: WlSurface, now: Duration, leaves: bool, way: Way) {
        let (from, away) = self.fading.get(&surface).map_or_else(
            || (if leaves { 1.0 } else { 0.0 }, way.away),
            |fade| (fade.shown(now), fade.away),
        );
        let motion = motion(way.motion, self.config.enabled);
        self.fading.insert(
            surface,
            Fade {
                motion: MotionTimeline::new(motion, now),
                from,
                to: if leaves { 0.0 } else { 1.0 },
                away,
                scale: way.scale,
                counts: way.counts,
            },
        );
    }

    /// Drop the fades that are over. Returns whether any goes on.
    pub(crate) fn end_fades(&mut self, now: Duration) -> bool {
        self.fading
            .retain(|_, fade| !fade.motion.is_finished_at(now));
        !self.fading.is_empty()
    }

    /// Drop those on their way out at once.
    pub(crate) fn cut_leaving(&mut self) {
        self.fading.retain(|_, fade| !fade.leaving());
    }

    /// Whether a hidden window is still to be seen going.
    pub(crate) fn is_leaving(&self, surface: &WlSurface) -> bool {
        self.fading.get(surface).is_some_and(Fade::leaving)
    }

    /// How strongly a window shows, from 0 to 1, how far it is from its place,
    /// and its size there.
    pub(crate) fn fade_visual(
        &self,
        surface: &WlSurface,
        now: Duration,
    ) -> Option<(f32, Point<i32, Physical>, f64)> {
        let fade = self.fading.get(surface)?;
        let shown = fade.shown(now);
        let gone = 1.0 - shown;
        Some((
            shown.clamp(0.0, 1.0) as f32,
            (
                (fade.away.x * gone).round() as i32,
                (fade.away.y * gone).round() as i32,
            )
                .into(),
            1.0 - (1.0 - fade.scale) * gone,
        ))
    }

    /// How strongly a window counts for the sign that pins are hidden.
    pub(crate) fn sign_strength(&self, surface: &WlSurface, hidden: bool, now: Duration) -> f32 {
        match self.fading.get(surface) {
            Some(fade) if hidden || fade.counts => (1.0 - fade.shown(now)).clamp(0.0, 1.0) as f32,
            _ if hidden => 1.0,
            _ => 0.0,
        }
    }
}

/// The way to the nearest edge of a monitor, `distance` long.
pub(crate) fn way_out(
    rect: Rectangle<i32, Physical>,
    monitor: smithay::utils::Size<i32, Physical>,
    distance: i32,
) -> Point<f64, Physical> {
    let far = f64::from(distance);
    [
        (rect.loc.x, (-far, 0.0)),
        (monitor.w - rect.loc.x - rect.size.w, (far, 0.0)),
        (rect.loc.y, (0.0, -far)),
        (monitor.h - rect.loc.y - rect.size.h, (0.0, far)),
    ]
    .into_iter()
    .min_by_key(|(room, _)| *room)
    .map_or((0.0, 0.0), |(_, way)| way)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fade(from: f64, to: f64, now: u64) -> Fade {
        Fade {
            motion: MotionTimeline::new(
                halley_config::Animations::default().pins.motion,
                Duration::from_millis(now),
            ),
            from,
            to,
            away: (-60.0, 0.0).into(),
            scale: 1.0,
            counts: true,
        }
    }

    #[test]
    fn a_fade_that_turns_round_goes_on_from_where_it_is() {
        let leaving = fade(1.0, 0.0, 0);
        assert!(leaving.leaving());
        assert_eq!(leaving.shown(Duration::ZERO), 1.0);
        let turn = Duration::from_millis(60);
        let half = leaving.shown(turn);
        assert!(half > 0.0 && half < 1.0);
        let back = fade(half, 1.0, 60);
        assert_eq!(back.shown(turn), half);
        assert_eq!(back.shown(Duration::from_secs(5)), 1.0);
        assert!(back.motion.is_finished_at(Duration::from_secs(5)));
    }

    #[test]
    fn pins_leave_by_the_nearest_edge() {
        let way = |x, y| {
            let rect = Rectangle::new((x, y).into(), (400, 300).into());
            let way = way_out(rect, (1920, 1080).into(), 60);
            (way.x, way.y)
        };
        assert_eq!(way(20, 300), (-60.0, 0.0));
        assert_eq!(way(1500, 300), (60.0, 0.0));
        assert_eq!(way(700, 10), (0.0, -60.0));
        assert_eq!(way(700, 770), (0.0, 60.0));
    }
}
