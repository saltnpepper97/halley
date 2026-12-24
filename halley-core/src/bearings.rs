use crate::field::{Field, Vec2, WindowId};
use crate::viewport::Viewport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bearing {
    N,
    NE,
    E,
    SE,
    S,
    SW,
    W,
    NW,
}

impl Bearing {
    pub fn from_delta(d: Vec2) -> Self {
        // Angle in radians, -pi..pi, where 0 is +x (east)
        let a = d.y.atan2(d.x);

        // Split circle into 8 equal wedges (pi/4 each).
        // We map wedges so the result is intuitive in screen terms with y-down.
        //
        // E:  -22.5°..+22.5°
        // SE: +22.5°..+67.5°
        // S:  +67.5°..+112.5°
        // SW: +112.5°..+157.5°
        // W:  else near +/-180°
        // NW: -157.5°..-112.5°
        // N:  -112.5°..-67.5°
        // NE: -67.5°..-22.5°
        const PI: f32 = std::f32::consts::PI;
        const P8: f32 = PI / 8.0;

        if (-P8..=P8).contains(&a) {
            Bearing::E
        } else if (P8..=3.0 * P8).contains(&a) {
            Bearing::SE
        } else if (3.0 * P8..=5.0 * P8).contains(&a) {
            Bearing::S
        } else if (5.0 * P8..=7.0 * P8).contains(&a) {
            Bearing::SW
        } else if (-3.0 * P8..=-P8).contains(&a) {
            Bearing::NE
        } else if (-5.0 * P8..=-3.0 * P8).contains(&a) {
            Bearing::N
        } else if (-7.0 * P8..=-5.0 * P8).contains(&a) {
            Bearing::NW
        } else {
            Bearing::W
        }
    }
}

/// Bearings for all experience-visible windows that are off-screen.
/// Returns (WindowId, Bearing).
pub fn bearings_for_visible_windows(field: &Field, vp: &Viewport) -> Vec<(WindowId, Bearing)> {
    field
        .windows()
        .keys()
        .copied()
        .filter(|&id| field.is_visible(id))
        .filter_map(|id| {
            let n = field.window(id)?;
            let b = bearing_to_point(vp, n.pos)?;
            Some((id, b))
        })
        .collect()
}

/// Bearings for all experience-visible *anchor* windows that are off-screen.
/// Returns (WindowId, Bearing).
///
/// Anchors do NOT bypass visibility rules. If a window is
/// explicitly hidden or detached, it is not in the experience layer and
/// should not appear in Bearings.
pub fn bearings_for_anchors(field: &Field, vp: &Viewport) -> Vec<(WindowId, Bearing)> {
    field
        .windows()
        .iter()
        .filter_map(|(&id, n)| {
            if !field.is_visible(id) {
                return None;
            }
            if !n.anchor {
                return None;
            }
            let b = bearing_to_point(vp, n.pos)?;
            Some((id, b))
        })
        .collect()
}

/// Returns the bearing direction from the viewport center to `point`,
/// but only if the point is off-screen.
pub fn bearing_to_point(vp: &Viewport, point: Vec2) -> Option<Bearing> {
    let r = vp.rect();
    if r.contains(point) {
        return None;
    }

    let d = Vec2 {
        x: point.x - vp.center.x,
        y: point.y - vp.center.y,
    };

    Some(Bearing::from_delta(d))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Vec2;

    #[test]
    fn inside_viewport_returns_none() {
        let vp = Viewport::new(Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 100.0, y: 100.0 });
        assert_eq!(bearing_to_point(&vp, Vec2 { x: 10.0, y: 10.0 }), None);
    }

    #[test]
    fn cardinal_and_diagonal_directions() {
        let vp = Viewport::new(Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 100.0, y: 100.0 });
        for (x, y, expected) in [
            (1000.0, 0.0, Bearing::E),
            (-1000.0, 0.0, Bearing::W),
            (0.0, 1000.0, Bearing::S),
            (0.0, -1000.0, Bearing::N),
            (1000.0, 1000.0, Bearing::SE),
            (-1000.0, 1000.0, Bearing::SW),
            (1000.0, -1000.0, Bearing::NE),
            (-1000.0, -1000.0, Bearing::NW),
        ] {
            assert_eq!(
                bearing_to_point(&vp, Vec2 { x, y }),
                Some(expected),
                "({x}, {y})"
            );
        }
    }

    #[test]
    fn bearings_skip_hidden_windows() {
        use crate::field::{Field, Vec2};

        let mut field = Field::new();
        let a = field.spawn_surface("A", Vec2 { x: 1000.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let b = field.spawn_surface("B", Vec2 { x: -1000.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        assert!(field.set_hidden(b, true));

        let vp = Viewport::new(Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 100.0, y: 100.0 });

        let bs = bearings_for_visible_windows(&field, &vp);

        assert_eq!(bs.len(), 1);
        assert_eq!(bs[0].0, a);
        assert_eq!(bs[0].1, Bearing::E);
    }

    #[test]
    fn bearings_for_anchors_only_includes_anchors() {
        use crate::field::{Field, Vec2};

        let mut field = Field::new();
        let a = field.spawn_surface("A", Vec2 { x: 1000.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let b = field.spawn_surface("B", Vec2 { x: -1000.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        assert!(field.set_anchor(b, true));

        let vp = Viewport::new(Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 100.0, y: 100.0 });

        let bs = bearings_for_anchors(&field, &vp);

        assert_eq!(bs.len(), 1);
        assert_eq!(bs[0].0, b);
        assert_eq!(bs[0].1, Bearing::W);

        // ensure non-anchor isn't included
        assert_ne!(a, b);
    }

    #[test]
    fn bearings_for_anchors_skips_hidden_anchors() {
        use crate::field::{Field, Vec2};

        let mut field = Field::new();
        let a = field.spawn_surface("A", Vec2 { x: 1000.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        assert!(field.set_anchor(a, true));
        assert!(field.set_hidden(a, true));

        let vp = Viewport::new(Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 100.0, y: 100.0 });

        let bs = bearings_for_anchors(&field, &vp);
        assert!(bs.is_empty());
    }
}
