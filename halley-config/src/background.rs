use crate::reader::{Reader, Setting};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BackgroundMode {
    #[default]
    None,
    Classic,
    FieldShader,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BackgroundFit {
    #[default]
    Cover,
    Contain,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackgroundColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Background {
    pub mode: BackgroundMode,
    pub path: String,
    pub shader: String,
    pub fit: BackgroundFit,
    pub intensity: f32,
    pub animated: bool,
    pub color: BackgroundColor,
    pub accent_color: BackgroundColor,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            mode: BackgroundMode::None,
            path: String::new(),
            shader: "space".to_string(),
            fit: BackgroundFit::Cover,
            intensity: 1.0,
            animated: false,
            color: BackgroundColor {
                r: 0x18 as f32 / 255.0,
                g: 0x1a as f32 / 255.0,
                b: 0x26 as f32 / 255.0,
            },
            accent_color: BackgroundColor {
                r: 0x8f as f32 / 255.0,
                g: 0xa8 as f32 / 255.0,
                b: 0xd8 as f32 / 255.0,
            },
        }
    }
}

pub(crate) fn parse_background(config: &Reader) -> Background {
    let defaults = Background::default();
    Background {
        mode: config.choice(
            "wallpaper.mode",
            defaults.mode,
            &[
                ("none", BackgroundMode::None),
                ("classic", BackgroundMode::Classic),
                ("field-shader", BackgroundMode::FieldShader),
            ],
        ),
        path: config.get("wallpaper.path", defaults.path),
        shader: config.get("wallpaper.shader", defaults.shader),
        fit: config.choice(
            "wallpaper.fit",
            defaults.fit,
            &[
                ("cover", BackgroundFit::Cover),
                ("contain", BackgroundFit::Contain),
                ("stretch", BackgroundFit::Stretch),
            ],
        ),
        intensity: config
            .checked("wallpaper.intensity", "a number, 0 or more", |value| {
                f32::read(value).filter(|intensity| *intensity >= 0.0)
            })
            .unwrap_or(defaults.intensity),
        animated: config.get("wallpaper.animated", defaults.animated),
        color: color(config, "wallpaper.colour", defaults.color),
        accent_color: color(config, "wallpaper.accent-colour", defaults.accent_color),
    }
}

fn color(config: &Reader, key: &str, default: BackgroundColor) -> BackgroundColor {
    let [r, g, b] = config.rgb(key, [default.r, default.g, default.b]);
    BackgroundColor { r, g, b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn reader(config: &RuneConfig) -> Reader {
        Reader::new(config).unwrap()
    }

    #[test]
    fn parses_canonical_wallpaper_section() {
        let config = RuneConfig::from_str(
            r##"
wallpaper:
  mode "field_shader"
  shader "space"
  fit "contain"
  colour "#202233"
  accent-color "#9db7ee"
  intensity 1.35
  animated true
end
"##,
        )
        .unwrap();
        let background = parse_background(&reader(&config));
        assert_eq!(background.mode, BackgroundMode::FieldShader);
        assert_eq!(background.fit, BackgroundFit::Contain);
        assert_eq!(background.color.r, 0x20 as f32 / 255.0);
        assert_eq!(background.accent_color.b, 0xee as f32 / 255.0);
        assert_eq!(background.intensity, 1.35);
        assert!(background.animated);
    }

    #[test]
    fn accepts_legacy_background_and_gesso_aliases() {
        let background = RuneConfig::from_str("background:\n  mode \"classic\"\nend\n").unwrap();
        assert_eq!(
            parse_background(&reader(&background)).mode,
            BackgroundMode::Classic
        );

        let gesso = RuneConfig::from_str("gesso:\n  mode \"field_shader\"\nend\n").unwrap();
        assert_eq!(
            parse_background(&reader(&gesso)).mode,
            BackgroundMode::FieldShader
        );
    }
}
