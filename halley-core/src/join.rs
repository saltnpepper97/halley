//! Two windows joined into one rectangle with a divider between them.
//!
//! A [`Join`] is the only record of where its two windows are: both frames are
//! worked out from it, so they cannot drift apart. Every change either gives a
//! rectangle both windows can fill or is refused and changes nothing.

use crate::field::WindowId;

/// A window's place with its titlebar and border, in Field pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// The sizes a window's frame can have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub min: (i32, i32),
    pub max: (i32, i32),
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            min: (1, 1),
            max: (i32::MAX, i32::MAX),
        }
    }
}

/// The direction the two windows follow each other in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Side by side.
    Horizontal,
    /// One above the other.
    Vertical,
}

impl Axis {
    pub fn turned(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }

    /// A size as (along the axis, across it), and back.
    fn oriented(self, (w, h): (i32, i32)) -> (i32, i32) {
        match self {
            Self::Horizontal => (w, h),
            Self::Vertical => (h, w),
        }
    }
}

/// The side of a window another one is joined to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    pub fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Horizontal,
            Self::Up | Self::Down => Axis::Vertical,
        }
    }

    fn is_first(self) -> bool {
        matches!(self, Self::Left | Self::Up)
    }
}

/// The edges a resize takes hold of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Edges {
    pub left: bool,
    pub right: bool,
    pub top: bool,
    pub bottom: bool,
}

/// The two windows cannot fill one rectangle at a size both accept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoesNotFit;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Join {
    /// The left or upper window, then the other.
    members: [WindowId; 2],
    axis: Axis,
    outer: Frame,
    /// The first window's length along the axis.
    split: i32,
    gap: i32,
}

impl Join {
    /// Join `partner` to one side of `anchor`, which stays where it is. Limits
    /// are the anchor's, then the partner's.
    pub fn attach(
        anchor: (WindowId, Frame),
        partner: (WindowId, Frame),
        side: Side,
        gap: i32,
        limits: [Limits; 2],
    ) -> Result<Self, DoesNotFit> {
        let axis = side.axis();
        let gap = gap.max(0);
        let (anchor_id, anchor) = anchor;
        let (partner_id, partner) = partner;
        let (anchor_along, anchor_across) = axis.oriented((anchor.w, anchor.h));
        let (partner_along, _) = axis.oriented((partner.w, partner.h));
        let across = fit(anchor_across, across_range(axis, limits))?;
        let anchor_along = fit(anchor_along, along_range(axis, limits[0]))?;
        let partner_along = fit(partner_along, along_range(axis, limits[1]))?;
        let (w, h) = axis.oriented((anchor_along + gap + partner_along, across));
        let mut outer = Frame {
            x: anchor.x,
            y: anchor.y,
            w,
            h,
        };
        let (members, split) = if side.is_first() {
            match axis {
                Axis::Horizontal => outer.x -= partner_along + gap,
                Axis::Vertical => outer.y -= partner_along + gap,
            }
            ([partner_id, anchor_id], partner_along)
        } else {
            ([anchor_id, partner_id], anchor_along)
        };
        Ok(Self {
            members,
            axis,
            outer,
            split,
            gap,
        })
    }

    pub fn members(&self) -> [WindowId; 2] {
        self.members
    }

    pub fn axis(&self) -> Axis {
        self.axis
    }

    pub fn outer(&self) -> Frame {
        self.outer
    }

    pub fn gap(&self) -> i32 {
        self.gap
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.members.contains(&id)
    }

    pub fn partner(&self, id: WindowId) -> Option<WindowId> {
        match self.members {
            [first, second] if first == id => Some(second),
            [first, second] if second == id => Some(first),
            _ => None,
        }
    }

    /// The side of `id` its partner is on.
    pub fn partner_side(&self, id: WindowId) -> Option<Side> {
        let first = self.members[0] == id;
        self.contains(id).then_some(match (self.axis, first) {
            (Axis::Horizontal, true) => Side::Right,
            (Axis::Horizontal, false) => Side::Left,
            (Axis::Vertical, true) => Side::Down,
            (Axis::Vertical, false) => Side::Up,
        })
    }

    /// Both windows' places, in the order of [`members`](Self::members).
    pub fn frames(&self) -> [Frame; 2] {
        let outer = self.outer;
        let (first, second) = (self.split, self.lengths()[1]);
        match self.axis {
            Axis::Horizontal => [
                Frame { w: first, ..outer },
                Frame {
                    x: outer.x + first + self.gap,
                    w: second,
                    ..outer
                },
            ],
            Axis::Vertical => [
                Frame { h: first, ..outer },
                Frame {
                    y: outer.y + first + self.gap,
                    h: second,
                    ..outer
                },
            ],
        }
    }

    pub fn frame(&self, id: WindowId) -> Option<Frame> {
        let index = self.members.iter().position(|member| *member == id)?;
        Some(self.frames()[index])
    }

    /// The strip between the two windows.
    pub fn divider(&self) -> Frame {
        let outer = self.outer;
        match self.axis {
            Axis::Horizontal => Frame {
                x: outer.x + self.split,
                w: self.gap,
                ..outer
            },
            Axis::Vertical => Frame {
                y: outer.y + self.split,
                h: self.gap,
                ..outer
            },
        }
    }

    pub fn moved_to(self, x: i32, y: i32) -> Self {
        Self {
            outer: Frame { x, y, ..self.outer },
            ..self
        }
    }

    /// Resize from one member's edges by a pointer or key travel. The edge
    /// between the two moves the divider and nothing else. Limits stop it.
    pub fn resized(
        self,
        id: WindowId,
        edges: Edges,
        (dx, dy): (i32, i32),
        limits: [Limits; 2],
    ) -> Self {
        let Some(side) = self.partner_side(id) else {
            return self;
        };
        let (before, after, cross_before, cross_after, along, across) = match self.axis {
            Axis::Horizontal => (edges.left, edges.right, edges.top, edges.bottom, dx, dy),
            Axis::Vertical => (edges.top, edges.bottom, edges.left, edges.right, dy, dx),
        };
        let first = !side.is_first();
        let (divider, before, after) = if first {
            (after, before, false)
        } else {
            (before, false, after)
        };
        let mut next = self;
        if divider {
            next = next.with_divider_moved(along, limits);
        } else {
            let [mut one, mut two] = self.lengths();
            let mut shift = 0;
            if before {
                one = held(one.saturating_sub(along), along_range(self.axis, limits[0]));
                shift = self.split - one;
            }
            if after {
                two = held(two.saturating_add(along), along_range(self.axis, limits[1]));
            }
            next.split = one;
            next.set_along(one + self.gap + two, shift);
        }
        let (_, length) = self.axis.oriented((self.outer.w, self.outer.h));
        let range = across_range(self.axis, limits);
        if cross_before {
            let new = held(length.saturating_sub(across), range);
            next.set_across(new, length - new);
        } else if cross_after {
            next.set_across(held(length.saturating_add(across), range), 0);
        }
        next
    }

    /// Move the divider, which leaves the outer rectangle alone.
    pub fn with_divider_moved(self, by: i32, limits: [Limits; 2]) -> Self {
        // Limits can only rule out every place for the divider when the join
        // is already smaller than its windows accept. It stays put then.
        self.with_split(self.split.saturating_add(by), limits)
            .unwrap_or(self)
    }

    pub fn equalized(self, limits: [Limits; 2]) -> Result<Self, DoesNotFit> {
        self.with_split(self.room() / 2, limits)
    }

    /// Exchange the two windows. Each keeps its size.
    pub fn swapped(self) -> Self {
        let [first, second] = self.members;
        Self {
            members: [second, first],
            split: self.lengths()[1],
            ..self
        }
    }

    /// Turn side by side into one above the other, or back, in the same
    /// rectangle and with the same shares.
    pub fn turned(self, limits: [Limits; 2]) -> Result<Self, DoesNotFit> {
        Self {
            axis: self.axis.turned(),
            ..self
        }
        .filling(self.outer, self.share(), limits)
    }

    /// The same two windows in another rectangle, with the same shares.
    pub fn within(self, outer: Frame, limits: [Limits; 2]) -> Result<Self, DoesNotFit> {
        self.filling(outer, self.share(), limits)
    }

    /// [`within`](Self::within) for a rectangle that must be found: one that is
    /// too small or too large for the windows changes until they fit.
    pub fn within_about(self, outer: Frame, limits: [Limits; 2]) -> Self {
        let share = self.share();
        let [one, two] = limits.map(|limits| along_range(self.axis, limits));
        let (along, across) = self.axis.oriented((outer.w, outer.h));
        let range = (
            one.0.saturating_add(two.0).saturating_add(self.gap),
            one.1.saturating_add(two.1).saturating_add(self.gap),
        );
        let along = held(along, range);
        let across = held(across, across_range(self.axis, limits));
        let (w, h) = self.axis.oriented((along, across));
        let mut next = Self {
            outer: Frame { w, h, ..outer },
            ..self
        };
        let room = next.room();
        let split = (f64::from(room) * share).round() as i32;
        next.split = held(
            split,
            (
                one.0.max(room.saturating_sub(two.1)),
                one.1.min(room.saturating_sub(two.0)),
            ),
        );
        next
    }

    /// The first window's part of the room both have, from 0 to 1.
    pub fn share(&self) -> f64 {
        f64::from(self.split) / f64::from(self.room().max(1))
    }

    fn filling(self, outer: Frame, share: f64, limits: [Limits; 2]) -> Result<Self, DoesNotFit> {
        let next = Self { outer, ..self };
        let (_, across) = self.axis.oriented((outer.w, outer.h));
        if fit(across, across_range(self.axis, limits))? != across {
            return Err(DoesNotFit);
        }
        let split = (f64::from(next.room()) * share).round() as i32;
        next.with_split(split, limits)
    }

    fn with_split(self, split: i32, limits: [Limits; 2]) -> Result<Self, DoesNotFit> {
        let room = self.room();
        let [one, two] = limits.map(|limits| along_range(self.axis, limits));
        let range = (
            one.0.max(room.saturating_sub(two.1)),
            one.1.min(room.saturating_sub(two.0)),
        );
        Ok(Self {
            split: fit(split, range)?,
            ..self
        })
    }

    /// What the two windows share along the axis.
    fn room(&self) -> i32 {
        self.axis.oriented((self.outer.w, self.outer.h)).0 - self.gap
    }

    fn lengths(&self) -> [i32; 2] {
        [self.split, self.room() - self.split]
    }

    fn set_along(&mut self, length: i32, shift: i32) {
        match self.axis {
            Axis::Horizontal => {
                self.outer.w = length;
                self.outer.x += shift;
            }
            Axis::Vertical => {
                self.outer.h = length;
                self.outer.y += shift;
            }
        }
    }

    fn set_across(&mut self, length: i32, shift: i32) {
        match self.axis {
            Axis::Horizontal => {
                self.outer.h = length;
                self.outer.y += shift;
            }
            Axis::Vertical => {
                self.outer.w = length;
                self.outer.x += shift;
            }
        }
    }
}

fn along_range(axis: Axis, limits: Limits) -> (i32, i32) {
    (
        axis.oriented(limits.min).0.max(1),
        axis.oriented(limits.max).0,
    )
}

/// What both windows accept across the axis.
fn across_range(axis: Axis, limits: [Limits; 2]) -> (i32, i32) {
    let [a, b] = limits.map(|limits| (axis.oriented(limits.min).1, axis.oriented(limits.max).1));
    (a.0.max(b.0).max(1), a.1.min(b.1))
}

fn fit(length: i32, (min, max): (i32, i32)) -> Result<i32, DoesNotFit> {
    if min > max {
        return Err(DoesNotFit);
    }
    Ok(length.clamp(min, max))
}

/// [`fit`] for a length that is already being changed: with no size both
/// accept, the smallest one wins.
fn held(length: i32, (min, max): (i32, i32)) -> i32 {
    length.min(max).max(min)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: [Limits; 2] = [Limits {
        min: (1, 1),
        max: (i32::MAX, i32::MAX),
    }; 2];

    fn frame(x: i32, y: i32, w: i32, h: i32) -> Frame {
        Frame { x, y, w, h }
    }

    fn id(raw: u64) -> WindowId {
        WindowId::new(raw)
    }

    fn at_least(w: i32, h: i32) -> Limits {
        Limits {
            min: (w, h),
            ..Limits::default()
        }
    }

    /// An 800x600 anchor and a 400x300 partner, 10 apart.
    fn joined(side: Side) -> Join {
        Join::attach(
            (id(1), frame(100, 100, 800, 600)),
            (id(2), frame(5000, 5000, 400, 300)),
            side,
            10,
            NONE,
        )
        .unwrap()
    }

    #[test]
    fn a_rectangle_too_small_for_them_grows() {
        let join = joined(Side::Right);
        let limits = [at_least(300, 200), at_least(200, 250)];
        let small = join.within_about(frame(5, 6, 100, 100), limits);
        assert_eq!(small.outer(), frame(5, 6, 510, 250));
        assert_whole(small);
        let same = join.within_about(join.outer(), limits);
        assert_eq!(same, join);
    }

    /// The two windows and the divider exactly fill the outer rectangle.
    fn assert_whole(join: Join) {
        let [a, b] = join.frames();
        let outer = join.outer();
        assert_eq!((a.x, a.y), (outer.x, outer.y));
        assert_eq!(
            (b.x + b.w, b.y + b.h),
            (outer.x + outer.w, outer.y + outer.h)
        );
        match join.axis() {
            Axis::Horizontal => {
                assert_eq!(a.x + a.w + join.gap(), b.x);
                assert_eq!((a.h, b.h), (outer.h, outer.h));
            }
            Axis::Vertical => {
                assert_eq!(a.y + a.h + join.gap(), b.y);
                assert_eq!((a.w, b.w), (outer.w, outer.w));
            }
        }
    }

    #[test]
    fn the_anchor_stays_and_the_partner_comes_to_each_side() {
        for (side, partner) in [
            (Side::Left, frame(-310, 100, 400, 600)),
            (Side::Right, frame(910, 100, 400, 600)),
            (Side::Up, frame(100, -210, 800, 300)),
            (Side::Down, frame(100, 710, 800, 300)),
        ] {
            let join = joined(side);
            assert_eq!(join.frame(id(1)), Some(frame(100, 100, 800, 600)));
            assert_eq!(join.frame(id(2)), Some(partner));
            assert_eq!(join.partner_side(id(1)), Some(side));
            assert_whole(join);
        }
    }

    #[test]
    fn a_join_both_windows_cannot_fill_is_refused() {
        let attach = |limits| {
            Join::attach(
                (id(1), frame(0, 0, 800, 600)),
                (id(2), frame(0, 0, 400, 300)),
                Side::Right,
                10,
                limits,
            )
        };
        // The smallest change that suits both.
        let join = attach([Limits::default(), at_least(1, 700)]).unwrap();
        assert_eq!(join.frame(id(1)), Some(frame(0, 0, 800, 700)));
        let short = Limits {
            max: (i32::MAX, 500),
            ..Limits::default()
        };
        assert_eq!(attach([short, at_least(1, 700)]), Err(DoesNotFit));
    }

    #[test]
    fn outer_edges_resize_one_window_and_shared_ones_both() {
        let edges = Edges::default();
        let left = Edges {
            left: true,
            ..edges
        };
        let right = Edges {
            right: true,
            ..edges
        };
        let corner = Edges {
            right: true,
            top: true,
            ..edges
        };
        let join = joined(Side::Right);

        let next = join.resized(id(1), left, (-50, 9), NONE);
        assert_eq!(next.frame(id(1)), Some(frame(50, 100, 850, 600)));
        assert_eq!(next.frame(id(2)), join.frame(id(2)));

        let next = join.resized(id(2), right, (50, 9), NONE);
        assert_eq!(next.frame(id(1)), join.frame(id(1)));
        assert_eq!(next.frame(id(2)), Some(frame(910, 100, 450, 600)));

        for (member, edge) in [(id(1), right), (id(2), left)] {
            let next = join.resized(member, edge, (50, 9), NONE);
            assert_eq!(next.outer(), join.outer());
            assert_eq!(next.frame(id(1)), Some(frame(100, 100, 850, 600)));
        }

        let next = join.resized(id(2), corner, (50, -20), NONE);
        assert_eq!(next.frame(id(1)), Some(frame(100, 80, 800, 620)));
        assert_eq!(next.frame(id(2)), Some(frame(910, 80, 450, 620)));
        assert_whole(next);
    }

    #[test]
    fn any_resize_keeps_the_two_whole_and_within_their_limits() {
        let limits = [at_least(300, 200), at_least(250, 280)];
        for side in [Side::Left, Side::Right, Side::Up, Side::Down] {
            for bits in 0..16 {
                let edges = Edges {
                    left: bits & 1 != 0,
                    right: bits & 2 != 0,
                    top: bits & 4 != 0,
                    bottom: bits & 8 != 0,
                };
                for travel in [(-3000, -3000), (3000, 3000), (-3000, 3000), (7, -7)] {
                    for member in [id(1), id(2)] {
                        let next = joined(side).resized(member, edges, travel, limits);
                        assert_whole(next);
                        let one = next.frame(id(1)).unwrap();
                        let two = next.frame(id(2)).unwrap();
                        // Limits go with the first and second place.
                        let [first, second] =
                            next.members().map(|m| if m == id(1) { one } else { two });
                        assert!(
                            first.w >= 300 && first.h >= 200,
                            "{side:?} {edges:?} {first:?}"
                        );
                        assert!(
                            second.w >= 250 && second.h >= 280,
                            "{side:?} {edges:?} {second:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn swapping_turning_and_evening_out_keep_the_outer_rectangle() {
        let join = joined(Side::Right);
        let swapped = join.swapped();
        assert_eq!(swapped.outer(), join.outer());
        assert_eq!(swapped.frame(id(1)), Some(frame(510, 100, 800, 600)));
        assert_eq!(swapped.frame(id(2)), Some(frame(100, 100, 400, 600)));
        assert_eq!(swapped.swapped(), join);

        let turned = join.turned(NONE).unwrap();
        assert_eq!(turned.outer(), join.outer());
        assert_eq!(turned.axis(), Axis::Vertical);
        assert!((turned.share() - join.share()).abs() < 0.002);
        assert_whole(turned);
        assert_eq!(join.turned([at_least(1, 400); 2]), Err(DoesNotFit));

        let even = join.equalized(NONE).unwrap();
        assert_eq!(even.frames().map(|frame| frame.w), [600, 600]);
        assert_eq!(even.outer(), join.outer());
    }

    #[test]
    fn filling_a_monitor_and_coming_back_keeps_the_shares() {
        let join = joined(Side::Down);
        let filled = join.within(frame(0, 0, 1920, 1080), NONE).unwrap();
        assert_whole(filled);
        let back = filled.within(join.outer(), NONE).unwrap();
        assert_eq!(back, join);
    }
}
