//! Where thumbnails, the handle and scattered windows go. Only arithmetic:
//! rectangles are in a monitor's logical pixels from its top-left corner,
//! except for [`scatter`], which works in the Field.

use halley_config::{Carry, CarrySide, Direction};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

const COLUMNS: usize = 2;
/// How far the handle sits from the edge.
const HANDLE_INSET: i32 = 3;
/// Extra room around the handle in which it can still be clicked.
const HANDLE_SLACK: i32 = 12;
/// How far past the edge a hidden drawer rests, so shadows leave with it.
const HIDDEN_MARGIN: i32 = 32;
/// Space between the close button and the corner of its thumbnail.
const CLOSE_INSET: i32 = 6;
/// How many close buttons must fit along the shorter side of a thumbnail.
/// On a smaller one a click meant for the window could close it.
const CLOSE_ROOM: i32 = 3;

/// The part of a monitor the drawer may use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub side: CarrySide,
    /// Inside the panels.
    pub usable: Rectangle<i32, Physical>,
    pub screen: Size<i32, Physical>,
}

/// At the top and bottom everything is laid out as at the left and right, with
/// the axes swapped: columns become rows.
fn lies(side: CarrySide) -> bool {
    matches!(side, CarrySide::Top | CarrySide::Bottom)
}

fn flipped(rect: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
    Rectangle::new(
        (rect.loc.y, rect.loc.x).into(),
        (rect.size.h, rect.size.w).into(),
    )
}

impl Place {
    /// The place on its side, for a drawer that is at the left or right then.
    fn upright(self) -> Self {
        let side = match self.side {
            CarrySide::Left | CarrySide::Right => return self,
            CarrySide::Top => CarrySide::Left,
            CarrySide::Bottom => CarrySide::Right,
        };
        Self {
            side,
            usable: flipped(self.usable),
            screen: (self.screen.h, self.screen.w).into(),
        }
    }

    /// A rectangle laid out in the upright place, where it really goes.
    fn placed(self, rect: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        if lies(self.side) { flipped(rect) } else { rect }
    }
}

/// A slot for each window, in order: along the edge, and then along the next
/// column, or row at the top and bottom.
pub(crate) fn slots(
    sizes: &[Size<i32, Logical>],
    place: Place,
    config: &Carry,
) -> Vec<Rectangle<i32, Physical>> {
    if sizes.is_empty() {
        return Vec::new();
    }
    let lies = lies(place.side);
    let sizes = sizes
        .iter()
        .map(|size| {
            if lies {
                Size::from((size.h, size.w))
            } else {
                *size
            }
        })
        .collect::<Vec<_>>();
    let longest = lies.then_some(f64::from(config.thumbnail_width));
    let upright = place.upright();
    let (one, shrink) = columns(&sizes, 1, upright, longest, config);
    // One column until it is full.
    let slots = if shrink >= 1.0 || sizes.len() == 1 {
        one
    } else {
        columns(&sizes, COLUMNS, upright, longest, config).0
    };
    slots.into_iter().map(|slot| place.placed(slot)).collect()
}

/// The slots of a layout with `count` columns, whose rows line up, and how much
/// it had to shrink thumbnails to fit the monitor's height. Thumbnails are at
/// most `longest` high, or as high as they may be wide.
fn columns(
    sizes: &[Size<i32, Logical>],
    count: usize,
    place: Place,
    longest: Option<f64>,
    config: &Carry,
) -> (Vec<Rectangle<i32, Physical>>, f64) {
    let gap = f64::from(config.gap);
    let usable = place.usable.to_f64();
    let room = f64::from(place.screen.w) * f64::from(config.max_width) - gap * count as f64;
    let width = (room / count as f64)
        .min(f64::from(config.thumbnail_width))
        .max(1.0);
    // Tall windows get no taller than wide ones get wide.
    let fitted = sizes
        .iter()
        .map(|size| {
            let (w, h) = (f64::from(size.w.max(1)), f64::from(size.h.max(1)));
            let scale = (width / w).min(longest.unwrap_or(width) / h);
            (w * scale, h * scale)
        })
        .collect::<Vec<_>>();
    let width = fitted.iter().map(|size| size.0).fold(0.0, f64::max);
    let rows = sizes.len().div_ceil(count);
    // A row is as high as the tallest thumbnail in it.
    let heights = (0..rows)
        .map(|row| {
            fitted[row..]
                .iter()
                .step_by(rows)
                .map(|size| size.1)
                .fold(0.0, f64::max)
        })
        .collect::<Vec<_>>();
    let total = heights.iter().sum::<f64>();
    let room = usable.size.h - gap * (rows + 1) as f64;
    let shrink = (room.max(1.0) / total).min(1.0);
    let step = width * shrink + gap;
    let top = usable.loc.y + (usable.size.h - total * shrink - gap * (rows - 1) as f64) / 2.0;
    let slots = fitted
        .iter()
        .enumerate()
        .map(|(index, (w, h))| {
            let (column, row) = (index / rows, index % rows);
            let from_edge = gap + step * column as f64 + width * shrink / 2.0;
            let x = if place.side == CarrySide::Left {
                usable.loc.x + from_edge
            } else {
                usable.loc.x + usable.size.w - from_edge
            };
            let above = heights[..row].iter().sum::<f64>() * shrink + gap * row as f64;
            let y = top + above + heights[row] * shrink / 2.0;
            let (w, h) = (w * shrink, h * shrink);
            Rectangle::new(
                ((x - w / 2.0).round() as i32, (y - h / 2.0).round() as i32).into(),
                ((w.round() as i32).max(1), (h.round() as i32).max(1)).into(),
            )
        })
        .collect();
    (slots, shrink)
}

/// How far slots move to be off the monitor.
pub(crate) fn hidden_offset(
    slots: &[Rectangle<i32, Physical>],
    place: Place,
) -> Point<i32, Physical> {
    let start = |at: fn(&Rectangle<i32, Physical>) -> i32| slots.iter().map(at).min().unwrap_or(0);
    let end = |at: fn(&Rectangle<i32, Physical>) -> i32| slots.iter().map(at).max().unwrap_or(0);
    match place.side {
        CarrySide::Left => (-end(|slot| slot.loc.x + slot.size.w) - HIDDEN_MARGIN, 0),
        CarrySide::Right => (place.screen.w - start(|slot| slot.loc.x) + HIDDEN_MARGIN, 0),
        CarrySide::Top => (0, -end(|slot| slot.loc.y + slot.size.h) - HIDDEN_MARGIN),
        CarrySide::Bottom => (0, place.screen.h - start(|slot| slot.loc.y) + HIDDEN_MARGIN),
    }
    .into()
}

/// A slot grown to `size`, away from the edge, where the handle is.
pub(crate) fn grown(
    slot: Rectangle<i32, Physical>,
    size: Size<i32, Physical>,
    side: CarrySide,
) -> Rectangle<i32, Physical> {
    let middle = slot.loc + Point::from(((slot.size.w - size.w) / 2, (slot.size.h - size.h) / 2));
    let loc = match side {
        CarrySide::Left => (slot.loc.x, middle.y),
        CarrySide::Right => (slot.loc.x + slot.size.w - size.w, middle.y),
        CarrySide::Top => (middle.x, slot.loc.y),
        CarrySide::Bottom => (middle.x, slot.loc.y + slot.size.h - size.h),
    };
    Rectangle::new(loc.into(), size)
}

/// Whether a pull of the handle goes into the monitor.
pub(crate) fn inwards(side: CarrySide, pull: Point<f64, Logical>) -> bool {
    match side {
        CarrySide::Left => pull.x > 0.0,
        CarrySide::Right => pull.x < 0.0,
        CarrySide::Top => pull.y > 0.0,
        CarrySide::Bottom => pull.y < 0.0,
    }
}

/// The nearest of `slots` in a direction from `from`, staying in its column for
/// up and down, or in its row for left and right at the top and bottom.
pub(crate) fn neighbour<T>(
    from: Rectangle<i32, Physical>,
    slots: impl IntoIterator<Item = (T, Rectangle<i32, Physical>)>,
    direction: Direction,
    side: CarrySide,
) -> Option<T> {
    let turned = |rect| if lies(side) { flipped(rect) } else { rect };
    let direction = match direction {
        _ if !lies(side) => direction,
        Direction::Up => Direction::Left,
        Direction::Left => Direction::Up,
        Direction::Down => Direction::Right,
        Direction::Right => Direction::Down,
    };
    let from = turned(from);
    let center = |slot: Rectangle<i32, Physical>| {
        (slot.loc.x + slot.size.w / 2, slot.loc.y + slot.size.h / 2)
    };
    let (x, y) = center(from);
    slots
        .into_iter()
        .filter_map(|(id, slot)| {
            let slot = turned(slot);
            let (other_x, other_y) = center(slot);
            let (dx, dy) = (other_x - x, other_y - y);
            let same_column =
                from.loc.x < slot.loc.x + slot.size.w && slot.loc.x < from.loc.x + from.size.w;
            let (ahead, distance) = match direction {
                Direction::Up => (same_column && dy < 0, -dy),
                Direction::Down => (same_column && dy > 0, dy),
                Direction::Left => (!same_column && dx < 0, dy.abs()),
                Direction::Right => (!same_column && dx > 0, dy.abs()),
            };
            ahead.then_some((distance, id))
        })
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, id)| id)
}

pub(crate) fn handle(place: Place, config: &Carry) -> Rectangle<i32, Physical> {
    place.placed(upright_handle(place.upright(), config))
}

fn upright_handle(place: Place, config: &Carry) -> Rectangle<i32, Physical> {
    let length = config.handle_length.min(place.usable.size.h).max(1);
    let x = if place.side == CarrySide::Left {
        place.usable.loc.x + HANDLE_INSET
    } else {
        place.usable.loc.x + place.usable.size.w - HANDLE_INSET - config.handle_width
    };
    Rectangle::new(
        (x, place.usable.loc.y + (place.usable.size.h - length) / 2).into(),
        (config.handle_width, length).into(),
    )
}

/// The close button in the top right corner of a thumbnail, if it is big enough
/// for one.
pub(crate) fn close_button(
    thumbnail: Rectangle<i32, Physical>,
    size: i32,
) -> Option<Rectangle<i32, Physical>> {
    let room = thumbnail.size.w.min(thumbnail.size.h);
    (room >= size * CLOSE_ROOM).then(|| {
        let x = thumbnail.loc.x + thumbnail.size.w - CLOSE_INSET - size;
        let y = thumbnail.loc.y + CLOSE_INSET;
        Rectangle::new((x, y).into(), (size, size).into())
    })
}

/// Where a click counts as one on the close button. It reaches the corner.
pub(crate) fn close_hit(button: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
    let slack = Point::from((CLOSE_INSET, CLOSE_INSET));
    Rectangle::new(
        button.loc - slack,
        button.size + (CLOSE_INSET * 2, CLOSE_INSET * 2).into(),
    )
}

/// Where a click counts as one on the handle. It reaches the edge.
pub(crate) fn handle_hit(place: Place, config: &Carry) -> Rectangle<i32, Physical> {
    let upright = place.upright();
    let handle = upright_handle(upright, config);
    let x = if upright.side == CarrySide::Left {
        upright.usable.loc.x
    } else {
        handle.loc.x - HANDLE_SLACK
    };
    place.placed(Rectangle::new(
        (x, handle.loc.y - HANDLE_SLACK).into(),
        (
            HANDLE_INSET + handle.size.w + HANDLE_SLACK,
            handle.size.h + HANDLE_SLACK * 2,
        )
            .into(),
    ))
}

/// Whether the mouse is close enough to brighten the handle. Under a
/// fullscreen window all of the edge counts, since the handle is not shown.
pub(crate) fn near_handle(
    point: Point<f64, Physical>,
    place: Place,
    config: &Carry,
    whole_edge: bool,
) -> bool {
    let point = if lies(place.side) {
        Point::from((point.y, point.x))
    } else {
        point
    };
    let place = place.upright();
    let reach = f64::from(config.handle_reach);
    let handle = upright_handle(place, config).to_f64();
    let across = if place.side == CarrySide::Left {
        point.x - handle.loc.x - handle.size.w
    } else {
        handle.loc.x - point.x
    };
    across <= reach
        && (whole_edge
            || (point.y >= handle.loc.y - reach && point.y <= handle.loc.y + handle.size.h + reach))
}

/// Places for windows put down together, lowest in the stack first, like
/// papers pushed out from the middle of `view`. Each starts at least its
/// `header` below the one under it, so every titlebar shows.
pub(crate) fn scatter(
    windows: &[(Size<i32, Logical>, i32)],
    view: Rectangle<i32, Logical>,
    gap: i32,
) -> Vec<Point<i32, Logical>> {
    let count = windows.len();
    if count == 0 {
        return Vec::new();
    }
    let header = windows.iter().map(|window| window.1).max().unwrap_or(0) + gap;
    let tallest = windows.iter().map(|window| window.0.h).max().unwrap_or(0);
    let widest = windows.iter().map(|window| window.0.w).max().unwrap_or(0);
    let between = (count - 1).max(1) as i32;
    // Use the height there is, but keep the windows overlapping.
    let step = ((view.size.h - tallest) / between)
        .min(tallest / 3)
        .max(header);
    let height = step * (count - 1) as i32 + tallest;
    // More than fits starts at the top, where titlebars can be reached.
    let top = view.loc.y + ((view.size.h - height) / 2).max(gap.min(view.size.h / 8));
    let rings = (count / 2).max(1) as i32;
    let spread = ((view.size.w - widest) / 2 / rings)
        .min(widest / 3)
        .max(header);
    windows
        .iter()
        .enumerate()
        .map(|(index, (size, _))| {
            // The last one, on top, stays in the middle; the ones before it
            // go out to either side in turn.
            let depth = (count - 1 - index) as i32;
            let ring = (depth + 1) / 2;
            let side = if depth % 2 == 0 { 1 } else { -1 };
            Point::from((
                view.loc.x + (view.size.w - size.w) / 2 + side * ring * spread,
                top + step * index as i32,
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDES: [CarrySide; 4] = [
        CarrySide::Left,
        CarrySide::Right,
        CarrySide::Top,
        CarrySide::Bottom,
    ];

    fn place(side: CarrySide) -> Place {
        Place {
            side,
            usable: Rectangle::new((0, 40).into(), (2560, 1400).into()),
            screen: (2560, 1440).into(),
        }
    }

    fn sizes(count: usize) -> Vec<Size<i32, Logical>> {
        [(1600, 900), (800, 1000), (700, 500)]
            .into_iter()
            .cycle()
            .take(count)
            .map(Size::from)
            .collect()
    }

    #[test]
    fn any_number_fits_without_touching() {
        let config = Carry::default();
        for side in SIDES {
            for count in 1..=24 {
                let place = place(side);
                let sizes = sizes(count);
                let slots = slots(&sizes, place, &config);
                assert_eq!(slots.len(), count);
                for (index, slot) in slots.iter().enumerate() {
                    assert!(place.usable.contains_rect(*slot), "{count}: {slot:?}");
                    let (inner, across) = match side {
                        CarrySide::Left => (slot.loc.x + slot.size.w, 2560.0),
                        CarrySide::Right => (2560 - slot.loc.x, 2560.0),
                        CarrySide::Top => (slot.loc.y + slot.size.h - 40, 1440.0),
                        CarrySide::Bottom => (1440 - slot.loc.y, 1440.0),
                    };
                    assert!(f64::from(inner) <= across * 0.2 + 1.0, "{count}: {slot:?}");
                    let aspect = f64::from(slot.size.w) / f64::from(slot.size.h);
                    let wanted = f64::from(sizes[index].w) / f64::from(sizes[index].h);
                    assert!((aspect - wanted).abs() < 0.05, "{aspect} {wanted}");
                    assert!(slots[..index].iter().all(|other| !other.overlaps(*slot)));
                }
            }
        }
    }

    #[test]
    fn a_second_column_starts_when_the_first_is_full() {
        let config = Carry::default();
        let wide = |count| vec![Size::from((1600, 900)); count];
        let used = |count| {
            let mut columns = slots(&wide(count), place(CarrySide::Right), &config)
                .iter()
                .map(|slot| slot.loc.x)
                .collect::<Vec<_>>();
            columns.dedup();
            columns.len()
        };
        assert_eq!(used(1), 1);
        assert_eq!(used(8), 1);
        assert_eq!(used(9), 2);
        assert_eq!(used(config.max_windows as usize), 2);
    }

    #[test]
    fn rows_line_up_across_columns() {
        let config = Carry::default();
        let middle = |slot: &Rectangle<i32, Physical>| slot.loc.y * 2 + slot.size.h;
        for count in [11, 12, 19] {
            let slots = slots(&sizes(count), place(CarrySide::Right), &config);
            let rows = count.div_ceil(2);
            for index in rows..count {
                let (first, second) = (&slots[index - rows], &slots[index]);
                assert!(second.loc.x < first.loc.x, "{count}: two columns");
                assert!((middle(first) - middle(second)).abs() <= 2, "{count}");
            }
        }
    }

    #[test]
    fn a_hidden_drawer_is_off_the_monitor() {
        for side in SIDES {
            let place = place(side);
            let slots = slots(&sizes(9), place, &Carry::default());
            let offset = hidden_offset(&slots, place);
            for mut slot in slots {
                slot.loc += offset;
                assert!(!slot.overlaps(Rectangle::from_size(place.screen)));
            }
        }
    }

    #[test]
    fn the_handle_stays_clear_of_thumbnails_and_reaches_the_edge() {
        let config = Carry::default();
        for side in SIDES {
            let place = place(side);
            let handle = handle(place, &config);
            let hit = handle_hit(place, &config);
            assert!(hit.contains_rect(handle));
            assert!(
                slots(&sizes(12), place, &config)
                    .iter()
                    .all(|slot| !slot.overlaps(handle))
            );
            let (edge, at_edge) = match side {
                CarrySide::Left => (hit.loc.x, 0),
                CarrySide::Right => (hit.loc.x + hit.size.w, 2560),
                CarrySide::Top => (hit.loc.y, 40),
                CarrySide::Bottom => (hit.loc.y + hit.size.h, 1440),
            };
            assert_eq!(edge, at_edge);
            let inside = |along: f64| {
                if lies(side) {
                    Point::from((along, f64::from(hit.loc.y + 6)))
                } else {
                    Point::from((f64::from(hit.loc.x + 6), along))
                }
            };
            let middle = inside(if lies(side) { 1280.0 } else { 740.0 });
            assert!(near_handle(middle, place, &config, false));
            assert!(!near_handle((1280.0, 740.0).into(), place, &config, true));
            let corner = inside(60.0);
            assert!(!near_handle(corner, place, &config, false));
            assert!(near_handle(corner, place, &config, true));
        }
    }

    #[test]
    fn at_the_bottom_wide_windows_share_one_row() {
        let config = Carry::default();
        let place = place(CarrySide::Bottom);
        let wide = |count| vec![Size::from((1600, 900)); count];
        let row = slots(&wide(6), place, &config);
        assert!(row.iter().all(|slot| slot.loc.y == row[0].loc.y));
        assert!(row.windows(2).all(|pair| pair[0].loc.x < pair[1].loc.x));
        assert_eq!(row[0].size.w, config.thumbnail_width);
        let bottom = row[0].loc.y + row[0].size.h;
        assert_eq!(1440 - bottom, config.gap, "against the edge");

        let two = slots(&wide(12), place, &config);
        assert!(two[6].loc.y < two[0].loc.y, "the second row is further in");
        let step = |direction| {
            let others = two.iter().enumerate().filter(|(index, _)| *index != 1);
            neighbour(
                two[1],
                others.map(|(index, slot)| (index, *slot)),
                direction,
                place.side,
            )
        };
        assert_eq!(step(Direction::Right), Some(2));
        assert_eq!(step(Direction::Left), Some(0));
        assert_eq!(step(Direction::Up), Some(7));
        assert_eq!(step(Direction::Down), None);
    }

    #[test]
    fn scattered_windows_overlap_with_every_titlebar_showing() {
        let view = Rectangle::new((5000, -300).into(), (2560, 1440).into());
        for count in 1..=12 {
            let windows = sizes(count)
                .into_iter()
                .map(|size| (size, 32))
                .collect::<Vec<_>>();
            let places = scatter(&windows, view, 10);
            for (index, place) in places.iter().enumerate() {
                for above in &places[index + 1..] {
                    assert!(above.y >= place.y + 32, "{count}: {places:?}");
                }
                assert!(place.y >= view.loc.y && place.y < view.loc.y + view.size.h);
            }
            for pair in places.windows(2) {
                assert_ne!(pair[0].x, pair[1].x);
            }
            // The last one picked up is in the middle.
            let (size, _) = windows[count - 1];
            assert_eq!(
                places[count - 1].x + size.w / 2,
                view.loc.x + view.size.w / 2
            );
        }
    }
}
