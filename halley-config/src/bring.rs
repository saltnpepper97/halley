use crate::motion::{AnimationCurve, AnimationMotion, MotionStyle};
use crate::reader::Reader;

/// Fetching windows that are out of sight to where the user is working.
#[derive(Clone, Debug, PartialEq)]
pub struct Bring {
    /// Space between pictures.
    pub gap: i32,
    /// Share of the monitor left free on every side, from 0 to 0.4.
    pub margin: f32,
    /// Most of the monitor's height one picture may take, from 0 to 1.
    pub max_height: f32,
    pub radius: i32,
    pub border_width: i32,
    /// `None` uses the border colour of unfocused windows.
    pub border_color: Option<[f32; 3]>,
    /// The selected picture. `None` uses the border colour of focused windows.
    pub active_border_color: Option<[f32; 3]>,
    /// Pictures marked to come together. `None` uses the border colour of
    /// focused windows.
    pub marked_border_color: Option<[f32; 3]>,
    /// Whether every picture has its window's title under it.
    pub titles: bool,
    /// Whether the keys are listed at the bottom.
    pub hints: bool,
    /// How much of a window must show for it to be left out, from 0 to 1.
    pub in_view: f32,
    /// Space left between a window that was brought and the one beside it.
    pub landing_gap: i32,
    /// How far a brought window can be moved before it forgets where it came
    /// from, as a share of its own size.
    pub forget_distance: f32,
    /// The search field above the pictures.
    pub search_width: i32,
    /// `None` is a quarter larger than the usual text.
    pub search_text_size: Option<u16>,
    /// How large the field gets while typing, as a share of its usual size.
    pub search_grow: f32,
    /// How long it stays that large after the last letter.
    pub search_grow_ms: u32,
    /// Behind what matches in a title. `None` uses the accent.
    pub highlight_color: Option<[f32; 3]>,
    pub motion: AnimationMotion,
}

impl Default for Bring {
    fn default() -> Self {
        Self {
            gap: 28,
            margin: 0.06,
            max_height: 0.42,
            radius: 10,
            border_width: 3,
            border_color: None,
            active_border_color: None,
            marked_border_color: None,
            titles: true,
            hints: true,
            in_view: 0.35,
            landing_gap: 16,
            forget_distance: 0.5,
            search_width: 460,
            search_text_size: None,
            search_grow: 1.06,
            search_grow_ms: 500,
            highlight_color: None,
            motion: AnimationMotion::easing(260, AnimationCurve::EaseOutCubic),
        }
    }
}

pub(crate) fn parse_bring(config: &Reader) -> Bring {
    let defaults = Bring::default();
    let color = |key| {
        config.parsed(
            key,
            "a hex colour such as \"#d65d26\"",
            crate::color::parse_hex_rgb,
        )
    };
    Bring {
        gap: config.ranged("bring.gap", defaults.gap, 0..=256),
        margin: config.ranged("bring.margin", defaults.margin, 0.0..=0.4),
        max_height: config.ranged("bring.max-height", defaults.max_height, 0.05..=1.0),
        radius: config.ranged("bring.radius", defaults.radius, 0..=64),
        border_width: config.ranged("bring.border-width", defaults.border_width, 0..=16),
        border_color: color("bring.border-colour"),
        active_border_color: color("bring.active-border-colour"),
        marked_border_color: color("bring.marked-border-colour"),
        titles: config.get("bring.titles", defaults.titles),
        hints: config.get("bring.hints", defaults.hints),
        in_view: config.ranged("bring.in-view", defaults.in_view, 0.0..=1.0),
        landing_gap: config.ranged("bring.landing-gap", defaults.landing_gap, 0..=512),
        forget_distance: config.ranged(
            "bring.forget-distance",
            defaults.forget_distance,
            0.0..=100.0,
        ),
        search_width: config.ranged("bring.search-width", defaults.search_width, 120..=4000),
        search_text_size: config
            .optional_ranged::<u32>("bring.search-text-size", 6..=96)
            .and_then(|size| u16::try_from(size).ok()),
        search_grow: config.ranged("bring.search-grow", defaults.search_grow, 1.0..=1.5),
        search_grow_ms: config.ranged("bring.search-grow-ms", defaults.search_grow_ms, 0..=10_000),
        highlight_color: color("bring.highlight-colour"),
        motion: MotionStyle::read(config, "bring").motion(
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

    fn parse(src: &str) -> Bring {
        let src = format!("{src}keybinds:\nend\n");
        crate::parse_runtime_config(&RuneConfig::from_str(&src).unwrap())
            .unwrap()
            .bring
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        assert_eq!(parse("bring:\nend\n"), Bring::default());
    }

    #[test]
    fn reads_every_setting() {
        assert_eq!(
            parse(
                r##"
bring:
  gap 20
  margin 0.1
  max-height 0.5
  radius 4
  border-width 2
  border-colour "#000000"
  active-border-colour "#ffffff"
  marked-border-colour "#ff0000"
  titles false
  hints false
  in-view 0.5
  landing-gap 8
  forget-distance 1.5
  search-width 300
  search-text-size 20
  search-grow 1.2
  search-grow-ms 900
  highlight-colour "#ffffff"
  duration-ms 100
end
"##
            ),
            Bring {
                gap: 20,
                margin: 0.1,
                max_height: 0.5,
                radius: 4,
                border_width: 2,
                border_color: Some([0.0; 3]),
                active_border_color: Some([1.0; 3]),
                marked_border_color: Some([1.0, 0.0, 0.0]),
                titles: false,
                hints: false,
                in_view: 0.5,
                landing_gap: 8,
                forget_distance: 1.5,
                search_width: 300,
                search_text_size: Some(20),
                search_grow: 1.2,
                search_grow_ms: 900,
                highlight_color: Some([1.0; 3]),
                motion: AnimationMotion::easing(100, AnimationCurve::EaseOutCubic),
            }
        );
    }
}
