use crate::field::Vec2;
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
}
