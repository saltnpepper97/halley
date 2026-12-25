use crate::motion::{AnimationCurve, AnimationMotion, MotionStyle};
use crate::reader::Reader;

/// The icons for windows out of sight that ask for attention. They stand beside
/// the sign for hidden pins, in the corner that is set for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Attention {
    pub enabled: bool,
    /// The most icons at once. Any others are only counted.
    pub max_icons: u32,
    /// Space between them.
    pub gap: i32,
    /// How long the mouse rests on one before it opens to show the title.
    pub hover_delay_ms: u32,
    /// The most letters of a title.
    pub title_length: u32,
    pub motion: AnimationMotion,
}

impl Default for Attention {
    fn default() -> Self {
        Self {
            enabled: true,
            max_icons: 5,
            gap: 8,
            hover_delay_ms: 400,
            title_length: 40,
            motion: AnimationMotion::easing(200, AnimationCurve::EaseOutCubic),
        }
    }
}

pub(crate) fn parse_attention(config: &Reader) -> Attention {
    let defaults = Attention::default();
    Attention {
        enabled: config.get("attention.enabled", defaults.enabled),
        max_icons: config.ranged("attention.max-icons", defaults.max_icons, 1..=20),
        gap: config.ranged("attention.gap", defaults.gap, 0..=64),
        hover_delay_ms: config.ranged(
            "attention.hover-delay-ms",
            defaults.hover_delay_ms,
            0..=10_000,
        ),
        title_length: config.ranged("attention.title-length", defaults.title_length, 1..=200),
        motion: MotionStyle::read(config, "attention").motion(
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

    fn parse(src: &str) -> Attention {
        let src = format!("{src}keybinds:\nend\n");
        crate::parse_runtime_config(&RuneConfig::from_str(&src).unwrap())
            .unwrap()
            .attention
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        assert_eq!(parse("attention:\nend\n"), Attention::default());
    }

    #[test]
    fn reads_every_setting() {
        assert_eq!(
            parse(
                "attention:\n  enabled false\n  max-icons 3\n  gap 4\n  hover-delay-ms 700\n  title-length 12\n  duration-ms 90\n  curve \"linear\"\nend\n"
            ),
            Attention {
                enabled: false,
                max_icons: 3,
                gap: 4,
                hover_delay_ms: 700,
                title_length: 12,
                motion: AnimationMotion::easing(90, AnimationCurve::Linear),
            }
        );
    }
}
