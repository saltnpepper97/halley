use crate::motion::{AnimationCurve, AnimationMotion, MotionStyle};
use crate::reader::Reader;

/// The overview a shell asks for: the desktop shrinks into a frame, with room
/// around it for the shell's cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overview {
    /// The space around the frame.
    pub background_color: [f32; 3],
    /// How round the corners of the frame are.
    pub radius: i32,
    /// Whether every monitor shrinks, or only the one in use.
    pub every_monitor: bool,
    /// The smallest the desktop gets, however much room is asked for.
    pub min_scale: f32,
    pub motion: AnimationMotion,
}

impl Default for Overview {
    fn default() -> Self {
        Self {
            background_color: [20.0 / 255.0, 20.0 / 255.0, 22.0 / 255.0],
            radius: 16,
            every_monitor: false,
            min_scale: 0.3,
            motion: AnimationMotion::easing(300, AnimationCurve::EaseOutCubic),
        }
    }
}

pub(crate) fn parse_overview(config: &Reader) -> Overview {
    let defaults = Overview::default();
    Overview {
        background_color: config.rgb("overview.background-colour", defaults.background_color),
        radius: config.ranged("overview.radius", defaults.radius, 0..=200),
        every_monitor: config.get("overview.every-monitor", defaults.every_monitor),
        min_scale: config.ranged("overview.min-scale", defaults.min_scale, 0.1..=1.0),
        motion: MotionStyle::read(config, "overview").motion(
            config,
            "duration-ms",
            0..=2000,
            defaults.motion,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn parse(src: &str) -> Overview {
        let config = RuneConfig::from_str(src).unwrap();
        parse_overview(&Reader::new(&config).unwrap())
    }

    #[test]
    fn every_setting_is_read_and_the_rest_keep_their_defaults() {
        assert_eq!(parse("overview:\nend\n"), Overview::default());
        assert_eq!(
            parse(
                "overview:\n  background-colour \"#ff0000\"\n  radius 0\n  every-monitor true\n  \
                 min-scale 0.5\n  duration-ms 100\nend\n"
            ),
            Overview {
                background_color: [1.0, 0.0, 0.0],
                radius: 0,
                every_monitor: true,
                min_scale: 0.5,
                motion: AnimationMotion::easing(100, AnimationCurve::EaseOutCubic),
            }
        );
    }
}
