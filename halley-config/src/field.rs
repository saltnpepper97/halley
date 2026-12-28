use crate::reader::Reader;
use crate::{OverlayColorMode, Zoom};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CloseRestorePan {
    Never,
    #[default]
    IfOffscreen,
    Always,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PinBadgeCorner {
    TopLeft,
    #[default]
    TopRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScreenCorner {
    TopLeft,
    TopRight,
    #[default]
    BottomLeft,
    BottomRight,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pins {
    pub corner: PinBadgeCorner,
    pub color: OverlayColorMode,
    pub background_color: OverlayColorMode,
    pub size: f32,
    /// Where the sign goes that says how many pinned windows are hidden.
    pub hidden_corner: ScreenCorner,
    /// Its distance from the edges of the free part of the monitor.
    pub hidden_margin: i32,
}

impl Default for Pins {
    fn default() -> Self {
        Self {
            corner: PinBadgeCorner::TopRight,
            // Halley orange (#e8773a), the colour the generated config writes.
            color: OverlayColorMode::Fixed {
                r: 232.0 / 255.0,
                g: 119.0 / 255.0,
                b: 58.0 / 255.0,
                a: 1.0,
            },
            background_color: OverlayColorMode::Auto,
            size: 1.0,
            hidden_corner: ScreenCorner::BottomLeft,
            hidden_margin: 12,
        }
    }
}

/// How the view follows a window dragged against a monitor's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgePan {
    pub enabled: bool,
    /// How long the window has to press against the edge first.
    pub delay_ms: u32,
    /// Screen pixels per second.
    pub speed: f32,
    /// How long it takes to get to that speed.
    pub ramp_ms: u32,
}

impl Default for EdgePan {
    fn default() -> Self {
        Self {
            enabled: true,
            delay_ms: 150,
            speed: 1400.0,
            ramp_ms: 500,
        }
    }
}

/// Moving a window with the keyboard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyMove {
    /// Whether the view goes along with a window at its edge.
    pub follow: bool,
    /// Whether a window glides while the key is held, instead of going step by
    /// step.
    pub glide: bool,
    /// How long the key has to be held first.
    pub delay_ms: u32,
    /// Screen pixels per second.
    pub speed: f32,
    /// How long it takes to get to that speed, and to stop again.
    pub ramp_ms: u32,
}

impl Default for KeyMove {
    fn default() -> Self {
        Self {
            follow: true,
            glide: true,
            delay_ms: 200,
            speed: 1400.0,
            ramp_ms: 120,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomFit {
    /// Screen pixels kept clear around the fitted windows.
    pub margin: f32,
    /// How far out it may look. Further than ordinary zoom, because it is a
    /// quick look rather than a place to work.
    pub min: f32,
}

impl Default for ZoomFit {
    fn default() -> Self {
        Self {
            margin: 48.0,
            min: 0.1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub gap: f32,
    /// How far one keyboard move or resize goes, in Field units.
    pub move_step: i32,
    pub resize_step: i32,
    /// The smallest size Halley asks a window to take when resizing it.
    pub min_window_width: i32,
    pub min_window_height: i32,
    pub edge_pan: EdgePan,
    pub key_move: KeyMove,
    pub zoom_fit: ZoomFit,
    pub pins: Pins,
    pub close_restore_focus: bool,
    pub close_restore_pan: CloseRestorePan,
    pub zoom: Zoom,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            gap: 20.0,
            move_step: 80,
            resize_step: 80,
            min_window_width: 96,
            min_window_height: 72,
            edge_pan: EdgePan::default(),
            key_move: KeyMove::default(),
            zoom_fit: ZoomFit::default(),
            pins: Pins::default(),
            close_restore_focus: true,
            close_restore_pan: CloseRestorePan::IfOffscreen,
            zoom: Zoom::default(),
        }
    }
}

pub(crate) fn parse_field(config: &Reader) -> Field {
    for unsupported in ["max", "smooth", "filter", "sharpen"] {
        config.reject(
            &format!("field.zoom.{unsupported}"),
            "is not supported; Halley's zoom is always smooth and stops at 100%",
        );
    }

    let defaults = Field::default();
    let pins = defaults.pins;
    let zoom = defaults.zoom;
    Field {
        gap: config.ranged("field.gap", defaults.gap, 0.0..=256.0),
        move_step: config.ranged("field.move-step", defaults.move_step, 1..=2000),
        resize_step: config.ranged("field.resize-step", defaults.resize_step, 1..=2000),
        min_window_width: config.ranged(
            "field.min-window-width",
            defaults.min_window_width,
            1..=2000,
        ),
        min_window_height: config.ranged(
            "field.min-window-height",
            defaults.min_window_height,
            1..=2000,
        ),
        edge_pan: EdgePan {
            enabled: config.get("field.edge-pan.enabled", defaults.edge_pan.enabled),
            delay_ms: config.ranged(
                "field.edge-pan.delay-ms",
                defaults.edge_pan.delay_ms,
                0..=10_000,
            ),
            speed: config.ranged(
                "field.edge-pan.speed",
                defaults.edge_pan.speed,
                1.0..=10_000.0,
            ),
            ramp_ms: config.ranged(
                "field.edge-pan.ramp-ms",
                defaults.edge_pan.ramp_ms,
                0..=10_000,
            ),
        },
        key_move: KeyMove {
            follow: config.get("field.key-move.follow", defaults.key_move.follow),
            glide: config.get("field.key-move.glide", defaults.key_move.glide),
            delay_ms: config.ranged(
                "field.key-move.delay-ms",
                defaults.key_move.delay_ms,
                0..=10_000,
            ),
            speed: config.ranged(
                "field.key-move.speed",
                defaults.key_move.speed,
                1.0..=10_000.0,
            ),
            ramp_ms: config.ranged(
                "field.key-move.ramp-ms",
                defaults.key_move.ramp_ms,
                0..=10_000,
            ),
        },
        zoom_fit: ZoomFit {
            margin: config.ranged(
                "field.zoom-fit.margin",
                defaults.zoom_fit.margin,
                0.0..=1000.0,
            ),
            min: config.ranged("field.zoom-fit.min", defaults.zoom_fit.min, 0.01..=1.0),
        },
        pins: Pins {
            corner: config.choice(
                "field.pins.corner",
                pins.corner,
                &[
                    ("top-left", PinBadgeCorner::TopLeft),
                    ("top-right", PinBadgeCorner::TopRight),
                    ("left", PinBadgeCorner::TopLeft),
                    ("right", PinBadgeCorner::TopRight),
                ],
            ),
            color: pin_color(config, "field.pins.colour", pins.color),
            background_color: pin_color(
                config,
                "field.pins.background-colour",
                pins.background_color,
            ),
            size: config.ranged("field.pins.size", pins.size, 0.5..=3.0),
            hidden_corner: config.choice(
                "field.pins.hidden-corner",
                pins.hidden_corner,
                &[
                    ("top-left", ScreenCorner::TopLeft),
                    ("top-right", ScreenCorner::TopRight),
                    ("bottom-left", ScreenCorner::BottomLeft),
                    ("bottom-right", ScreenCorner::BottomRight),
                ],
            ),
            hidden_margin: config.ranged("field.pins.hidden-margin", pins.hidden_margin, 0..=512),
        },
        close_restore_focus: config.get("field.close-restore-focus", defaults.close_restore_focus),
        close_restore_pan: config.choice(
            "field.close-restore-pan",
            defaults.close_restore_pan,
            &[
                ("never", CloseRestorePan::Never),
                ("if-offscreen", CloseRestorePan::IfOffscreen),
                ("always", CloseRestorePan::Always),
            ],
        ),
        zoom: Zoom {
            enabled: config.get("field.zoom.enabled", zoom.enabled),
            min: config.ranged("field.zoom.min", zoom.min, 0.05..=1.0),
            step: config.ranged("field.zoom.step", zoom.step, 1.001..=8.0),
            smooth_rate: config.ranged("field.zoom.smooth-rate", zoom.smooth_rate, 0.1..=120.0),
        },
    }
}

fn pin_color(config: &Reader, key: &str, default: OverlayColorMode) -> OverlayColorMode {
    config
        .parsed(
            key,
            "\"auto\", \"light\", \"dark\" or a hex colour",
            |text| OverlayColorMode::parse(text).filter(|mode| *mode != OverlayColorMode::System),
        )
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn reader(config: &RuneConfig) -> Reader {
        Reader::new(config).unwrap()
    }

    #[test]
    fn canonical_field_values_win_per_setting() {
        let config = RuneConfig::from_str(
            r#"
zoom:
  enabled false
  min 0.2
  step 1.5
end
field:
  gap-px 80.0
  gap 24.0
  close-restore-focus false
  close-restore-nodes true
  close-restore-pan "always"
  zoom:
    enabled true
    step 1.2
    smooth-rate 7.0
  end
end
"#,
        )
        .unwrap();

        assert_eq!(
            parse_field(&reader(&config)),
            Field {
                gap: 24.0,
                pins: Pins::default(),
                close_restore_focus: false,
                close_restore_pan: CloseRestorePan::Always,
                zoom: Zoom {
                    enabled: true,
                    min: 0.2,
                    step: 1.2,
                    smooth_rate: 7.0,
                },
                ..Field::default()
            }
        );
    }

    #[test]
    fn movement_settings_are_read_and_limited() {
        let config = RuneConfig::from_str(
            r#"
field:
  move-step 40
  resize-step 0
  min-window-width 200
  edge-pan:
    enabled false
    delay-ms 100
    ramp-ms 50
  end
  key-move:
    follow false
    glide false
    delay-ms 90
    speed 700
    ramp-ms 0
  end
  zoom-fit:
    margin 12
  end
end
"#,
        )
        .unwrap();

        let defaults = Field::default();
        assert_eq!(
            parse_field(&reader(&config)),
            Field {
                move_step: 40,
                resize_step: 1,
                min_window_width: 200,
                edge_pan: EdgePan {
                    enabled: false,
                    delay_ms: 100,
                    ramp_ms: 50,
                    ..defaults.edge_pan
                },
                key_move: KeyMove {
                    follow: false,
                    glide: false,
                    delay_ms: 90,
                    speed: 700.0,
                    ramp_ms: 0,
                },
                zoom_fit: ZoomFit {
                    margin: 12.0,
                    ..defaults.zoom_fit
                },
                ..defaults
            }
        );
    }

    #[test]
    fn legacy_zoom_and_gap_remain_compatible() {
        let config = RuneConfig::from_str(
            r#"
zoom:
  min 0.2
end
field:
  gap-px 18.0
end
"#,
        )
        .unwrap();
        let field = parse_field(&reader(&config));
        assert_eq!(field.gap, 18.0);
        assert_eq!(field.zoom.min, 0.2);
    }
}
