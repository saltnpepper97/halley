//! Effective monitor coordinates shared by startup and runtime output changes.
//!
//! XWayland's root begins at zero. Shift the complete active layout together
//! when a configured output is left of or above that origin, rather than
//! clamping individual outputs and destroying their relative placement.

use smithay::utils::{Logical, Physical, Point, Rectangle, Size, Transform};

/// One monitor to place: its logical size, and its position if the config
/// gives one.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Monitor {
    pub offset: Option<(i32, i32)>,
    pub size: Size<i32, Logical>,
}

impl Monitor {
    pub(crate) fn new(
        offset: Option<(i32, i32)>,
        mode: Size<i32, Physical>,
        transform: Transform,
        scale: f64,
    ) -> Self {
        // The same rounding as `Space::output_geometry`, so neighbours touch.
        let size = transform
            .transform_size(mode)
            .to_f64()
            .to_logical(scale)
            .to_i32_ceil();
        Self { offset, size }
    }
}

/// Effective positions for every monitor, in order. Configured positions are
/// kept relative to each other. The rest go to the origin if it is free, and
/// otherwise to the right of the rightmost monitor with their tops level, so
/// a monitor nobody positioned never lies on top of another.
pub(crate) fn arrange(monitors: &[Monitor]) -> Result<Vec<Point<i32, Logical>>, String> {
    let mut placed = monitors
        .iter()
        .filter_map(|monitor| Some(Rectangle::new(monitor.offset?.into(), monitor.size)))
        .collect::<Vec<_>>();
    let locations = monitors
        .iter()
        .map(|monitor| {
            if let Some(offset) = monitor.offset {
                return offset.into();
            }
            let origin = Rectangle::from_size(monitor.size);
            let location = if placed.iter().any(|other| overlap(origin, *other)) {
                placed
                    .iter()
                    .map(|other| (other.loc.x.saturating_add(other.size.w), other.loc.y))
                    .max_by_key(|(right, _)| *right)
                    .unwrap_or_default()
                    .into()
            } else {
                origin.loc
            };
            placed.push(Rectangle::new(location, monitor.size));
            location
        })
        .collect::<Vec<Point<i32, Logical>>>();
    let origin = LayoutOrigin::for_locations(locations.iter().copied());
    locations
        .into_iter()
        .map(|location| origin.effective(location))
        .collect()
}

/// Whether two monitors share any area. Widened, because a configured offset
/// may be anywhere in the `i32` range.
fn overlap(a: Rectangle<i32, Logical>, b: Rectangle<i32, Logical>) -> bool {
    let crosses = |a: i32, a_len: i32, b: i32, b_len: i32| {
        i64::from(a) < i64::from(b) + i64::from(b_len)
            && i64::from(b) < i64::from(a) + i64::from(a_len)
    };
    crosses(a.loc.x, a.size.w, b.loc.x, b.size.w) && crosses(a.loc.y, a.size.h, b.loc.y, b.size.h)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct LayoutOrigin(Point<i32, Logical>);

impl LayoutOrigin {
    pub(crate) fn for_locations(locations: impl IntoIterator<Item = Point<i32, Logical>>) -> Self {
        Self(locations.into_iter().fold((0, 0).into(), |origin, point| {
            (origin.x.min(point.x), origin.y.min(point.y)).into()
        }))
    }

    pub(crate) fn effective(
        self,
        configured: Point<i32, Logical>,
    ) -> Result<Point<i32, Logical>, String> {
        let x = configured.x.checked_sub(self.0.x);
        let y = configured.y.checked_sub(self.0.y);
        Ok((
            x.ok_or("normalized output X exceeds the coordinate range")?,
            y.ok_or("normalized output Y exceeds the coordinate range")?,
        )
            .into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn normalize(points: &[(i32, i32)]) -> Vec<Point<i32, Logical>> {
        let points = points.iter().copied().map(Point::from).collect::<Vec<_>>();
        let origin = LayoutOrigin::for_locations(points.iter().copied());
        points
            .into_iter()
            .map(|point| origin.effective(point).unwrap())
            .collect()
    }

    type Pair = (i32, i32);

    fn arranged(monitors: &[(Option<Pair>, Pair)]) -> Vec<Pair> {
        let monitors = monitors
            .iter()
            .map(|&(offset, size)| Monitor::new(offset, size.into(), Transform::Normal, 1.0))
            .collect::<Vec<_>>();
        arrange(&monitors)
            .unwrap()
            .into_iter()
            .map(|point| (point.x, point.y))
            .collect()
    }

    #[test]
    fn monitors_without_positions_go_side_by_side() {
        assert_eq!(
            arranged(&[
                (None, (2560, 1440)),
                (None, (1920, 1200)),
                (None, (1024, 768))
            ]),
            [(0, 0), (2560, 0), (4480, 0)]
        );
    }

    #[test]
    fn configured_positions_win_and_the_rest_fit_around_them() {
        // The configured one leaves the origin free.
        assert_eq!(
            arranged(&[(None, (2560, 1440)), (Some((2560, 200)), (1920, 1200))]),
            [(0, 0), (2560, 200)]
        );
        // It takes the origin, although it is listed second.
        assert_eq!(
            arranged(&[(None, (2560, 1440)), (Some((0, 0)), (1920, 1200))]),
            [(1920, 0), (0, 0)]
        );
        // Left of the origin, so the whole layout shifts together.
        assert_eq!(
            arranged(&[(None, (2560, 1440)), (Some((-1920, 0)), (1920, 1200))]),
            [(1920, 0), (0, 0)]
        );
        // Overlapping on purpose is the user's choice.
        assert_eq!(
            arranged(&[(Some((0, 0)), (2560, 1440)), (Some((0, 0)), (1920, 1200))]),
            [(0, 0), (0, 0)]
        );
    }

    #[test]
    fn neighbours_touch_after_scaling_and_rotation() {
        let scaled = Monitor::new(None, (3840, 2160).into(), Transform::Normal, 1.5);
        let turned = Monitor::new(None, (1920, 1200).into(), Transform::_90, 1.0);
        let last = Monitor::new(None, (1024, 768).into(), Transform::Normal, 1.0);
        assert_eq!(
            arrange(&[scaled, turned, last]).unwrap(),
            [(0, 0).into(), (2560, 0).into(), (3760, 0).into()]
        );
    }

    #[test]
    fn left_monitor_and_game_share_one_nonnegative_origin() {
        assert_eq!(
            normalize(&[(-1024, 0), (0, 0)]),
            vec![(0, 0).into(), (1024, 0).into()]
        );
    }

    #[test]
    fn above_left_and_gaps_keep_their_relative_positions() {
        assert_eq!(
            normalize(&[(-1200, -900), (200, 100)]),
            vec![(0, 0).into(), (1400, 1000).into()]
        );
    }

    #[test]
    fn existing_nonnegative_coordinates_do_not_move() {
        assert_eq!(
            normalize(&[(100, 80), (2660, 80)]),
            vec![(100, 80).into(), (2660, 80).into()]
        );
    }

    #[test]
    fn effective_coordinates_are_idempotent() {
        let once = normalize(&[(-1024, -768), (0, 0)]);
        let origin = LayoutOrigin::for_locations(once.iter().copied());
        assert_eq!(
            once.iter()
                .map(|&point| origin.effective(point).unwrap())
                .collect::<Vec<_>>(),
            once
        );
    }

    #[test]
    fn overflowing_layout_is_rejected_without_saturating_positions() {
        let origin = LayoutOrigin::for_locations([(-1, 0).into(), (i32::MAX, 0).into()]);
        assert!(origin.effective((i32::MAX, 0).into()).is_err());
    }

    #[test]
    fn most_negative_single_position_can_be_rebased_exactly() {
        assert_eq!(normalize(&[(i32::MIN, i32::MIN)]), vec![(0, 0).into()]);
    }
}
