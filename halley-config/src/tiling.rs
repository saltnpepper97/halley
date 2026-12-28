use crate::motion::{AnimationCurve, AnimationMotion, MotionStyle};
use crate::reader::Reader;

/// Windows that share a monitor's space without overlapping, for as long as
/// tiling is on for a workspace.
#[derive(Clone, Debug, PartialEq)]
pub struct Tiling {
    /// Space between tiles. `None` uses `field.gap`.
    pub gap: Option<i32>,
    /// The most tiles on a workspace. Further windows float.
    pub max_tiles: u32,
    /// A window only takes a tile while none gets smaller than this.
    pub min_width: i32,
    pub min_height: i32,
    /// How much of a window must show for it to become a tile when tiling is
    /// turned on, from 0 to 1.
    pub visible: f32,
    /// How much of the monitor's width and height a window that opened as a tile
    /// gets when it floats for the first time, from 0 to 1.
    pub float_size: f32,
    /// Whether the view stays on the tiles instead of panning and zooming.
    pub lock_view: bool,
    /// Whether tiles fade away behind a maximized or fullscreen window.
    pub hide_covered: bool,
    /// Their size once they are gone, and that of a window dropped behind them.
    pub covered_scale: f32,
    /// Whether a sign in a corner counts the windows behind the tiles.
    pub behind_sign: bool,
    /// How close to the edge of the monitor a tile is let go to take that
    /// whole side, in screen pixels.
    pub edge_distance: u32,
    /// The outline of where a dragged window goes.
    pub outline_width: i32,
    /// `None` uses the border colour of focused windows.
    pub outline_color: Option<[f32; 3]>,
    /// How strongly the outline is filled in, from 0 to 1.
    pub outline_fill: f32,
    /// The handle in the middle of a gap. A length of 0 hides it.
    pub handle_length: i32,
    pub handle_width: i32,
    /// `None` uses the border colour of focused windows.
    pub handle_color: Option<[f32; 3]>,
    pub motion: AnimationMotion,
}

impl Default for Tiling {
    fn default() -> Self {
        Self {
            gap: None,
            max_tiles: 12,
            min_width: 440,
            min_height: 300,
            visible: 0.15,
            float_size: 0.6,
            lock_view: true,
            hide_covered: true,
            covered_scale: 0.9,
            behind_sign: true,
            edge_distance: 24,
            outline_width: 3,
            outline_color: None,
            outline_fill: 0.15,
            handle_length: 48,
            handle_width: 4,
            handle_color: None,
            motion: AnimationMotion::easing(220, AnimationCurve::EaseOutCubic),
        }
    }
}

pub(crate) fn parse_tiling(config: &Reader) -> Tiling {
    let defaults = Tiling::default();
    let color = |key| {
        config.parsed(
            key,
            "a hex colour such as \"#d65d26\"",
            crate::color::parse_hex_rgb,
        )
    };
    Tiling {
        gap: config.optional_ranged("tiling.gap", 0..=256),
        max_tiles: config.ranged("tiling.max-tiles", defaults.max_tiles, 1..=20),
        min_width: config.ranged("tiling.min-width", defaults.min_width, 1..=10_000),
        min_height: config.ranged("tiling.min-height", defaults.min_height, 1..=10_000),
        visible: config.ranged("tiling.visible", defaults.visible, 0.0..=1.0),
        float_size: config.ranged("tiling.float-size", defaults.float_size, 0.1..=1.0),
        lock_view: config.get("tiling.lock-view", defaults.lock_view),
        hide_covered: config.get("tiling.hide-covered", defaults.hide_covered),
        covered_scale: config.ranged("tiling.covered-scale", defaults.covered_scale, 0.2..=1.0),
        behind_sign: config.get("tiling.behind-sign", defaults.behind_sign),
        edge_distance: config.ranged("tiling.edge-distance", defaults.edge_distance, 0..=400),
        outline_width: config.ranged("tiling.outline-width", defaults.outline_width, 0..=16),
        outline_color: color("tiling.outline-colour"),
        outline_fill: config.ranged("tiling.outline-fill", defaults.outline_fill, 0.0..=1.0),
        handle_length: config.ranged("tiling.handle-length", defaults.handle_length, 0..=1000),
        handle_width: config.ranged("tiling.handle-width", defaults.handle_width, 1..=64),
        handle_color: color("tiling.handle-colour"),
        motion: MotionStyle::read(config, "tiling").motion(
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

    fn parse(src: &str) -> Tiling {
        let src = format!("{src}keybinds:\nend\n");
        crate::parse_runtime_config(&RuneConfig::from_str(&src).unwrap())
            .unwrap()
            .tiling
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        assert_eq!(parse("tiling:\nend\n"), Tiling::default());
    }

    #[test]
    fn reads_every_setting() {
        assert_eq!(
            parse(
                r##"
tiling:
  gap 6
  max-tiles 4
  min-width 640
  min-height 400
  visible 0.25
  float-size 0.5
  lock-view false
  hide-covered false
  covered-scale 0.5
  behind-sign false
  edge-distance 40
  outline-width 2
  outline-colour "#ffffff"
  outline-fill 0.5
  handle-length 60
  handle-width 6
  handle-colour "#000000"
  duration-ms 100
end
"##
            ),
            Tiling {
                gap: Some(6),
                max_tiles: 4,
                min_width: 640,
                min_height: 400,
                visible: 0.25,
                float_size: 0.5,
                lock_view: false,
                hide_covered: false,
                covered_scale: 0.5,
                behind_sign: false,
                edge_distance: 40,
                outline_width: 2,
                outline_color: Some([1.0; 3]),
                outline_fill: 0.5,
                handle_length: 60,
                handle_width: 6,
                handle_color: Some([0.0; 3]),
                motion: AnimationMotion::easing(100, AnimationCurve::EaseOutCubic),
            }
        );
    }
}
