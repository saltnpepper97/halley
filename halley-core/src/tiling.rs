//! Tiles: windows that share a rectangle without overlapping.
//!
//! A [`Layout`] is a tree of splits. Every split divides its room among two or
//! more parts, side by side or one above the other, by the share each one has.
//! Nothing here knows about monitors or apps: callers bring the area, the gap,
//! the smallest size every app asks for and the smallest useful one.
//!
//! A split never holds another one that goes the same way: the two are one, since
//! they look like one. So what a change does follows from what is on the screen,
//! never from how the tiles came to be there.
//!
//! What an app asks for is a wish. A split grants it while every tile
//! in it keeps a useful size. Otherwise nobody is promised more than that.

use std::collections::HashMap;

use crate::field::WindowId;

/// How far from the edge of a tile, as a part of its size, a window let go
/// there goes beside it instead of trading places with it.
const BESIDE: f64 = 0.28;

/// How many pixels two edges may be apart and still look like one line.
const LINED_UP: i32 = 4;

/// A window's rectangle, with its titlebar and border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Frame {
    fn area(self) -> i64 {
        i64::from(self.w) * i64::from(self.h)
    }

    fn contains(self, (x, y): (f64, f64)) -> bool {
        x >= f64::from(self.x)
            && x < f64::from(self.x + self.w)
            && y >= f64::from(self.y)
            && y < f64::from(self.y + self.h)
    }

    /// The part of a frame that belongs to a stretch along `axis`.
    fn along(self, axis: Axis, start: i32, length: i32) -> Self {
        match axis {
            Axis::Horizontal => Self {
                x: self.x + start,
                w: length,
                ..self
            },
            Axis::Vertical => Self {
                y: self.y + start,
                h: length,
                ..self
            },
        }
    }

    fn length(self, axis: Axis) -> i32 {
        match axis {
            Axis::Horizontal => self.w,
            Axis::Vertical => self.h,
        }
    }

    fn start(self, axis: Axis) -> i32 {
        match axis {
            Axis::Horizontal => self.x,
            Axis::Vertical => self.y,
        }
    }

    fn end(self, axis: Axis) -> i32 {
        self.start(axis) + self.length(axis)
    }

    /// Whether two frames lie next to each other when looking along `axis`.
    fn faces(self, other: Self, axis: Axis) -> bool {
        let across = axis.other();
        self.start(across) < other.end(across) && other.start(across) < self.end(across)
    }

    /// How far another frame is on a side. Negative if it is not there.
    fn distance(self, other: Self, side: Side) -> i32 {
        let axis = side.axis();
        if side.after() {
            other.start(axis) - self.end(axis)
        } else {
            self.start(axis) - other.end(axis)
        }
    }

    /// How much of their edges two frames share when looking along `axis`.
    fn shared(self, other: Self, axis: Axis) -> i32 {
        let across = axis.other();
        self.end(across).min(other.end(across)) - self.start(across).max(other.start(across))
    }

    /// Twice the middle, to stay with whole numbers.
    fn middle(self, axis: Axis) -> i32 {
        self.start(axis) + self.end(axis)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Side by side.
    Horizontal,
    /// One above the other.
    Vertical,
}

impl Axis {
    fn other(self) -> Self {
        match self {
            Self::Horizontal => Self::Vertical,
            Self::Vertical => Self::Horizontal,
        }
    }

    fn longer(frame: Frame) -> Self {
        if frame.w >= frame.h {
            Self::Horizontal
        } else {
            Self::Vertical
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];

    pub fn axis(self) -> Axis {
        match self {
            Self::Left | Self::Right => Axis::Horizontal,
            Self::Up | Self::Down => Axis::Vertical,
        }
    }

    /// Whether this side comes after the other one along its axis.
    pub fn after(self) -> bool {
        matches!(self, Self::Right | Self::Down)
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }
}

/// The room tiles share, and what limits how.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub area: Frame,
    /// Space between tiles.
    pub gap: i32,
    /// The smallest frame each app asks for.
    pub least: HashMap<WindowId, (i32, i32)>,
    /// How small a new tile may make any, whatever its app asks for.
    pub smallest: (i32, i32),
}

/// How much room apps get at least.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Need {
    /// What they ask for, and no less than the smallest useful size.
    Roomy,
    /// What they ask for.
    Wished,
    /// That, but no more than the smallest useful size.
    Firm,
}

impl Room {
    fn least(&self, id: WindowId, need: Need) -> (i32, i32) {
        let (w, h) = self.least.get(&id).copied().unwrap_or((1, 1));
        match need {
            Need::Roomy => (w.max(self.smallest.0), h.max(self.smallest.1)),
            Need::Wished => (w, h),
            Need::Firm => (w.min(self.smallest.0), h.min(self.smallest.1)),
        }
    }

    /// Whether a tile is big enough to work in.
    pub fn useful(&self, frame: Frame) -> bool {
        frame.w >= self.smallest.0 && frame.h >= self.smallest.1
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Tile(WindowId),
    Split { axis: Axis, parts: Vec<Part> },
}

#[derive(Clone, Debug, PartialEq)]
struct Part {
    share: f64,
    node: Node,
}

impl Part {
    fn new(share: f64, node: Node) -> Self {
        Self { share, node }
    }
}

fn even(parts: &[Part]) -> bool {
    parts
        .iter()
        // Shares taken from pixels are off by one now and then.
        .all(|part| (part.share - parts[0].share).abs() <= parts[0].share * 0.005)
}

fn total(parts: &[Part]) -> f64 {
    parts.iter().map(|part| part.share).sum()
}

impl Node {
    fn split(axis: Axis, parts: Vec<Part>) -> Self {
        Self::Split { axis, parts }
    }

    fn halves(axis: Axis, first: Self, second: Self) -> Self {
        Self::split(axis, vec![Part::new(1.0, first), Part::new(1.0, second)])
    }

    fn contains(&self, id: WindowId) -> bool {
        match self {
            Self::Tile(tile) => *tile == id,
            Self::Split { parts, .. } => parts.iter().any(|part| part.node.contains(id)),
        }
    }

    fn collect(&self, into: &mut Vec<WindowId>) {
        match self {
            Self::Tile(id) => into.push(*id),
            Self::Split { parts, .. } => parts.iter().for_each(|part| part.node.collect(into)),
        }
    }

    fn count(&self) -> usize {
        match self {
            Self::Tile(_) => 1,
            Self::Split { parts, .. } => parts.iter().map(|part| part.node.count()).sum(),
        }
    }

    /// The smallest room that gives every app in it what it needs.
    fn least(&self, room: &Room, need: Need) -> (i32, i32) {
        match self {
            Self::Tile(id) => room.least(*id, need),
            Self::Split { axis, parts } => {
                let gaps = room.gap * (parts.len() as i32 - 1);
                let least = parts.iter().map(|part| part.node.least(room, need));
                match axis {
                    Axis::Horizontal => {
                        least.fold((gaps, 0), |sum, (w, h)| (sum.0 + w, sum.1.max(h)))
                    }
                    Axis::Vertical => {
                        least.fold((0, gaps), |sum, (w, h)| (sum.0.max(w), sum.1 + h))
                    }
                }
            }
        }
    }

    fn least_along(&self, axis: Axis, room: &Room, need: Need) -> i32 {
        let (w, h) = self.least(room, need);
        match axis {
            Axis::Horizontal => w,
            Axis::Vertical => h,
        }
    }

    fn frames(&self, frame: Frame, room: &Room, into: &mut Vec<(WindowId, Frame)>) {
        match self {
            Self::Tile(id) => into.push((*id, frame)),
            Self::Split { axis, parts } => {
                for (part, frame) in parts.iter().zip(part_frames(*axis, parts, frame, room)) {
                    part.node.frames(frame, room, into);
                }
            }
        }
    }

    /// Without a tile. What is left of a split with one part takes its place.
    fn without(self, id: WindowId) -> Option<Self> {
        let Self::Split { axis, parts } = self else {
            return (self != Self::Tile(id)).then_some(self);
        };
        let mut left = Vec::new();
        for Part { share, node } in parts {
            let had = node.contains(id);
            match node.without(id) {
                // A split that came up to a level going the same way joins it.
                Some(Self::Split { axis: own, parts }) if had && own == axis => {
                    let sum = total(&parts);
                    left.extend(
                        parts
                            .into_iter()
                            .map(|part| Part::new(share * part.share / sum, part.node)),
                    );
                }
                Some(node) => left.push(Part::new(share, node)),
                None => {}
            }
        }
        if left.len() > 1 {
            Some(Self::split(axis, left))
        } else {
            left.pop().map(|part| part.node)
        }
    }

    /// With `id` beside the tile `at`. Where everything is even it stays so.
    /// Otherwise only `at` gives up room.
    fn beside(self, at: WindowId, id: WindowId, side: Side) -> Self {
        let pair = |tile, share| {
            let (tile, new) = (Part::new(share, tile), Part::new(share, Self::Tile(id)));
            if side.after() {
                [tile, new]
            } else {
                [new, tile]
            }
        };
        match self {
            Self::Tile(tile) if tile == at => {
                Self::split(side.axis(), pair(self, 1.0).into_iter().collect())
            }
            Self::Tile(_) => self,
            Self::Split { axis, parts } => {
                let was_even = even(&parts);
                let mut next = Vec::with_capacity(parts.len() + 1);
                for Part { share, node } in parts {
                    if node == Self::Tile(at) && axis == side.axis() {
                        next.extend(pair(node, if was_even { share } else { share / 2.0 }));
                    } else {
                        next.push(Part::new(share, node.beside(at, id, side)));
                    }
                }
                Self::split(axis, next)
            }
        }
    }

    fn renamed(self, name: &impl Fn(WindowId) -> WindowId) -> Self {
        match self {
            Self::Tile(id) => Self::Tile(name(id)),
            Self::Split { axis, parts } => Self::split(
                axis,
                parts
                    .into_iter()
                    .map(|part| Part::new(part.share, part.node.renamed(name)))
                    .collect(),
            ),
        }
    }

    /// One split where one was inside another that goes the same way. Nothing
    /// changes its size.
    fn tidied(self, frame: Frame, room: &Room) -> Self {
        let Self::Split { axis, parts } = self else {
            return self;
        };
        let frames = part_frames(axis, &parts, frame, room);
        let parts = parts
            .into_iter()
            .zip(&frames)
            .map(|(part, frame)| Part::new(part.share, part.node.tidied(*frame, room)))
            .collect::<Vec<_>>();
        let same_way = |node: &Self| matches!(node, Self::Split { axis: own, .. } if *own == axis);
        if !parts.iter().any(|part| same_way(&part.node)) {
            return Self::split(axis, parts);
        }
        let mut next = Vec::new();
        for (part, frame) in parts.into_iter().zip(frames) {
            match part.node {
                Self::Split { axis: own, parts } if own == axis => {
                    next.extend(measured(axis, parts, frame, room));
                }
                node => next.push(Part::new(share_of(frame.length(axis)), node)),
            }
        }
        Self::split(axis, next)
    }

    /// Everything side by side one above the other, and the other way round.
    fn transposed(self) -> Self {
        match self {
            Self::Tile(_) => self,
            Self::Split { axis, parts } => Self::split(
                axis.other(),
                parts
                    .into_iter()
                    .map(|part| Part::new(part.share, part.node.transposed()))
                    .collect(),
            ),
        }
    }

    /// With a tile and the one after it stacked if they were side by side, and
    /// the other way round. The last one goes with the one before it.
    fn flipped(self, id: WindowId, frame: Frame, room: &Room) -> Self {
        let Self::Split { axis, parts } = self else {
            return self;
        };
        let Some(index) = parts.iter().position(|part| part.node == Self::Tile(id)) else {
            let frames = part_frames(axis, &parts, frame, room);
            let parts = parts
                .into_iter()
                .zip(frames)
                .map(|(part, frame)| Part::new(part.share, part.node.flipped(id, frame, room)))
                .collect();
            return Self::split(axis, parts);
        };
        if parts.len() == 2 {
            return Self::split(axis, parts).transposed();
        }
        let first = index.min(parts.len() - 2);
        let mut parts = measured(axis, parts, frame, room);
        let pair = parts.drain(first..first + 2).collect::<Vec<_>>();
        let share = total(&pair) + f64::from(room.gap);
        parts.insert(
            first,
            Part::new(share, Self::split(axis, pair).transposed()),
        );
        Self::split(axis, parts)
    }

    /// What lies directly on a side of a frame and lines up with it: a tile, or
    /// several that do together.
    fn lined_up(&self, own: Frame, side: Side, frame: Frame, room: &Room) -> Option<Self> {
        let across = side.axis().other();
        let fits = |start: Frame, end: Frame| {
            own.distance(start, side) == room.gap
                && (own.start(across) - start.start(across)).abs() <= LINED_UP
                && (own.end(across) - end.end(across)).abs() <= LINED_UP
        };
        let Self::Split { axis, parts } = self else {
            return fits(frame, frame).then(|| self.clone());
        };
        let frames = part_frames(*axis, parts, frame, room);
        let inside = parts
            .iter()
            .zip(&frames)
            .find_map(|(part, frame)| part.node.lined_up(own, side, *frame, room));
        if inside.is_some() || *axis != across {
            return inside;
        }
        (0..parts.len()).find_map(|first| {
            let last = (first + 1..parts.len()).find(|last| fits(frames[first], frames[*last]))?;
            Some(Self::split(across, parts[first..=last].to_vec()))
        })
    }

    /// With a tile where a group of others was, and the group in its place.
    fn traded(self, id: WindowId, group: &Self, frame: Frame, room: &Room) -> Self {
        let Self::Split { axis, parts } = self else {
            return if self == Self::Tile(id) {
                group.clone()
            } else {
                self
            };
        };
        let mut tiles = Vec::new();
        let mut in_group = |part: &Part| {
            tiles.clear();
            part.node.collect(&mut tiles);
            tiles.iter().all(|tile| group.contains(*tile))
        };
        let own = parts.iter().map(&mut in_group).collect::<Vec<_>>();
        let several = own.iter().filter(|own| **own).count() > 1;
        let frames = part_frames(axis, &parts, frame, room);
        // The gaps inside the group are part of its size.
        let parts = if several {
            measured(axis, parts, frame, room)
        } else {
            parts
        };
        let mut next: Vec<Part> = Vec::with_capacity(parts.len());
        for ((part, frame), own) in parts.into_iter().zip(frames).zip(own) {
            match next.last_mut() {
                Some(taken) if own && taken.node == Self::Tile(id) => {
                    taken.share += part.share + f64::from(room.gap);
                }
                _ if own => next.push(Part::new(part.share, Self::Tile(id))),
                _ => next.push(Part::new(
                    part.share,
                    part.node.traded(id, group, frame, room),
                )),
            }
        }
        if next.len() == 1 {
            return Self::Tile(id);
        }
        Self::split(axis, next)
    }

    /// With the tile `at` giving half of its room to `id`.
    fn sharing(self, at: WindowId, id: WindowId, side: Side) -> Self {
        match self {
            Self::Tile(tile) if tile == at => {
                let (first, second) = if side.after() { (at, id) } else { (id, at) };
                Self::halves(side.axis(), Self::Tile(first), Self::Tile(second))
            }
            Self::Tile(_) => self,
            Self::Split { axis, parts } => Self::split(
                axis,
                parts
                    .into_iter()
                    .map(|part| Part::new(part.share, part.node.sharing(at, id, side)))
                    .collect(),
            ),
        }
    }

    fn equalized(self) -> Self {
        match self {
            Self::Tile(_) => self,
            Self::Split { axis, parts } => Self::split(
                axis,
                parts
                    .into_iter()
                    .map(|part| Part::new(1.0, part.node.equalized()))
                    .collect(),
            ),
        }
    }

    /// Whether a tile has something beside it on a side.
    fn has_gap(&self, id: WindowId, side: Side) -> bool {
        let Self::Split { axis, parts } = self else {
            return false;
        };
        let Some(index) = parts.iter().position(|part| part.node.contains(id)) else {
            return false;
        };
        let beside = if side.after() {
            index + 1 < parts.len()
        } else {
            index > 0
        };
        (*axis == side.axis() && beside) || parts[index].node.has_gap(id, side)
    }

    /// Move the gap nearest to a tile on a side. Only what is directly on
    /// either side of it changes.
    fn gap_moved(&mut self, id: WindowId, side: Side, travel: i32, frame: Frame, room: &Room) {
        let Self::Split { axis, parts } = self else {
            return;
        };
        let Some(index) = parts.iter().position(|part| part.node.contains(id)) else {
            return;
        };
        let frames = part_frames(*axis, parts, frame, room);
        if parts[index].node.has_gap(id, side) {
            return parts[index]
                .node
                .gap_moved(id, side, travel, frames[index], room);
        }
        let first = if side.after() {
            Some(index)
        } else {
            index.checked_sub(1)
        };
        let Some(first) = first.filter(|first| *axis == side.axis() && first + 1 < parts.len())
        else {
            return;
        };
        let mut lengths = frames
            .iter()
            .map(|frame| frame.length(*axis))
            .collect::<Vec<_>>();
        let both = lengths[first] + lengths[first + 1];
        let needed = needed(*axis, parts, lengths.iter().sum(), room);
        let least = needed[first];
        let most = both - needed[first + 1];
        if least > most {
            return;
        }
        lengths[first] = (lengths[first] + travel).clamp(least, most);
        lengths[first + 1] = both - lengths[first];
        for (part, length) in parts.iter_mut().zip(lengths) {
            part.share = share_of(length);
        }
    }

    /// Put windows into the tiles of a shape, so that what is further left or
    /// up stays there.
    fn filled(self, mut windows: Vec<(WindowId, (i32, i32))>) -> Self {
        match self {
            Self::Tile(_) => Self::Tile(windows[0].0),
            Self::Split { axis, parts } => {
                windows.sort_by_key(|(_, (x, y))| match axis {
                    Axis::Horizontal => *x,
                    Axis::Vertical => *y,
                });
                let parts = parts
                    .into_iter()
                    .map(|part| {
                        let own = windows.drain(..part.node.count()).collect();
                        Part::new(part.share, part.node.filled(own))
                    })
                    .collect();
                Self::split(axis, parts)
            }
        }
    }
}

/// How long each part of a split has to be: what its apps ask for, if that
/// leaves the others in `length` a useful size.
fn needed(axis: Axis, parts: &[Part], length: i32, room: &Room) -> Vec<i32> {
    let least = |need| {
        parts
            .iter()
            .map(|part| part.node.least_along(axis, room, need))
            .collect::<Vec<_>>()
    };
    if fit(&least(Need::Roomy), length) {
        least(Need::Wished)
    } else {
        least(Need::Firm)
    }
}

fn fit(least: &[i32], length: i32) -> bool {
    least.iter().map(|least| i64::from(*least)).sum::<i64>() <= i64::from(length)
}

fn share_of(length: i32) -> f64 {
    f64::from(length.max(1))
}

/// The parts of a split with their length in pixels as their share.
fn measured(axis: Axis, parts: Vec<Part>, frame: Frame, room: &Room) -> Vec<Part> {
    let frames = part_frames(axis, &parts, frame, room);
    parts
        .into_iter()
        .zip(frames)
        .map(|(part, frame)| Part::new(share_of(frame.length(axis)), part.node))
        .collect()
}

/// Where each part of a split is.
fn part_frames(axis: Axis, parts: &[Part], frame: Frame, room: &Room) -> Vec<Frame> {
    let length = frame.length(axis) - room.gap * (parts.len() as i32 - 1);
    let least = needed(axis, parts, length, room);
    let mut start = 0;
    divide(parts, &least, length.max(0))
        .into_iter()
        .map(|length| {
            let part = frame.along(axis, start, length);
            start += length + room.gap;
            part
        })
        .collect()
}

/// Divide a length by share. Parts that would be too small get what they need,
/// and the others give way.
fn divide(parts: &[Part], least: &[i32], length: i32) -> Vec<i32> {
    let mut held = vec![false; parts.len()];
    if fit(least, length) {
        while let Some(short) = {
            let (room, sum) = left_over(parts, least, &held, length);
            (0..parts.len()).find(|&index| {
                !held[index] && room * parts[index].share / sum < f64::from(least[index])
            })
        } {
            held[short] = true;
        }
    }
    let (room, sum) = left_over(parts, least, &held, length);
    let mut lengths = parts
        .iter()
        .zip(least)
        .zip(&held)
        .map(|((part, least), held)| match held {
            true => *least,
            // The nudge keeps whole numbers whole.
            false => (room * part.share / sum + 1e-6).floor() as i32,
        })
        .collect::<Vec<_>>();
    // Pixels lost to rounding.
    let mut lost = length - lengths.iter().sum::<i32>();
    for (length, held) in lengths.iter_mut().zip(&held) {
        if lost > 0 && !held {
            *length += 1;
            lost -= 1;
        }
    }
    lengths
}

fn left_over(parts: &[Part], least: &[i32], held: &[bool], length: i32) -> (f64, f64) {
    let mut room = f64::from(length);
    let mut sum = 0.0;
    for ((part, least), held) in parts.iter().zip(least).zip(held) {
        if *held {
            room -= f64::from(*least);
        } else {
            sum += part.share;
        }
    }
    (room, sum)
}

/// Which windows are tiles, and how they share their room.
#[derive(Clone, Debug, Default)]
pub struct Layout {
    root: Option<Node>,
    /// The tiles in the order they came.
    order: Vec<WindowId>,
}

impl PartialEq for Layout {
    /// Two layouts are the same when they look the same.
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root
    }
}

impl Layout {
    /// Tiles for windows that are already somewhere, given by their middles.
    pub fn around(windows: Vec<(WindowId, (i32, i32))>, room: &Room) -> Self {
        // The shape is the one they would get by opening one after another.
        let shape = Room {
            least: HashMap::new(),
            smallest: (0, 0),
            ..room.clone()
        };
        let mut layout = Self::default();
        for index in 0..windows.len() {
            if let Some(next) = layout.with(WindowId::new(index as u64), None, &shape, usize::MAX) {
                layout = next;
            }
        }
        Self {
            order: windows.iter().map(|(id, _)| *id).collect(),
            root: layout.root.map(|root| root.filled(windows)),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    pub fn len(&self) -> usize {
        self.order.len()
    }

    pub fn contains(&self, id: WindowId) -> bool {
        self.order.contains(&id)
    }

    /// The tiles from left to right and top to bottom.
    pub fn tiles(&self) -> Vec<WindowId> {
        let mut tiles = Vec::new();
        if let Some(root) = &self.root {
            root.collect(&mut tiles);
        }
        tiles
    }

    pub fn frames(&self, room: &Room) -> Vec<(WindowId, Frame)> {
        let mut frames = Vec::new();
        if let Some(root) = &self.root {
            root.frames(room.area, room, &mut frames);
        }
        frames
    }

    pub fn frame(&self, id: WindowId, room: &Room) -> Option<Frame> {
        find(&self.frames(room), id)
    }

    /// Whether there is room for every tile, if not for all an app asks for.
    pub fn fits(&self, room: &Room) -> bool {
        self.gives(Need::Firm, room)
    }

    fn gives(&self, need: Need, room: &Room) -> bool {
        self.root.as_ref().is_none_or(|root| {
            let (w, h) = root.least(room, need);
            w <= room.area.w && h <= room.area.h
        })
    }

    fn changed(&self, change: impl FnOnce(Node) -> Node) -> Self {
        Self {
            root: self.root.clone().map(change),
            order: self.order.clone(),
        }
    }

    /// With one more tile: it takes half of the one in use. When that has no
    /// room, or none is, it takes half of the biggest one, or of the newest of
    /// several that big. A place where every app gets the size it asks for goes
    /// first. `None` when there is no room at all, or `most` tiles already.
    pub fn with(
        &self,
        id: WindowId,
        in_use: Option<WindowId>,
        room: &Room,
        most: usize,
    ) -> Option<Self> {
        if self.len() >= most || self.contains(id) {
            return None;
        }
        let before = self.frames(room);
        if before.is_empty() {
            return self.only(id, room);
        }
        let mut biggest = before.clone();
        let age = |id: &WindowId| self.order.iter().position(|known| known == id);
        biggest.sort_by_key(|(id, _)| std::cmp::Reverse(age(id)));
        // A stable sort, so that the newest stays first. Rounding makes tiles
        // of the same size differ by a line of pixels.
        biggest.sort_by(|(_, a), (_, b)| {
            let line = i64::from(a.w.max(a.h).max(b.w).max(b.h)) * 2;
            let (a, b) = (a.area(), b.area());
            if (a - b).abs() <= line {
                std::cmp::Ordering::Equal
            } else {
                b.cmp(&a)
            }
        });
        // Stable as well: the others keep their order behind the one in use.
        biggest.sort_by_key(|(id, _)| Some(*id) != in_use);
        let useful = |next: &Self| {
            next.frames(room).iter().all(|(tile, frame)| {
                let shrank = find(&before, *tile)
                    .is_none_or(|before| frame.w < before.w || frame.h < before.h);
                !shrank || room.useful(*frame)
            })
        };
        let sides = |frame| match Axis::longer(frame) {
            Axis::Horizontal => [Side::Right, Side::Down],
            Axis::Vertical => [Side::Down, Side::Right],
        };
        let roomy = biggest.iter().find_map(|(at, frame)| {
            // The shorter side is only for an app that does not fit otherwise.
            sides(*frame)
                .into_iter()
                .map(|side| self.beside(*at, id, side))
                .find(|next| next.gives(Need::Roomy, room))
                .filter(useful)
        });
        // Better a tile that is smaller than its app asks for than none.
        roomy.or_else(|| {
            biggest
                .iter()
                .map(|(at, frame)| self.beside(*at, id, sides(*frame)[0]))
                .find(|next| next.fits(room) && useful(next))
        })
    }

    fn only(&self, id: WindowId, room: &Room) -> Option<Self> {
        let next = Self {
            root: Some(Node::Tile(id)),
            order: vec![id],
        };
        next.fits(room).then_some(next)
    }

    pub fn without(&self, id: WindowId) -> Self {
        Self {
            root: self.root.clone().and_then(|root| root.without(id)),
            order: self
                .order
                .iter()
                .copied()
                .filter(|tile| *tile != id)
                .collect(),
        }
    }

    fn beside(&self, at: WindowId, id: WindowId, side: Side) -> Self {
        let mut next = self.changed(|root| root.beside(at, id, side));
        next.order.push(id);
        next
    }

    pub fn swapped(&self, first: WindowId, second: WindowId) -> Self {
        self.changed(|root| {
            root.renamed(&|id| {
                if id == first {
                    second
                } else if id == second {
                    first
                } else {
                    id
                }
            })
        })
    }

    /// Stack a tile and its neighbour if they are side by side, or the other way
    /// round. The other tiles keep their size.
    pub fn flipped(&self, id: WindowId, room: &Room) -> Self {
        self.changed(|root| root.flipped(id, room.area, room).tidied(room.area, room))
    }

    /// Move a tile to a side. It trades places with what lines up with it there,
    /// and shares the room of a tile that does not. With nothing there it takes
    /// that whole side. `None` when it has that already.
    pub fn moved(&self, id: WindowId, side: Side, room: &Room) -> Option<Self> {
        let Some(at) = self.neighbour(id, side, room) else {
            return self.along_side(id, side, room);
        };
        let root = self.root.as_ref()?;
        let own = self.frame(id, room)?;
        let next = match root.lined_up(own, side, room.area, room) {
            Some(Node::Tile(other)) => return Some(self.swapped(id, other)),
            Some(group) => self.changed(|root| root.traded(id, &group, room.area, room)),
            None => {
                // It stays on the half it was on.
                let across = side.axis().other();
                let after = own.middle(across) >= self.frame(at, room)?.middle(across);
                let half = match (across, after) {
                    (Axis::Horizontal, true) => Side::Right,
                    (Axis::Horizontal, false) => Side::Left,
                    (Axis::Vertical, true) => Side::Down,
                    (Axis::Vertical, false) => Side::Up,
                };
                let mut next = self.without(id).changed(|root| root.sharing(at, id, half));
                next.order.push(id);
                next
            }
        };
        Some(next.changed(|root| root.tidied(room.area, room)))
    }

    /// Everything back to equal shares.
    pub fn equalized(&self) -> Self {
        self.changed(Node::equalized)
    }

    /// Whether there is a gap between a tile and another one on a side.
    pub fn has_gap(&self, id: WindowId, side: Side) -> bool {
        self.root
            .as_ref()
            .is_some_and(|root| root.has_gap(id, side))
    }

    /// Move the gap on a side of a tile right or down, or back with a negative
    /// distance.
    pub fn gap_moved(&self, id: WindowId, side: Side, travel: i32, room: &Room) -> Self {
        let mut next = self.clone();
        if let Some(root) = &mut next.root {
            root.gap_moved(id, side, travel, room.area, room);
        }
        next
    }

    /// The tile next to another on a side: of several, the one that shares most
    /// of its edge, or the first of those.
    pub fn neighbour(&self, id: WindowId, side: Side, room: &Room) -> Option<WindowId> {
        let frames = self.frames(room);
        let own = find(&frames, id)?;
        let axis = side.axis();
        frames
            .into_iter()
            .filter(|(other, frame)| *other != id && own.faces(*frame, axis))
            .map(|(other, frame)| (other, own.distance(frame, side), own.shared(frame, axis)))
            .filter(|(_, distance, _)| *distance >= 0)
            .min_by_key(|(_, distance, shared)| (*distance, std::cmp::Reverse(*shared)))
            .map(|(other, ..)| other)
    }

    /// With a tile, new or not, along a whole side of the area. `None` when it
    /// is there already.
    pub fn along_side(&self, id: WindowId, side: Side, room: &Room) -> Option<Self> {
        let axis = side.axis();
        if let Some(own) = self.frame(id, room) {
            let at_edge = if side.after() {
                own.end(axis) == room.area.end(axis)
            } else {
                own.start(axis) == room.area.start(axis)
            };
            if at_edge && own.length(axis.other()) == room.area.length(axis.other()) {
                return None;
            }
        }
        let mut next = self.without(id);
        next.root = Some(match next.root.take() {
            None => Node::Tile(id),
            Some(Node::Split {
                axis: own,
                mut parts,
            }) if own == axis => {
                let share = total(&parts) / parts.len() as f64;
                let part = Part::new(share, Node::Tile(id));
                if side.after() {
                    parts.push(part);
                } else {
                    parts.insert(0, part);
                }
                Node::split(axis, parts)
            }
            Some(rest) if side.after() => Node::halves(axis, rest, Node::Tile(id)),
            Some(rest) => Node::halves(axis, Node::Tile(id), rest),
        });
        next.order.push(id);
        next.fits(room).then_some(next)
    }

    /// What letting go of a window at a point does. `edge` is how close to the
    /// edge of `screen` takes that whole side. A tile let go in the middle of
    /// another trades places with it, and a new window goes beside it.
    pub fn dropped(
        &self,
        id: WindowId,
        point: (f64, f64),
        screen: Frame,
        edge: f64,
        room: &Room,
    ) -> Option<Self> {
        if !screen.contains(point) {
            return None;
        }
        if self.is_empty() {
            return self.only(id, room);
        }
        let from_edge = |side: Side, frame: Frame| match side {
            Side::Left => point.0 - f64::from(frame.x),
            Side::Right => f64::from(frame.x + frame.w) - point.0,
            Side::Up => point.1 - f64::from(frame.y),
            Side::Down => f64::from(frame.y + frame.h) - point.1,
        };
        let nearest = |depth: &dyn Fn(Side) -> f64| {
            Side::ALL
                .into_iter()
                .map(|side| (side, depth(side)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
        };
        let (side, depth) = nearest(&|side| from_edge(side, screen))?;
        if depth < edge {
            return self.along_side(id, side, room);
        }
        let (at, frame) = self
            .frames(room)
            .into_iter()
            .find(|(other, frame)| *other != id && frame.contains(point))?;
        let (side, depth) =
            nearest(&|side| from_edge(side, frame) / f64::from(frame.length(side.axis()).max(1)))?;
        let next = if self.contains(id) && depth > BESIDE {
            self.swapped(id, at)
        } else {
            self.without(id).beside(at, id, side)
        };
        next.fits(room).then_some(next)
    }
}

fn find(frames: &[(WindowId, Frame)], id: WindowId) -> Option<Frame> {
    frames
        .iter()
        .find(|(tile, _)| *tile == id)
        .map(|(_, frame)| *frame)
}

#[cfg(test)]
mod tests;
