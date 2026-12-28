//! The sign for windows that wait behind the tiles: where it is, and how it opens
//! to say which one comes back next.
//!
//! This is only what is shown. `session::tiling::behind` decides what it says and
//! what a click does, and brings it up to date before every frame.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::Duration;

use halley_config::{AnimationMotion, Pins, ScreenCorner};
use halley_core::field::WindowId;
use smithay::output::Output;
use smithay::utils::{Physical, Point, Rectangle, Size};

use super::pins::{self, GAP, Sign as PinSign};
use crate::animation::{MotionTimeline, RectGlide};

/// The windows behind the tiles of a monitor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Waiting {
    pub count: usize,
    /// The one that comes back next, and its title, short enough to show.
    pub next: WindowId,
    pub title: String,
    /// The key that gets it back, if there is one.
    pub key: Option<String>,
}

/// Where the sign of a monitor goes while it is closed, in its own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    rect: Rectangle<i32, Physical>,
    /// It opens to the left, from a corner on the right.
    leftwards: bool,
    /// The widest it may get.
    room: i32,
}

impl Place {
    /// In the corner of the sign for hidden pins, after it if there is one.
    pub(crate) fn beside(
        sign: Option<PinSign>,
        count: usize,
        pins: &Pins,
        text_size: u16,
        output: &Output,
        gap: i32,
    ) -> Self {
        let free = pins::free_part(output);
        let leftwards = matches!(
            pins.hidden_corner,
            ScreenCorner::TopRight | ScreenCorner::BottomRight
        );
        let taken = sign.map_or(0, |sign| sign.rect.size.w + gap);
        let mut rect = pins::place(count, pins, text_size, free).rect;
        rect.loc.x += if leftwards { -taken } else { taken };
        Self {
            rect,
            leftwards,
            room: (free.size.w - 2 * pins.hidden_margin - taken).max(rect.size.w),
        }
    }

    fn opened(self, text: i32) -> Rectangle<i32, Physical> {
        let mut rect = self.rect;
        let width = (rect.size.w + text + 2 * GAP).min(self.room);
        if self.leftwards {
            rect.loc.x -= width - rect.size.w;
        }
        rect.size.w = width;
        rect
    }
}

/// How it opens and moves.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Manner {
    /// How long the mouse rests on it first.
    pub delay: Duration,
    pub motion: AnimationMotion,
}

#[derive(Debug)]
struct Sign {
    waiting: Waiting,
    place: Place,
    rect: RectGlide,
    /// How wide it is once it stops moving.
    width: i32,
    strength: MotionTimeline,
    leaving: bool,
    /// Since when the mouse is on it.
    under: Option<Duration>,
    /// Which only drawing the text can tell.
    text_width: Cell<i32>,
}

impl Sign {
    fn fade(&mut self, leaving: bool, motion: AnimationMotion, now: Duration) {
        if self.leaving != leaving {
            self.leaving = leaving;
            let from = self.strength.value_at(now);
            let to = if leaving { 0.0 } else { 1.0 };
            self.strength = MotionTimeline::between(motion, now, from, to, 0.0);
        }
    }

    fn moving(&self, now: Duration) -> bool {
        !self.rect.finished(now) || !self.strength.is_finished_at(now)
    }
}

/// The sign as it is drawn.
pub(crate) struct Picture<'a> {
    pub waiting: &'a Waiting,
    pub rect: Rectangle<i32, Physical>,
    /// The part with the picture and the count, which stays put as it opens.
    pub fixed: Rectangle<i32, Physical>,
    /// Where the text may show, and what it reports its width to.
    pub text: Rectangle<i32, Physical>,
    pub text_width: &'a Cell<i32>,
    pub alpha: f32,
}

/// The sign of every monitor that has one.
#[derive(Debug, Default)]
pub(crate) struct BehindState {
    signs: HashMap<String, Sign>,
}

impl BehindState {
    pub(crate) fn clear(&mut self, output: &str) {
        self.signs.remove(output);
    }

    /// Bring the sign of a monitor up to date. Returns whether another frame is
    /// needed soon.
    pub(crate) fn arrange(
        &mut self,
        output: &str,
        shown: Option<(Waiting, Place)>,
        pointer: Option<Point<f64, Physical>>,
        manner: Manner,
        now: Duration,
    ) -> bool {
        let Manner { delay, motion } = manner;
        let Some((waiting, place)) = shown else {
            let Some(sign) = self.signs.get_mut(output) else {
                return false;
            };
            sign.fade(true, motion, now);
            let gone = !sign.moving(now);
            if gone {
                self.signs.remove(output);
            }
            return !gone;
        };
        let sign = self
            .signs
            .entry(output.to_string())
            .or_insert_with(|| Sign {
                waiting: waiting.clone(),
                place,
                rect: RectGlide::resting(place.rect),
                width: place.rect.size.w,
                strength: MotionTimeline::new(motion, now),
                leaving: false,
                under: None,
                text_width: Cell::new(0),
            });
        sign.fade(false, motion, now);
        sign.waiting = waiting;
        sign.place = place;
        let on_it = pointer.is_some_and(|at| sign.rect.rect_at(now).to_f64().contains(at));
        sign.under = on_it.then(|| sign.under.unwrap_or(now));
        let rested = sign
            .under
            .is_some_and(|since| now.saturating_sub(since) >= delay);
        let text = sign.text_width.get();
        let rect = if rested && text > 0 {
            place.opened(text)
        } else {
            place.rect
        };
        sign.width = rect.size.w;
        sign.rect.go_to(rect, motion, now);
        (on_it && !rested) || sign.moving(now)
    }

    /// How much of the row in the corner a sign takes, for what stands beside it.
    pub(crate) fn width(&self, output: &str) -> Option<i32> {
        let sign = self.signs.get(output).filter(|sign| !sign.leaving)?;
        Some(sign.width)
    }

    pub(crate) fn is_at(&self, output: &str, at: Point<f64, Physical>, now: Duration) -> bool {
        self.signs
            .get(output)
            .is_some_and(|sign| !sign.leaving && sign.rect.rect_at(now).to_f64().contains(at))
    }

    /// Whether the mouse was on the sign when the last frame was made.
    pub(crate) fn under(&self, output: &str) -> bool {
        self.signs
            .get(output)
            .is_some_and(|sign| sign.under.is_some())
    }

    pub(crate) fn picture(&self, output: &str, now: Duration) -> Option<Picture<'_>> {
        let sign = self.signs.get(output)?;
        let rect = sign.rect.rect_at(now);
        let width = sign.place.rect.size.w.min(rect.size.w);
        let left = if sign.place.leftwards {
            rect.size.w - width
        } else {
            0
        };
        let fixed = Rectangle::new(
            rect.loc + Point::from((left, 0)),
            Size::from((width, rect.size.h)),
        );
        // Clear of the count on one side and the rounded end on the other.
        let free = (rect.size.w - width - GAP).max(0);
        let start = if sign.place.leftwards {
            rect.loc.x + GAP
        } else {
            fixed.loc.x + width
        };
        Some(Picture {
            waiting: &sign.waiting,
            rect,
            fixed,
            text: Rectangle::new((start, rect.loc.y).into(), (free, rect.size.h).into()),
            text_width: &sign.text_width,
            alpha: sign.strength.value_at(now).clamp(0.0, 1.0) as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::AnimationCurve;

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    const MANNER: Manner = Manner {
        delay: Duration::from_millis(400),
        motion: AnimationMotion::easing(100, AnimationCurve::Linear),
    };

    fn place(leftwards: bool) -> Place {
        Place {
            rect: Rectangle::new((100, 900).into(), (50, 30).into()),
            leftwards,
            room: 1000,
        }
    }

    fn waiting(count: usize) -> Waiting {
        Waiting {
            count,
            next: WindowId::new(1),
            title: "mail".into(),
            key: None,
        }
    }

    #[test]
    fn it_opens_after_a_rest_and_its_count_stays_put() {
        for leftwards in [false, true] {
            let mut state = BehindState::default();
            let mouse = Some(Point::from((120.0, 910.0)));
            let mut show = |pointer, ms| {
                let shown = Some((waiting(2), place(leftwards)));
                let busy = state.arrange("one", shown, pointer, MANNER, at(ms));
                let picture = state.picture("one", at(ms)).unwrap();
                picture.text_width.set(80);
                (busy, picture.rect, picture.fixed)
            };
            let closed = place(leftwards).rect;
            assert!(show(None, 0).0, "it fades in");
            assert_eq!(show(None, 100), (false, closed, closed));
            assert_eq!(show(mouse, 1000), (true, closed, closed));
            show(mouse, 1400);
            let (busy, rect, fixed) = show(mouse, 1500);
            assert!(!busy);
            assert_eq!(rect.size.w, 50 + 80 + 2 * GAP);
            assert_eq!(fixed, closed);
            show(None, 1600);
            assert_eq!(show(None, 1700), (false, closed, closed));
        }
    }

    #[test]
    fn it_fades_away_with_the_last_window() {
        let mut state = BehindState::default();
        state.arrange("one", Some((waiting(1), place(false))), None, MANNER, at(0));
        assert_eq!(state.width("one"), Some(50));
        assert_eq!(state.width("two"), None);
        let inside = Point::from((120.0, 910.0));
        assert!(state.is_at("one", inside, at(100)));
        assert!(state.arrange("one", None, None, MANNER, at(200)));
        assert!(!state.is_at("one", inside, at(200)));
        assert_eq!(state.width("one"), None);
        assert!(!state.arrange("one", None, None, MANNER, at(300)));
        assert!(state.picture("one", at(300)).is_none());
    }
}
