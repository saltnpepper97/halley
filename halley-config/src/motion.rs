//! How something gets from one state to another: over a time along a curve, or
//! like a spring. Every animation reads the same settings for it.

use std::ops::RangeInclusive;

use rune_cfg::ast::Value;

use crate::reader::{Reader, normal};

/// Where users define curves of their own.
const OWN_CURVES: &str = "animations.curves";

/// An easing curve from (0, 0) to (1, 1) with two control points, as in CSS.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier(pub f64, pub f64, pub f64, pub f64);

impl CubicBezier {
    pub fn ease(self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        let axis = |a: f64, b: f64, t: f64| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // x always grows with t, so halving the range always closes in on it.
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..40 {
            let middle = (low + high) / 2.0;
            if axis(self.0, self.2, middle) < x {
                low = middle;
            } else {
                high = middle;
            }
        }
        axis(self.1, self.3, (low + high) / 2.0)
    }

    /// `[x1, y1, x2, y2]`. Time cannot run backwards, so x stays from 0 to 1.
    fn read(value: &Value) -> Option<Self> {
        let Value::Array(points) = value else {
            return None;
        };
        let number = |value: &Value| match value {
            Value::Number(number) if number.is_finite() => Some(*number),
            _ => None,
        };
        let points = points.iter().map(number).collect::<Option<Vec<_>>>()?;
        let [x1, y1, x2, y2] = points[..] else {
            return None;
        };
        let time = 0.0..=1.0;
        (time.contains(&x1) && time.contains(&x2)).then_some(Self(x1, y1, x2, y2))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum AnimationCurve {
    #[default]
    Linear,
    EaseInOutCubic,
    EaseOutQuad,
    EaseOutCubic,
    EaseOutExpo,
    Elastic,
    Bezier(CubicBezier),
}

impl AnimationCurve {
    /// Quick, then slightly past the end and back.
    pub const SETTLE: Self = Self::Bezier(CubicBezier(0.2, 0.9, 0.3, 1.1));
}

const CURVES: &[(&str, AnimationCurve)] = &[
    ("linear", AnimationCurve::Linear),
    ("ease-in-out-cubic", AnimationCurve::EaseInOutCubic),
    ("ease-out-quad", AnimationCurve::EaseOutQuad),
    ("ease-out-cubic", AnimationCurve::EaseOutCubic),
    ("ease-out-expo", AnimationCurve::EaseOutExpo),
    ("elastic", AnimationCurve::Elastic),
    ("settle", AnimationCurve::SETTLE),
];

fn built_in(name: &str) -> Option<AnimationCurve> {
    CURVES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, curve)| *curve)
}

/// Check the curves users define, whether or not anything uses them.
pub(crate) fn check_own_curves(config: &Reader) {
    if config
        .peek(OWN_CURVES)
        .is_some_and(|value| !matches!(value, Value::Object(_)))
    {
        config.reject(
            OWN_CURVES,
            "is a block, written `curves:` with a curve on each line and `end`",
        );
    }
    for name in config.names_of(OWN_CURVES) {
        let key = format!("{OWN_CURVES}.{name}");
        if built_in(&name).is_some() {
            config.reject(&key, "is the name of a built-in curve; choose another");
        } else {
            config.checked(
                &key,
                "four numbers [x1, y1, x2, y2] with both x from 0 to 1",
                CubicBezier::read,
            );
        }
    }
}

fn read_curve(config: &Reader, key: &str) -> Option<AnimationCurve> {
    let own = config.names_of(OWN_CURVES);
    let names = CURVES
        .iter()
        .map(|(name, _)| *name)
        .chain(own.iter().map(String::as_str))
        .map(|name| format!("{name:?}"))
        .collect::<Vec<_>>()
        .join(", ");
    let expected = format!("{names} or four numbers [x1, y1, x2, y2] with both x from 0 to 1");
    config
        .checked(key, &expected, |value| {
            let Value::String(name) = value else {
                return Some(Some(AnimationCurve::Bezier(CubicBezier::read(value)?)));
            };
            let name = normal(&name.trim().to_ascii_lowercase());
            if let Some(curve) = built_in(&name) {
                return Some(Some(curve));
            }
            // One that is wrong itself is reported where it is defined.
            own.contains(&name).then(|| {
                let points = config.peek(&format!("{OWN_CURVES}.{name}"))?;
                CubicBezier::read(points).map(AnimationCurve::Bezier)
            })
        })
        .flatten()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EasingMotion {
    pub duration_ms: u32,
    pub curve: AnimationCurve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringMotion {
    pub damping_ratio: f64,
    pub stiffness: f64,
}

impl Default for SpringMotion {
    fn default() -> Self {
        Self {
            damping_ratio: 1.0,
            stiffness: 800.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnimationMotion {
    Easing(EasingMotion),
    Spring(SpringMotion),
}

impl AnimationMotion {
    /// There at once.
    pub const IMMEDIATE: Self = Self::easing(0, AnimationCurve::Linear);

    pub const fn easing(duration_ms: u32, curve: AnimationCurve) -> Self {
        Self::Easing(EasingMotion { duration_ms, curve })
    }

    /// The curve as control points, for a program that moves something along. Those
    /// that are not one cubic curve are given as near as can be, and a spring has
    /// none.
    pub fn control_points(self) -> Option<CubicBezier> {
        const THIRD: f64 = 1.0 / 3.0;
        let Self::Easing(easing) = self else {
            return None;
        };
        Some(match easing.curve {
            AnimationCurve::Linear => CubicBezier(THIRD, THIRD, 2.0 * THIRD, 2.0 * THIRD),
            AnimationCurve::EaseOutQuad => CubicBezier(THIRD, 2.0 * THIRD, 2.0 * THIRD, 1.0),
            AnimationCurve::EaseOutCubic => CubicBezier(THIRD, 1.0, 2.0 * THIRD, 1.0),
            AnimationCurve::Elastic => CubicBezier(THIRD, 4.42 * THIRD, 2.0 * THIRD, 1.0),
            AnimationCurve::EaseInOutCubic => CubicBezier(0.65, 0.0, 0.35, 1.0),
            AnimationCurve::EaseOutExpo => CubicBezier(0.16, 1.0, 0.3, 1.0),
            AnimationCurve::Bezier(bezier) => bezier,
        })
    }

    pub fn is_immediate(self) -> bool {
        matches!(self, Self::Easing(easing) if easing.duration_ms == 0)
    }

    /// The same way of moving in another time. A spring has its own.
    pub fn lasting(self, duration_ms: u32) -> Self {
        match self {
            Self::Easing(easing) => Self::easing(duration_ms, easing.curve),
            Self::Spring(_) => self,
        }
    }

    /// The motion settings in the block at `path`.
    pub(crate) fn parse(config: &Reader, path: &str, default: Self) -> Self {
        MotionStyle::read(config, path).motion(config, "duration-ms", 0..=u32::MAX, default)
    }
}

/// The motion settings of one block apart from how long it takes, since a block
/// can have several times.
pub(crate) struct MotionStyle {
    path: String,
    spring: Option<bool>,
    curve: Option<AnimationCurve>,
    damping_ratio: Option<f64>,
    stiffness: Option<f64>,
}

impl MotionStyle {
    /// Reads both kinds, so that settings for the one not in use are still
    /// known and checked.
    pub fn read(config: &Reader, path: &str) -> Self {
        let key = |name: &str| format!("{path}.{name}");
        Self {
            path: path.to_string(),
            spring: config.parsed(
                &key("motion"),
                "\"easing\" or \"spring\"",
                |text| match text.trim().to_ascii_lowercase().as_str() {
                    "easing" => Some(false),
                    "spring" => Some(true),
                    _ => None,
                },
            ),
            curve: read_curve(config, &key("curve")),
            damping_ratio: config.optional_ranged(&key("damping-ratio"), 0.1..=10.0),
            stiffness: config.optional_ranged(&key("stiffness"), 1.0..=100_000.0),
        }
    }

    /// Without `motion`, the default's kind stays and its own settings still
    /// apply.
    pub fn motion(
        &self,
        config: &Reader,
        duration: &str,
        limits: RangeInclusive<u32>,
        default: AnimationMotion,
    ) -> AnimationMotion {
        let (easing, spring) = match default {
            AnimationMotion::Easing(easing) => (easing, SpringMotion::default()),
            AnimationMotion::Spring(spring) => (
                EasingMotion {
                    duration_ms: 250,
                    curve: AnimationCurve::EaseOutCubic,
                },
                spring,
            ),
        };
        let key = format!("{}.{duration}", self.path);
        let duration_ms = config.ranged(&key, easing.duration_ms, limits);
        if self
            .spring
            .unwrap_or(matches!(default, AnimationMotion::Spring(_)))
        {
            AnimationMotion::Spring(SpringMotion {
                damping_ratio: self.damping_ratio.unwrap_or(spring.damping_ratio),
                stiffness: self.stiffness.unwrap_or(spring.stiffness),
            })
        } else {
            AnimationMotion::easing(duration_ms, self.curve.unwrap_or(easing.curve))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn read(src: &str) -> (AnimationMotion, Vec<String>) {
        let config = Reader::new(&RuneConfig::from_str(src).unwrap()).unwrap();
        check_own_curves(&config);
        let default = AnimationMotion::easing(250, AnimationCurve::EaseOutCubic);
        let motion = AnimationMotion::parse(&config, "tiling", default);
        let found = config.finish(None);
        let all = found.errors.iter().chain(&found.warnings);
        (motion, all.map(|problem| format!("{problem:?}")).collect())
    }

    fn curves(own: &str, used: &str) -> (AnimationMotion, Vec<String>) {
        read(&format!(
            "animations:\n  curves:\n    {own}\n  end\nend\ntiling:\n  curve {used}\nend\n"
        ))
    }

    #[test]
    fn curves_come_by_name_or_as_numbers() {
        let bouncy = AnimationMotion::easing(
            250,
            AnimationCurve::Bezier(CubicBezier(0.3, 1.5, 0.6, -0.5)),
        );
        let own = "My_Curve [0.3, 1.5, 0.6, -0.5]";
        for used in ["\"my-curve\"", "[0.3, 1.5, 0.6, -0.5]"] {
            let own = own.to_ascii_lowercase();
            assert_eq!(curves(&own, used), (bouncy, vec![]));
        }
        let settle = AnimationMotion::easing(250, AnimationCurve::SETTLE);
        assert_eq!(curves("", "\"settle\""), (settle, vec![]));
    }

    #[test]
    fn a_wrong_curve_is_reported_once_and_where_it_is() {
        for (own, used, place) in [
            (
                "odd [0.3, 1.5, 1.6, 1.0]",
                "\"odd\"",
                "animations.curves.odd",
            ),
            ("odd [0.3, 1.5]", "\"linear\"", "animations.curves.odd"),
            ("linear [0.1, 0.1, 0.1, 0.1]", "\"linear\"", "curves.linear"),
            ("odd [0.3, 1.5, 0.6, 1.0]", "\"od\"", "tiling.curve"),
            ("odd [0.3, 1.5, 0.6, 1.0]", "[1, 2]", "tiling.curve"),
        ] {
            let (_, problems) = curves(own, used);
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].contains(place), "{problems:?}");
        }
    }

    #[test]
    fn a_bezier_starts_and_ends_in_place_and_may_go_past() {
        let bezier = CubicBezier(0.34, 1.56, 0.64, 1.0);
        assert_eq!((bezier.ease(0.0), bezier.ease(1.0)), (0.0, 1.0));
        assert!(bezier.ease(0.6) > 1.0);
        let straight = CubicBezier(0.25, 0.25, 0.75, 0.75);
        assert!((straight.ease(0.3) - 0.3).abs() < 1e-9);
    }
}
