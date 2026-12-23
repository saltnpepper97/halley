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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pins {
    pub corner: PinBadgeCorner,
    pub color: OverlayColorMode,
    pub background_color: OverlayColorMode,
    pub size: f32,
}

impl Default for Pins {
    fn default() -> Self {
        Self {
            corner: PinBadgeCorner::TopRight,
            // Halley orange (#d65d26), the colour the generated config writes.
            color: OverlayColorMode::Fixed {
                r: 214.0 / 255.0,
                g: 93.0 / 255.0,
                b: 38.0 / 255.0,
                a: 1.0,
            },
            background_color: OverlayColorMode::Auto,
            size: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub gap: f32,
    pub pins: Pins,
    pub close_restore_focus: bool,
    pub close_restore_pan: CloseRestorePan,
    pub zoom: Zoom,
}

impl Default for Field {
    fn default() -> Self {
        Self {
            gap: 20.0,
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
