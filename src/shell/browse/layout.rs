//! Where things go: pictures in the mosaic, and windows that were brought.

use halley_config::Direction;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

/// Pictures wider or taller than this still take part as if they were not, so
/// that one odd window does not shrink all the others.
const ASPECTS: std::ops::RangeInclusive<f64> = 0.4..=3.2;

/// The room the mosaic has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Room {
    pub rect: Rectangle<i32, Physical>,
    /// For what goes above and below, in the middle of the monitor also when
    /// the drawer takes one side of it.
    pub area: Rectangle<i32, Physical>,
    pub gap: i32,
    /// Kept free under every picture for its title.
    pub label: i32,
    pub max_height: i32,
}

/// Pictures of windows of these sizes in rows, in reading order, as large as
/// they fit. None is larger than its window.
pub(crate) fn mosaic(sizes: &[Size<i32, Logical>], room: Room) -> Vec<Rectangle<i32, Physical>> {
    let aspects = sizes
        .iter()
        .map(|size| {
            (f64::from(size.w.max(1)) / f64::from(size.h.max(1)))
                .clamp(*ASPECTS.start(), *ASPECTS.end())
        })
        .collect::<Vec<_>>();
    let mut best = (0.0, Vec::new());
    for count in 1..=sizes.len() {
        let rows = split(&aspects, count);
        let height = row_height(&aspects, &rows, room);
        if height > best.0 {
            best = (height, rows);
        }
    }
    let (height, rows) = best;

    let mut placed = Vec::with_capacity(sizes.len());
    let mut row_heights = Vec::new();
    for row in &rows {
        let fitted = row
            .clone()
            .map(|index| {
                let (w, h) = (
                    f64::from(sizes[index].w.max(1)),
                    f64::from(sizes[index].h.max(1)),
                );
                let scale = (height * aspects[index] / w).min(height / h).min(1.0);
                Size::<i32, Physical>::from((
                    ((w * scale).floor() as i32).max(1),
                    ((h * scale).floor() as i32).max(1),
                ))
            })
            .collect::<Vec<_>>();
        row_heights.push(fitted.iter().map(|size| size.h).max().unwrap_or(0));
        placed.push(fitted);
    }
    let gaps = room.gap * (rows.len() as i32 - 1).max(0);
    let total = row_heights.iter().sum::<i32>() + room.label * rows.len() as i32 + gaps;
    let mut y = room.rect.loc.y + ((room.rect.size.h - total) / 2).max(0);
    let mut rects = Vec::with_capacity(sizes.len());
    for (row, height) in placed.into_iter().zip(row_heights) {
        let width =
            row.iter().map(|size| size.w).sum::<i32>() + room.gap * (row.len() as i32 - 1).max(0);
        let mut x = room.rect.loc.x + (room.rect.size.w - width) / 2;
        for size in row {
            rects.push(Rectangle::new((x, y + (height - size.h) / 2).into(), size));
            x += size.w + room.gap;
        }
        y += height + room.label + room.gap;
    }
    rects
}

/// Split pictures into `count` rows of about the same width.
fn split(aspects: &[f64], count: usize) -> Vec<std::ops::Range<usize>> {
    let target = aspects.iter().sum::<f64>() / count as f64;
    let mut rows: Vec<std::ops::Range<usize>> = Vec::new();
    let (mut before, mut current) = (0.0, usize::MAX);
    for (index, aspect) in aspects.iter().enumerate() {
        let row = (((before + aspect / 2.0) / target) as usize).min(count - 1);
        before += aspect;
        match rows.last_mut().filter(|_| row == current) {
            Some(last) => last.end = index + 1,
            None => rows.push(index..index + 1),
        }
        current = row;
    }
    rows
}

fn row_height(aspects: &[f64], rows: &[std::ops::Range<usize>], room: Room) -> f64 {
    let count = rows.len() as i32;
    let gaps = room.gap * (count - 1);
    let mut height = f64::from(room.rect.size.h - gaps) / f64::from(count) - f64::from(room.label);
    height = height.min(f64::from(room.max_height));
    for row in rows {
        let gaps = room.gap * (row.len() as i32 - 1);
        let width = f64::from(room.rect.size.w - gaps);
        height = height.min(width / aspects[row.clone()].iter().sum::<f64>());
    }
    height.max(1.0)
}

/// The picture reached from `from` by going one step in a direction. Left and
/// right follow reading order from row to row.
pub(crate) fn neighbour(
    rects: &[Rectangle<i32, Physical>],
    from: usize,
    direction: Direction,
) -> Option<usize> {
    let middle = |rect: &Rectangle<i32, Physical>| {
        (rect.loc.x + rect.size.w / 2, rect.loc.y + rect.size.h / 2)
    };
    let own = rects.get(from)?;
    let (x, y) = middle(own);
    match direction {
        Direction::Left => from.checked_sub(1),
        Direction::Right => Some(from + 1).filter(|next| *next < rects.len()),
        Direction::Up | Direction::Down => rects
            .iter()
            .enumerate()
            .filter(|(_, rect)| {
                let other = middle(rect).1;
                if direction == Direction::Up {
                    other < own.loc.y
                } else {
                    other > own.loc.y + own.size.h
                }
            })
            .min_by_key(|(_, rect)| {
                let (other_x, other_y) = middle(rect);
                ((other_y - y).abs() * 3) + (other_x - x).abs()
            })
            .map(|(index, _)| index),
    }
}

/// The nearest of some rectangles beyond an edge of `from`.
pub(crate) fn beyond(
    from: Rectangle<i32, Physical>,
    rects: &[Rectangle<i32, Physical>],
    direction: Direction,
) -> Option<usize> {
    let middle = |rect: &Rectangle<i32, Physical>| {
        Point::<i32, Physical>::from((rect.loc.x + rect.size.w / 2, rect.loc.y + rect.size.h / 2))
    };
    let own = middle(&from);
    rects
        .iter()
        .enumerate()
        .filter_map(|(index, rect)| {
            let other = middle(rect);
            let (along, across, reach) = match direction {
                Direction::Left => (own.x - other.x, other.y - own.y, from.size.w),
                Direction::Right => (other.x - own.x, other.y - own.y, from.size.w),
                Direction::Up => (own.y - other.y, other.x - own.x, from.size.h),
                Direction::Down => (other.y - own.y, other.x - own.x, from.size.h),
            };
            (along > reach / 2).then_some((along + 3 * across.abs(), index))
        })
        .min()
        .map(|(_, index)| index)
}

/// The part of `area` left beside something along one side of it.
pub(crate) fn clear_of(
    area: Rectangle<i32, Physical>,
    taken: Rectangle<i32, Physical>,
    side: halley_config::CarrySide,
) -> Rectangle<i32, Physical> {
    use halley_config::CarrySide;
    let mut from = area.loc;
    let mut to = area.loc + area.size.to_point();
    let end = taken.loc + taken.size.to_point();
    match side {
        CarrySide::Left => from.x = from.x.max(end.x),
        CarrySide::Right => to.x = to.x.min(taken.loc.x),
        CarrySide::Top => from.y = from.y.max(end.y),
        CarrySide::Bottom => to.y = to.y.min(taken.loc.y),
    }
    Rectangle::new(
        from,
        ((to.x - from.x).max(1), (to.y - from.y).max(1)).into(),
    )
}

/// The part of `area` with the same middle from left to right that keeps clear
/// of whatever leaves only `free` of it.
pub(crate) fn centred(
    area: Rectangle<i32, Physical>,
    free: Rectangle<i32, Physical>,
) -> Rectangle<i32, Physical> {
    let left = free.loc.x - area.loc.x;
    let right = area.size.w - left - free.size.w;
    let inset = left.max(right).clamp(0, (area.size.w - 1).max(0) / 2);
    Rectangle::new(
        (area.loc.x + inset, free.loc.y).into(),
        ((area.size.w - 2 * inset).max(1), free.size.h).into(),
    )
}

/// Bring something out of sight up to the edge it is beyond, so that it comes
/// in from there however far away it is.
pub(crate) fn at_the_edge(
    mut rect: Rectangle<i32, Physical>,
    screen: Size<i32, Physical>,
) -> Rectangle<i32, Physical> {
    rect.loc.x = rect.loc.x.clamp(-rect.size.w, screen.w.max(-rect.size.w));
    rect.loc.y = rect.loc.y.clamp(-rect.size.h, screen.h.max(-rect.size.h));
    rect
}

type FieldRect = Rectangle<i32, Logical>;

/// Room for a window beside the one in use, or beside `fresh` ones that came
/// with it. It is fully in view, keeps off those, and covers as little of the
/// `others` as possible.
pub(crate) fn beside(
    size: Size<i32, Logical>,
    view: FieldRect,
    in_use: Option<FieldRect>,
    fresh: &[FieldRect],
    others: &[FieldRect],
    gap: i32,
) -> Option<Point<i32, Logical>> {
    if size.w > view.size.w || size.h > view.size.h {
        return None;
    }
    let keep_off = in_use.iter().chain(fresh).collect::<Vec<_>>();
    let within =
        |at: i32, start: i32, room: i32, length: i32| at.clamp(start, start + room - length);
    let mut best: Option<(i64, Point<i32, Logical>)> = None;
    for anchor in &keep_off {
        let x = within(anchor.loc.x, view.loc.x, view.size.w, size.w);
        let y = within(anchor.loc.y, view.loc.y, view.size.h, size.h);
        let spots = [
            (anchor.loc.x + anchor.size.w + gap, y),
            (anchor.loc.x - size.w - gap, y),
            (x, anchor.loc.y + anchor.size.h + gap),
            (x, anchor.loc.y - size.h - gap),
        ];
        for spot in spots {
            let rect = Rectangle::new(spot.into(), size);
            if !view.contains_rect(rect) || keep_off.iter().any(|other| other.overlaps(rect)) {
                continue;
            }
            let covered = others
                .iter()
                .filter_map(|other| other.intersection(rect))
                .map(|shared| i64::from(shared.size.w) * i64::from(shared.size.h))
                .sum::<i64>();
            if best.is_none_or(|(least, _)| covered < least) {
                best = Some((covered, rect.loc));
            }
        }
    }
    best.map(|(_, spot)| spot)
}

/// How much of a window shows, from 0 to 1, when `over` are in front of it.
pub(crate) fn share_in_view(
    rect: Rectangle<i32, Physical>,
    screen: Size<i32, Physical>,
    over: &[Rectangle<i32, Physical>],
) -> f32 {
    const POINTS: i32 = 16;
    let screen = Rectangle::from_size(screen);
    let mut seen = 0;
    for row in 0..POINTS {
        for column in 0..POINTS {
            let point = Point::<i32, Physical>::from((
                rect.loc.x + rect.size.w * (2 * column + 1) / (2 * POINTS),
                rect.loc.y + rect.size.h * (2 * row + 1) / (2 * POINTS),
            ));
            if screen.contains(point) && !over.iter().any(|other| other.contains(point)) {
                seen += 1;
            }
        }
    }
    seen as f32 / (POINTS * POINTS) as f32
}
