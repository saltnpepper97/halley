use crate::reader::Reader;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum BlurMethod {
    DualKawase,
    Gaussian,
    Box,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blur {
    pub overlays: bool,
    pub method: BlurMethod,
    pub radius: f32,
    pub passes: u32,
    pub saturation: f32,
    pub noise: f32,
}

/// Resolves whether Halley should add a full-window blur when the client did
/// not supply an explicit region. A false rule is handled by the caller before
/// protocol regions are read, because it suppresses client-requested blur too.
pub fn window_blur_enabled(rule_blur: Option<bool>, excluded: bool) -> bool {
    !excluded && rule_blur == Some(true)
}

impl Default for Blur {
    fn default() -> Self {
        Self {
            overlays: true,
            method: BlurMethod::DualKawase,
            radius: 24.0,
            passes: 3,
            saturation: 1.10,
            noise: 0.012,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLayer {
    pub enabled: bool,
    pub blur_radius: f32,
    pub spread: f32,
    pub offset_x: f32,
    pub offset_y: f32,
    pub color: ShadowColor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadows {
    pub window: ShadowLayer,
    pub overlay: ShadowLayer,
}

impl Default for Shadows {
    fn default() -> Self {
        Self {
            window: ShadowLayer {
                enabled: true,
                blur_radius: 8.0,
                spread: 0.0,
                offset_x: 0.0,
                offset_y: 5.0,
                color: rgba(0x05, 0x03, 0x05, 0x30),
            },
            overlay: ShadowLayer {
                enabled: true,
                blur_radius: 24.0,
                spread: 1.0,
                offset_x: 0.0,
                offset_y: 7.0,
                color: rgba(0x05, 0x03, 0x05, 0x38),
            },
        }
    }
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> ShadowColor {
    ShadowColor {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effects {
    pub blur: Blur,
    pub shadows: Shadows,
}

pub(crate) fn parse_effects(config: &Reader) -> Effects {
    for (key, instead) in [
        (
            "effects.blur.windows",
            "has been removed; use `rules.window-rule.blur` instead",
        ),
        (
            "effects.blur.layer-shell",
            "has been removed; use `rules.layer-rule.blur` instead",
        ),
        (
            "effects.blur.enabled",
            "has been removed; delete it, since `rules.window-rule.blur` and `rules.layer-rule.blur` turn blur on",
        ),
    ] {
        config.reject(key, instead);
    }
    let Effects { blur, shadows } = Effects::default();
    Effects {
        blur: Blur {
            overlays: config.get("effects.blur.overlays", blur.overlays),
            method: config.choice(
                "effects.blur.method",
                blur.method,
                &[
                    ("dual-kawase", BlurMethod::DualKawase),
                    ("gaussian", BlurMethod::Gaussian),
                    ("box", BlurMethod::Box),
                    ("kawase", BlurMethod::DualKawase),
                ],
            ),
            radius: config.ranged("effects.blur.radius", blur.radius, 0.0..=128.0),
            passes: config.ranged("effects.blur.passes", blur.passes, 1..=5),
            saturation: config.ranged("effects.blur.saturation", blur.saturation, 0.0..=4.0),
            noise: config.ranged("effects.blur.noise", blur.noise, 0.0..=0.25),
        },
        shadows: Shadows {
            window: parse_shadow_layer(config, "effects.shadows.window", shadows.window),
            overlay: parse_shadow_layer(config, "effects.shadows.overlay", shadows.overlay),
        },
    }
}

fn parse_shadow_layer(config: &Reader, path: &str, default: ShadowLayer) -> ShadowLayer {
    let key = |name: &str| format!("{path}.{name}");
    ShadowLayer {
        enabled: config.get(&key("enabled"), default.enabled),
        blur_radius: config.ranged(&key("blur-radius"), default.blur_radius, 0.0..=128.0),
        spread: config.ranged(&key("spread"), default.spread, 0.0..=64.0),
        offset_x: config.ranged(&key("offset-x"), default.offset_x, -256.0..=256.0),
        offset_y: config.ranged(&key("offset-y"), default.offset_y, -256.0..=256.0),
        color: config
            .parsed(
                &key("colour"),
                "a hex colour such as \"#05030530\"",
                crate::color::parse_hex,
            )
            .map(|crate::color::Rgba { r, g, b, a }| ShadowColor { r, g, b, a })
            .unwrap_or(default.color),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn reader(config: &RuneConfig) -> Reader {
        Reader::new(config).unwrap()
    }

    #[test]
    fn parses_and_bounds_blur_knobs() {
        let config = RuneConfig::from_str(
            r#"
effects:
  blur:
    overlays false
    method "dual-kawase"
    radius 30.0
    passes 9
    saturation 1.2
    noise 0.02
  end
end
"#,
        )
        .unwrap();
        let blur = parse_effects(&reader(&config)).blur;
        assert!(!blur.overlays);
        assert_eq!(blur.radius, 30.0);
        assert_eq!(blur.passes, 5);
        assert_eq!(blur.saturation, 1.2);
        assert_eq!(blur.noise, 0.02);
    }
}
