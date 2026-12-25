//! The icons for windows out of sight that ask for attention: where each one is
//! and how it moves.
//!
//! This is only what is shown. `session::attention` decides which windows are
//! in it and what a click does, and brings it up to date before every frame.

use std::cell::Cell;
use std::collections::HashMap;
use std::time::Duration;

use halley_config::{AnimationMotion, Attention, Pins, ScreenCorner};
use halley_core::field::WindowId;
use smithay::output::Output;
use smithay::utils::{Physical, Point, Rectangle};

use super::pins::{self, DIGIT, GAP, PADDING, Sign as PinSign};
use crate::animation::{MotionTimeline, RectGlide};

/// A window that asks for attention.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Call {
    pub id: WindowId,
    pub app: Option<String>,
    /// Already short enough to show.
    pub title: String,
}

/// Where the icons of a monitor go, in its own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    /// The corner of the first one that never moves.
    pub start: Point<i32, Physical>,
    pub height: i32,
    /// They follow each other to the left, from a corner on the right.
    pub leftwards: bool,
    /// How far they may reach.
    pub room: i32,
    pub text_size: u16,
}

impl Place {
    /// In the corner of the sign for hidden pins, after it if there is one.
    pub(crate) fn beside(
        sign: Option<PinSign>,
        pins: &Pins,
        text_size: u16,
        output: &Output,
        gap: i32,
    ) -> Self {
        let (corner, free) = pins::empty_place(pins, text_size, output);
        let leftwards = matches!(
            pins.hidden_corner,
            ScreenCorner::TopRight | ScreenCorner::BottomRight
        );
        let taken = sign.map_or(0, |sign| sign.rect.size.w + gap);
        let left = if leftwards {
            corner.loc.x + corner.size.w - taken
        } else {
            corner.loc.x + taken
        };
        Self {
            start: (left, corner.loc.y).into(),
            height: corner.size.h,
            leftwards,
            room: free.size.w - 2 * pins.hidden_margin - taken,
            text_size,
        }
    }
}

/// What the icons of a monitor are laid out from.
pub(crate) struct Arrangement<'a> {
    pub calls: Vec<Call>,
    pub place: Place,
    /// The mouse, while the icons may use it.
    pub pointer: Option<Point<f64, Physical>>,
    pub config: &'a Attention,
    pub animate: bool,
    pub now: Duration,
}

#[derive(Debug)]
struct Sign {
    call: Call,
    rect: RectGlide,
    strength: MotionTimeline,
    leaving: bool,
    /// How wide its title is, which only drawing it can tell.
    title_width: Cell<i32>,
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

/// An icon as it is drawn.
pub(crate) struct Picture<'a> {
    pub call: &'a Call,
    pub rect: Rectangle<i32, Physical>,
    pub icon: Rectangle<i32, Physical>,
    /// Where the title starts, and what it reports its width to.
    pub title_left: i32,
    pub title_width: &'a Cell<i32>,
    pub alpha: f32,
}

#[derive(Debug, Default)]
struct Row {
    signs: Vec<Sign>,
    /// How many more there are, and where that is said.
    more: Option<(usize, RectGlide)>,
    /// The icon the mouse is on, and since when.
    under: Option<(WindowId, Duration)>,
    leftwards: bool,
}

#[derive(Debug, Default)]
pub(crate) struct AttentionState {
    rows: HashMap<String, Row>,
    /// Who asked first.
    order: Vec<WindowId>,
}

impl AttentionState {
    /// Sort windows by who asked first. It forgets those that no longer ask.
    pub(crate) fn in_order(&mut self, calls: &mut [Call], asking: &[WindowId]) {
        self.order.retain(|id| asking.contains(id));
        for id in asking {
            if !self.order.contains(id) {
                self.order.push(*id);
            }
        }
        calls.sort_by_key(|call| self.order.iter().position(|id| *id == call.id));
    }

    pub(crate) fn is_empty(&self, output: &str) -> bool {
        !self.rows.contains_key(output)
    }

    /// Take the icons of a monitor away at once.
    pub(crate) fn clear(&mut self, output: &str) {
        self.rows.remove(output);
    }

    /// Bring the icons of a monitor up to date. Returns whether another frame is
    /// needed soon.
    pub(crate) fn arrange(&mut self, output: &str, arrangement: Arrangement<'_>) -> bool {
        let row = self.rows.entry(output.to_string()).or_default();
        let busy = row.arrange(arrangement);
        if row.signs.is_empty() {
            self.rows.remove(output);
        }
        busy
    }

    /// The window whose icon is at a place on a monitor.
    pub(crate) fn hit(
        &self,
        output: &str,
        at: Point<f64, Physical>,
        now: Duration,
    ) -> Option<WindowId> {
        self.rows.get(output)?.hit(at, now)
    }

    /// The window whose icon the mouse was on when the last frame was made.
    pub(crate) fn under(&self, output: &str) -> Option<WindowId> {
        self.rows.get(output)?.under.map(|(id, _)| id)
    }

    pub(crate) fn pictures(
        &self,
        output: &str,
        now: Duration,
    ) -> impl Iterator<Item = Picture<'_>> {
        self.rows.get(output).into_iter().flat_map(move |row| {
            row.signs.iter().map(move |sign| {
                let rect = sign.rect.rect_at(now);
                let side = rect.size.h - 2 * PADDING;
                let icon = if row.leftwards {
                    rect.loc.x + rect.size.w - PADDING - side
                } else {
                    rect.loc.x + PADDING
                };
                Picture {
                    call: &sign.call,
                    rect,
                    icon: Rectangle::new((icon, rect.loc.y + PADDING).into(), (side, side).into()),
                    title_left: if row.leftwards {
                        icon - GAP - sign.title_width.get()
                    } else {
                        icon + side + GAP
                    },
                    title_width: &sign.title_width,
                    alpha: sign.strength.value_at(now).clamp(0.0, 1.0) as f32,
                }
            })
        })
    }

    /// How many windows have no icon because there are too many, and where to
    /// say so.
    pub(crate) fn more(
        &self,
        output: &str,
        now: Duration,
    ) -> Option<(usize, Rectangle<i32, Physical>)> {
        let (count, rect) = self.rows.get(output)?.more.as_ref()?;
        Some((*count, rect.rect_at(now)))
    }
}

impl Row {
    fn hit(&self, at: Point<f64, Physical>, now: Duration) -> Option<WindowId> {
        self.signs
            .iter()
            .filter(|sign| !sign.leaving)
            .find(|sign| sign.rect.rect_at(now).to_f64().contains(at))
            .map(|sign| sign.call.id)
    }

    fn arrange(&mut self, arrangement: Arrangement<'_>) -> bool {
        let Arrangement {
            mut calls,
            place,
            pointer,
            config,
            animate,
            now,
        } = arrangement;
        let motion = crate::animation::motion(config.motion, animate);
        self.leftwards = place.leftwards;
        let most = config.max_icons as usize;
        let more = calls.len().saturating_sub(most);
        calls.truncate(most);

        self.signs
            .retain(|sign| !sign.leaving || !sign.strength.is_finished_at(now));
        for sign in &mut self.signs {
            let call = calls.iter().find(|call| call.id == sign.call.id);
            sign.fade(call.is_none(), motion, now);
            if let Some(call) = call {
                sign.call.clone_from(call);
            }
        }

        let under = pointer.and_then(|at| self.hit(at, now));
        self.under = under.map(|id| match self.under {
            Some((before, since)) if before == id => (id, since),
            _ => (id, now),
        });
        let delay = Duration::from_millis(config.hover_delay_ms.into());
        let rested = |since: Duration| now.saturating_sub(since) >= delay;
        let open = self.under.filter(|(_, since)| rested(*since));
        let waiting = self.under.is_some() && open.is_none();

        let mut reached = 0;
        let mut next = |width: i32| {
            let left = if place.leftwards {
                place.start.x - reached - width
            } else {
                place.start.x + reached
            };
            reached += width + config.gap;
            Rectangle::new((left, place.start.y).into(), (width, place.height).into())
        };
        for call in calls {
            let known = self.signs.iter().position(|sign| sign.call.id == call.id);
            let title = known.map_or(0, |index| self.signs[index].title_width.get());
            let width = if open.is_some_and(|(id, _)| id == call.id) && title > 0 {
                (place.height + title + 3 * GAP).min(place.room.max(place.height))
            } else {
                place.height
            };
            let rect = next(width);
            match known {
                Some(index) => self.signs[index].rect.go_to(rect, motion, now),
                None => self.signs.push(Sign {
                    call,
                    rect: RectGlide::resting(rect),
                    strength: MotionTimeline::new(motion, now),
                    leaving: false,
                    title_width: Cell::new(0),
                }),
            }
        }
        self.more = (more > 0).then(|| {
            let letters = 1 + more.to_string().len();
            let text = (letters as f32 * f32::from(place.text_size) * DIGIT).ceil() as i32;
            let rect = next(place.height.max(text + 2 * GAP));
            let mut glide = match self.more {
                Some((_, glide)) => glide,
                None => RectGlide::resting(rect),
            };
            glide.go_to(rect, motion, now);
            (more, glide)
        });
        waiting
            || self.signs.iter().any(|sign| sign.moving(now))
            || self
                .more
                .as_ref()
                .is_some_and(|(_, rect)| !rect.finished(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::AnimationCurve;

    const PLACE: Place = Place {
        start: Point::new(100, 900),
        height: 30,
        leftwards: false,
        room: 1000,
        text_size: 14,
    };

    fn at(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    fn calls(ids: &[u64]) -> Vec<Call> {
        let call = |id: &u64| Call {
            id: WindowId::new(*id),
            app: None,
            title: format!("window {id}"),
        };
        ids.iter().map(call).collect()
    }

    fn config() -> Attention {
        Attention {
            max_icons: 3,
            gap: 10,
            hover_delay_ms: 400,
            motion: AnimationMotion::easing(100, AnimationCurve::Linear),
            ..Attention::default()
        }
    }

    struct Corner {
        state: AttentionState,
        place: Place,
    }

    impl Corner {
        fn new(leftwards: bool) -> Self {
            Self {
                state: AttentionState::default(),
                place: Place { leftwards, ..PLACE },
            }
        }

        fn show(&mut self, ids: &[u64], mouse: Option<(i32, i32)>, now: u64) -> bool {
            let mouse = mouse.map(|at| Point::from(at).to_f64());
            self.state.arrange(
                "one",
                Arrangement {
                    calls: calls(ids),
                    place: self.place,
                    pointer: mouse,
                    config: &config(),
                    animate: true,
                    now: at(now),
                },
            )
        }

        /// The left edge and width of every icon.
        fn icons(&self, now: u64) -> Vec<(u64, i32, i32)> {
            self.state
                .pictures("one", at(now))
                .map(|sign| {
                    sign.title_width.set(80);
                    let rect = sign.rect;
                    (sign.call.id.as_u64(), rect.loc.x, rect.size.w)
                })
                .collect()
        }
    }

    #[test]
    fn icons_join_at_the_end_and_close_the_gap() {
        let mut corner = Corner::new(false);
        assert!(corner.show(&[7], None, 0), "it fades in");
        assert!(!corner.show(&[7], None, 100));
        corner.show(&[7, 3], None, 200);
        assert_eq!(corner.icons(300), [(7, 100, 30), (3, 140, 30)]);
        corner.show(&[3], None, 400);
        assert_eq!(corner.icons(450), [(7, 100, 30), (3, 120, 30)]);
        let gone = corner.state.pictures("one", at(450)).next().unwrap().alpha;
        assert!((0.4..0.6).contains(&gone), "{gone}");
        assert!(!corner.show(&[3], None, 500));
        assert_eq!(corner.icons(500), [(3, 100, 30)]);
        corner.show(&[], None, 600);
        corner.show(&[], None, 700);
        assert!(corner.state.is_empty("one"));
    }

    #[test]
    fn one_opens_only_after_the_mouse_rested_on_it() {
        let mut corner = Corner::new(false);
        corner.show(&[1, 2], None, 0);
        corner.icons(100);
        let first = Some((110, 910));
        assert!(corner.show(&[1, 2], first, 1000), "it is waiting");
        assert!(corner.show(&[1, 2], first, 1399));
        assert_eq!(corner.icons(1399)[0], (1, 100, 30));
        corner.show(&[1, 2], first, 1400);
        let open = 30 + 80 + 3 * GAP;
        assert_eq!(corner.icons(1500), [(1, 100, open), (2, 110 + open, 30)]);
        assert!(!corner.show(&[1, 2], first, 1500), "nothing left to do");
        // Moving on to the next one takes as long again.
        let second = Some((115 + open, 910));
        corner.show(&[1, 2], second, 1600);
        assert_eq!(corner.icons(1700), [(1, 100, 30), (2, 140, 30)]);
        corner.show(&[1, 2], None, 1800);
        assert!(!corner.show(&[1, 2], None, 1900));
    }

    #[test]
    fn from_the_right_they_grow_to_the_left_and_the_icon_stays() {
        let mut corner = Corner::new(true);
        corner.show(&[1, 2], None, 0);
        assert_eq!(corner.icons(100), [(1, 70, 30), (2, 30, 30)]);
        let icon = |corner: &Corner, now| {
            let sign = corner.state.pictures("one", at(now)).next().unwrap();
            sign.icon
        };
        let before = icon(&corner, 100);
        let first = Some((80, 910));
        corner.show(&[1, 2], first, 1000);
        corner.show(&[1, 2], first, 1400);
        assert!(corner.icons(1500)[0].2 > 30);
        assert_eq!(icon(&corner, 1500), before);
    }

    #[test]
    fn those_without_an_icon_are_counted() {
        let mut corner = Corner::new(false);
        corner.show(&[1, 2, 3, 4, 5], None, 0);
        assert_eq!(corner.icons(100).len(), 3);
        let (count, rect) = corner.state.more("one", at(100)).unwrap();
        assert_eq!((count, rect.loc.x), (2, 220));
        corner.show(&[2, 3, 4], None, 200);
        assert_eq!(corner.state.more("one", at(300)), None);
    }

    #[test]
    fn whoever_asked_first_stays_first() {
        let mut state = AttentionState::default();
        let ids = |ids: &[u64]| ids.iter().map(|id| WindowId::new(*id)).collect::<Vec<_>>();
        state.in_order(&mut [], &ids(&[9]));
        let mut both = calls(&[2, 9]);
        state.in_order(&mut both, &ids(&[2, 9]));
        assert_eq!(both, calls(&[9, 2]));
        // Asking again after it was seen puts it last.
        state.in_order(&mut [], &ids(&[2]));
        state.in_order(&mut both, &ids(&[9, 2]));
        assert_eq!(both, calls(&[2, 9]));
    }
}
