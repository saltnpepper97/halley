//! Where thumbnails, the handle and scattered windows go. Only arithmetic:
//! rectangles are in a monitor's logical pixels from its top-left corner,
//! except for [`scatter`], which works in the Field.

use halley_config::{Carry, CarrySide};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

const COLUMNS: usize = 2;
/// How far the handle sits from the edge.
const HANDLE_INSET: i32 = 3;
/// Extra room around the handle in which it can still be clicked.
const HANDLE_SLACK: i32 = 12;
/// How far past the edge a hidden drawer rests, so shadows leave with it.
const HIDDEN_MARGIN: i32 = 32;

/// The part of a monitor the drawer may use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Place {
    pub side: CarrySide,
    /// Inside the panels.
    pub usable: Rectangle<i32, Physical>,
    pub screen: Size<i32, Physical>,
}

/// A slot for each window, in order: down the column at the edge, then down
/// the next one.
pub(crate) fn slots(
    sizes: &[Size<i32, Logical>],
    place: Place,
    config: &Carry,
) -> Vec<Rectangle<i32, Physical>> {
    if sizes.is_empty() {
        return Vec::new();
    }
    let one = columns(sizes, 1, place, config);
    let readable = one.1 >= 1.0
        || one
            .0
            .iter()
            .all(|slot| slot.size.h >= config.min_thumbnail_height);
    if readable || sizes.len() == 1 {
        one.0
    } else {
        columns(sizes, COLUMNS, place, config).0
    }
}

/// The slots of a layout with `count` columns, whose rows line up, and how much it had to shrink
/// thumbnails to fit the monitor's height.
fn columns(
    sizes: &[Size<i32, Logical>],
    count: usize,
    place: Place,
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
            let scale = (width / w).min(width / h);
            (w * scale, h * scale)
        })
        .collect::<Vec<_>>();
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
            let x = match place.side {
                CarrySide::Left => usable.loc.x + from_edge,
                CarrySide::Right => usable.loc.x + usable.size.w - from_edge,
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
pub(crate) fn hidden_offset(slots: &[Rectangle<i32, Physical>], place: Place) -> i32 {
    match place.side {
        CarrySide::Left => {
            -slots
                .iter()
                .map(|slot| slot.loc.x + slot.size.w)
                .max()
                .unwrap_or(0)
                - HIDDEN_MARGIN
        }
        CarrySide::Right => {
            place.screen.w
                - slots
                    .iter()
                    .map(|slot| slot.loc.x)
                    .min()
                    .unwrap_or(place.screen.w)
                + HIDDEN_MARGIN
        }
    }
}

pub(crate) fn handle(place: Place, config: &Carry) -> Rectangle<i32, Physical> {
    let length = config.handle_length.min(place.usable.size.h).max(1);
    let x = match place.side {
        CarrySide::Left => place.usable.loc.x + HANDLE_INSET,
        CarrySide::Right => {
            place.usable.loc.x + place.usable.size.w - HANDLE_INSET - config.handle_width
        }
    };
    Rectangle::new(
        (x, place.usable.loc.y + (place.usable.size.h - length) / 2).into(),
        (config.handle_width, length).into(),
    )
}

/// Where a click counts as one on the handle. It reaches the edge.
pub(crate) fn handle_hit(place: Place, config: &Carry) -> Rectangle<i32, Physical> {
    let handle = handle(place, config);
    Rectangle::new(
        (
            match place.side {
                CarrySide::Left => place.usable.loc.x,
                CarrySide::Right => handle.loc.x - HANDLE_SLACK,
            },
            handle.loc.y - HANDLE_SLACK,
        )
            .into(),
        (
            HANDLE_INSET + handle.size.w + HANDLE_SLACK,
            handle.size.h + HANDLE_SLACK * 2,
        )
            .into(),
    )
}

/// Whether the mouse is close enough to brighten the handle. Under a
/// fullscreen window all of the edge counts, since the handle is not shown.
pub(crate) fn near_handle(
    point: Point<f64, Physical>,
    place: Place,
    config: &Carry,
    whole_edge: bool,
) -> bool {
    let reach = f64::from(config.handle_reach);
    let handle = handle(place, config).to_f64();
    let across = match place.side {
        CarrySide::Left => point.x - handle.loc.x - handle.size.w,
        CarrySide::Right => handle.loc.x - point.x,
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
        for side in [CarrySide::Left, CarrySide::Right] {
            for count in 1..=24 {
                let place = place(side);
                let sizes = sizes(count);
                let slots = slots(&sizes, place, &config);
                assert_eq!(slots.len(), count);
                for (index, slot) in slots.iter().enumerate() {
                    assert!(place.usable.contains_rect(*slot), "{count}: {slot:?}");
                    let inner = match side {
                        CarrySide::Left => slot.loc.x + slot.size.w,
                        CarrySide::Right => 2560 - slot.loc.x,
                    };
                    assert!(f64::from(inner) <= 2560.0 * 0.2 + 1.0, "{count}: {slot:?}");
                    let aspect = f64::from(slot.size.w) / f64::from(slot.size.h);
                    let wanted = f64::from(sizes[index].w) / f64::from(sizes[index].h);
                    assert!((aspect - wanted).abs() < 0.05, "{aspect} {wanted}");
                    assert!(slots[..index].iter().all(|other| !other.overlaps(*slot)));
                }
            }
        }
    }

    #[test]
    fn a_second_column_starts_only_when_thumbnails_get_too_small() {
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
        assert_eq!(used(config.max_windows as usize + 4), 2);
    }

    #[test]
    fn rows_line_up_across_columns() {
        let config = Carry::default();
        let middle = |slot: &Rectangle<i32, Physical>| slot.loc.y * 2 + slot.size.h;
        for count in [15, 16, 19] {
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
        for side in [CarrySide::Left, CarrySide::Right] {
            let place = place(side);
            let slots = slots(&sizes(9), place, &Carry::default());
            let offset = hidden_offset(&slots, place);
            for mut slot in slots {
                slot.loc.x += offset;
                assert!(!slot.overlaps(Rectangle::from_size(place.screen)));
            }
        }
    }

    #[test]
    fn the_handle_stays_clear_of_thumbnails_and_reaches_the_edge() {
        let config = Carry::default();
        for side in [CarrySide::Left, CarrySide::Right] {
            let place = place(side);
            let handle = handle(place, &config);
            let hit = handle_hit(place, &config);
            assert!(hit.contains_rect(handle));
            assert!(
                slots(&sizes(12), place, &config)
                    .iter()
                    .all(|slot| !slot.overlaps(handle))
            );
            let edge = match side {
                CarrySide::Left => hit.loc.x,
                CarrySide::Right => hit.loc.x + hit.size.w,
            };
            assert!(edge == 0 || edge == 2560);
            let middle = Point::from((f64::from(hit.loc.x + 6), 740.0));
            assert!(near_handle(middle, place, &config, false));
            assert!(!near_handle((1280.0, 740.0).into(), place, &config, true));
            let corner = Point::from((f64::from(hit.loc.x + 6), 60.0));
            assert!(!near_handle(corner, place, &config, false));
            assert!(near_handle(corner, place, &config, true));
        }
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
