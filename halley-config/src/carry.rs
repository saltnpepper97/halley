use std::collections::BTreeMap;

use crate::motion::{AnimationCurve, AnimationMotion, MotionStyle};
use crate::reader::Reader;

/// The side of a monitor the drawer of carried windows is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CarrySide {
    Left,
    #[default]
    Right,
    Top,
    Bottom,
}

pub(crate) const CARRY_SIDES: &[(&str, CarrySide)] = &[
    ("left", CarrySide::Left),
    ("right", CarrySide::Right),
    ("top", CarrySide::Top),
    ("bottom", CarrySide::Bottom),
];

/// Picking windows up, taking them somewhere else and putting them down.
#[derive(Clone, Debug, PartialEq)]
pub struct Carry {
    pub side: CarrySide,
    /// Monitors that differ from `side`, set in their `view.output` block.
    pub sides: BTreeMap<String, CarrySide>,
    /// Most windows carried at once. A window and its dialogs count once.
    pub max_windows: u32,
    /// Most of a monitor's width the drawer may take, or of its height at the
    /// top and bottom, from 0 to 1.
    pub max_width: f32,
    pub thumbnail_width: i32,
    /// Space between thumbnails, and between them and the monitor's edge.
    pub gap: i32,
    pub radius: i32,
    pub border_width: i32,
    /// `None` uses the border colour of unfocused windows.
    pub border_color: Option<[f32; 3]>,
    /// The thumbnail under the mouse, selected or asking for attention.
    /// `None` uses the border colour of focused windows.
    pub active_border_color: Option<[f32; 3]>,
    /// The button that closes a carried window, on the thumbnail in use.
    pub close_button: bool,
    pub close_button_size: i32,
    /// Its colour under the mouse. `None` uses the error colour of overlays.
    pub close_button_hover_color: Option<[f32; 3]>,
    pub handle: bool,
    pub handle_width: i32,
    pub handle_length: i32,
    /// `None` uses the border colour of unfocused windows.
    pub handle_color: Option<[f32; 3]>,
    pub handle_opacity: f32,
    pub handle_active_opacity: f32,
    /// How close the mouse must be for the handle to brighten.
    pub handle_reach: i32,
    /// How long an app asking for attention shows the handle when `handle`
    /// is off.
    pub attention_seconds: u32,
    /// Picking up, putting down and tidying the drawer.
    pub motion: AnimationMotion,
    /// Opening and hiding the drawer.
    pub open_motion: AnimationMotion,
    /// How long a drawer that was hidden shows windows before they come out.
    pub launch_pause_ms: u32,
    /// How long a drawer that opened by itself stays open after the last window
    /// came out.
    pub linger_ms: u32,
    /// Space left under each titlebar when everything is put down at once.
    pub scatter_gap: i32,
}

impl Default for Carry {
    fn default() -> Self {
        Self {
            side: CarrySide::Right,
            sides: BTreeMap::new(),
            max_windows: 12,
            max_width: 0.2,
            thumbnail_width: 260,
            gap: 14,
            radius: 8,
            border_width: 3,
            border_color: None,
            active_border_color: None,
            close_button: true,
            close_button_size: 22,
            close_button_hover_color: None,
            handle: true,
            handle_width: 4,
            handle_length: 72,
            handle_color: None,
            handle_opacity: 0.4,
            handle_active_opacity: 0.95,
            handle_reach: 48,
            attention_seconds: 6,
            motion: AnimationMotion::easing(280, AnimationCurve::EaseOutCubic),
            open_motion: AnimationMotion::easing(140, AnimationCurve::EaseOutCubic),
            launch_pause_ms: 260,
            linger_ms: 1500,
            scatter_gap: 10,
        }
    }
}

impl Carry {
    pub fn side_on(&self, output: &str) -> CarrySide {
        self.sides.get(output).copied().unwrap_or(self.side)
    }
}

pub(crate) fn parse_carry(config: &Reader, sides: BTreeMap<String, CarrySide>) -> Carry {
    let defaults = Carry::default();
    let style = MotionStyle::read(config, "carry");
    let color = |key| {
        config.parsed(
            key,
            "a hex colour such as \"#d65d26\"",
            crate::color::parse_hex_rgb,
        )
    };
    Carry {
        side: config.choice("carry.side", defaults.side, CARRY_SIDES),
        sides,
        max_windows: config.ranged("carry.max-windows", defaults.max_windows, 1..=24),
        max_width: config.ranged("carry.max-width", defaults.max_width, 0.05..=0.5),
        thumbnail_width: config.ranged(
            "carry.thumbnail-width",
            defaults.thumbnail_width,
            48..=1024,
        ),
        gap: config.ranged("carry.gap", defaults.gap, 0..=128),
        radius: config.ranged("carry.radius", defaults.radius, 0..=64),
        border_width: config.ranged("carry.border-width", defaults.border_width, 0..=16),
        border_color: color("carry.border-colour"),
        active_border_color: color("carry.active-border-colour"),
        close_button: config.get("carry.close-button", defaults.close_button),
        close_button_size: config.ranged(
            "carry.close-button-size",
            defaults.close_button_size,
            12..=64,
        ),
        close_button_hover_color: color("carry.close-button-hover-colour"),
        handle: config.get("carry.handle", defaults.handle),
        handle_width: config.ranged("carry.handle-width", defaults.handle_width, 1..=32),
        handle_length: config.ranged("carry.handle-length", defaults.handle_length, 8..=1024),
        handle_color: color("carry.handle-colour"),
        handle_opacity: config.ranged("carry.handle-opacity", defaults.handle_opacity, 0.0..=1.0),
        handle_active_opacity: config.ranged(
            "carry.handle-active-opacity",
            defaults.handle_active_opacity,
            0.0..=1.0,
        ),
        handle_reach: config.ranged("carry.handle-reach", defaults.handle_reach, 1..=512),
        attention_seconds: config.ranged(
            "carry.attention-seconds",
            defaults.attention_seconds,
            1..=600,
        ),
        motion: style.motion(config, "duration-ms", 0..=2000, defaults.motion),
        open_motion: style.motion(config, "open-duration-ms", 0..=2000, defaults.open_motion),
        launch_pause_ms: config.ranged("carry.launch-pause-ms", defaults.launch_pause_ms, 0..=5000),
        linger_ms: config.ranged("carry.linger-ms", defaults.linger_ms, 0..=30_000),
        scatter_gap: config.ranged("carry.scatter-gap", defaults.scatter_gap, 0..=256),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn parse(src: &str) -> Carry {
        let src = format!("{src}keybinds:\nend\n");
        crate::parse_runtime_config(&RuneConfig::from_str(&src).unwrap())
            .unwrap()
            .carry
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        assert_eq!(parse("carry:\nend\n"), Carry::default());
    }

    #[test]
    fn reads_every_setting() {
        assert_eq!(
            parse(
                r##"
carry:
  side "left"
  max-windows 6
  max-width 0.3
  thumbnail-width 300
  gap 20
  radius 0
  border-width 1
  border-colour "#ff0000"
  active-border-colour "#00ff00"
  close-button false
  close-button-size 30
  close-button-hover-colour "#ff00ff"
  handle false
  handle-width 6
  handle-length 100
  handle-colour "#0000ff"
  handle-opacity 0.2
  handle-active-opacity 0.8
  handle-reach 30
  attention-seconds 3
  duration-ms 100
  open-duration-ms 50
  launch-pause-ms 0
  linger-ms 700
  scatter-gap 4
end
"##
            ),
            Carry {
                side: CarrySide::Left,
                sides: BTreeMap::new(),
                max_windows: 6,
                max_width: 0.3,
                thumbnail_width: 300,
                gap: 20,
                radius: 0,
                border_width: 1,
                border_color: Some([1.0, 0.0, 0.0]),
                active_border_color: Some([0.0, 1.0, 0.0]),
                close_button: false,
                close_button_size: 30,
                close_button_hover_color: Some([1.0, 0.0, 1.0]),
                handle: false,
                handle_width: 6,
                handle_length: 100,
                handle_color: Some([0.0, 0.0, 1.0]),
                handle_opacity: 0.2,
                handle_active_opacity: 0.8,
                handle_reach: 30,
                attention_seconds: 3,
                motion: AnimationMotion::easing(100, AnimationCurve::EaseOutCubic),
                open_motion: AnimationMotion::easing(50, AnimationCurve::EaseOutCubic),
                launch_pause_ms: 0,
                linger_ms: 700,
                scatter_gap: 4,
            }
        );
    }

    #[test]
    fn a_monitor_can_have_the_drawer_on_any_side() {
        for (name, side) in CARRY_SIDES {
            let carry = parse(&format!(
                "view:\n  output:\n    name \"DP-2\"\n    carry-side \"{name}\"\n  end\nend\n"
            ));
            assert_eq!(carry.side_on("DP-1"), CarrySide::Right);
            assert_eq!(carry.side_on("DP-2"), *side);
            assert_eq!(
                parse(&format!("carry:\n  side \"{name}\"\nend\n")).side,
                *side
            );
        }
    }
}
