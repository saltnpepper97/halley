//! Finding the part of a window that shows.

use smithay::utils::{Physical, Point, Rectangle};

use super::LocalRect;

/// The middle of the largest part of `window` that shows on `screen` and is
/// not under any of `over`, if letters of `room` fit there.
pub(crate) fn visible_spot(
    window: LocalRect,
    screen: LocalRect,
    over: &[LocalRect],
    room: (i32, i32),
) -> Option<Point<i32, Physical>> {
    let window = window.intersection(screen)?;
    let over = over
        .iter()
        .filter_map(|rect| rect.intersection(window))
        .collect::<Vec<_>>();
    // The best free rectangle has its edges on those of the window or of what
    // lies over it.
    let edges = |start: i32, end: i32, sides: fn(&LocalRect) -> [i32; 2]| {
        let mut edges = over.iter().flat_map(sides).collect::<Vec<_>>();
        edges.extend([start, end]);
        edges.sort_unstable();
        edges.dedup();
        edges
    };
    let columns = edges(window.loc.x, window.loc.x + window.size.w, |rect| {
        [rect.loc.x, rect.loc.x + rect.size.w]
    });
    let rows = edges(window.loc.y, window.loc.y + window.size.h, |rect| {
        [rect.loc.y, rect.loc.y + rect.size.h]
    });
    let mut best: Option<(i64, LocalRect)> = None;
    for (index, &top) in rows.iter().enumerate() {
        for &bottom in &rows[index + 1..] {
            if bottom - top < room.1 {
                continue;
            }
            // Columns that are free over this whole height, joined together.
            let mut left = None;
            for pair in columns.windows(2) {
                let strip = Rectangle::new(
                    (pair[0], top).into(),
                    (pair[1] - pair[0], bottom - top).into(),
                );
                if over.iter().any(|rect| rect.overlaps(strip)) {
                    left = None;
                    continue;
                }
                let start = *left.get_or_insert(pair[0]);
                let free =
                    Rectangle::new((start, top).into(), (pair[1] - start, bottom - top).into());
                let area = i64::from(free.size.w) * i64::from(free.size.h);
                if free.size.w >= room.0 && best.is_none_or(|(most, _)| area > most) {
                    best = Some((area, free));
                }
            }
        }
    }
    let (_, free) = best?;
    Some((free.loc.x + free.size.w / 2, free.loc.y + free.size.h / 2).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> LocalRect {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn letters_go_where_the_window_shows() {
        let screen = rect(0, 0, 1000, 800);
        let spot = |window, over: &[LocalRect]| visible_spot(window, screen, over, (40, 40));
        let window = rect(100, 100, 400, 400);
        assert_eq!(spot(window, &[]), Some((300, 300).into()));
        // Its middle is off the screen.
        assert_eq!(spot(rect(-300, 0, 400, 400), &[]), Some((50, 200).into()));
        // Its middle is covered: the free strip on the right is used.
        assert_eq!(
            spot(window, &[rect(50, 50, 350, 600)]),
            Some((450, 300).into())
        );
        // Too little shows, or nothing.
        assert_eq!(spot(window, &[rect(50, 50, 420, 600)]), None);
        assert_eq!(spot(window, &[rect(0, 0, 1000, 800)]), None);
        assert_eq!(spot(rect(2000, 0, 400, 400), &[]), None);
    }

    #[test]
    fn a_hole_between_several_windows_is_found() {
        let over = [
            rect(0, 0, 400, 100),
            rect(0, 300, 400, 100),
            rect(0, 0, 100, 400),
            rect(300, 0, 100, 400),
        ];
        assert_eq!(
            visible_spot(rect(0, 0, 400, 400), rect(0, 0, 1000, 800), &over, (40, 40)),
            Some((200, 200).into())
        );
    }
}
