use crate::reader::Reader;

/// A border's flat RGB color (always fully opaque) - matches old halley's
/// own `DecorationBorderColor` (`layout/types.rs`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BorderColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TitlebarButtonPosition {
    Left,
    #[default]
    Right,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TitlebarContentPosition {
    Left,
    #[default]
    Center,
    Right,
}

/// Compositor-owned titlebar styling.
///
/// `height_px` is the requested height. Rendering raises it when necessary to
/// fit enabled controls, application icons, or the effective title text size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Titlebars {
    pub enabled: bool,
    pub button_position: TitlebarButtonPosition,
    pub title_position: TitlebarContentPosition,
    pub show_buttons: bool,
    /// Whether the buttons include the one that picks a window up.
    pub show_carry_button: bool,
    pub show_icons: bool,
    pub show_title: bool,
    /// Optional title-only font size. `None` inherits the global font size.
    pub text_size_px: Option<u16>,
    pub radius_px: i32,
    pub height_px: i32,
    /// Space between the title group and the buttons or the titlebar's end.
    pub padding_px: i32,
    pub icon_size_px: i32,
    /// Space between the application icon and the title.
    pub icon_gap_px: i32,
    /// Longer titles end in an ellipsis.
    pub title_max_width_px: i32,
    pub button_icon_size_px: i32,
    /// Space around the highlight behind a button. It never gets smaller than
    /// the symbol.
    pub button_gap_px: i32,
    /// Corner radius of that highlight, which the window's own corners cut too.
    pub button_radius_px: i32,
    /// How strong the highlight is. Zero draws none.
    pub button_hover_opacity: f32,
    pub button_pressed_opacity: f32,
    pub color_focused: BorderColor,
    pub color_unfocused: BorderColor,
    pub color_attention: BorderColor,
    pub foreground_color_focused: BorderColor,
    pub foreground_color_unfocused: BorderColor,
    pub foreground_color_attention: BorderColor,
    pub button_hover_color: BorderColor,
    pub button_pressed_color: BorderColor,
    /// Set apart for one kind of titlebar. `None` uses the general color.
    pub button_hover_color_focused: Option<BorderColor>,
    pub button_hover_color_unfocused: Option<BorderColor>,
    pub button_pressed_color_focused: Option<BorderColor>,
    pub button_pressed_color_unfocused: Option<BorderColor>,
}

impl Default for Titlebars {
    fn default() -> Self {
        Self {
            enabled: true,
            button_position: TitlebarButtonPosition::Right,
            title_position: TitlebarContentPosition::Center,
            show_buttons: true,
            show_carry_button: true,
            show_icons: false,
            show_title: true,
            text_size_px: None,
            radius_px: 10,
            height_px: 32,
            padding_px: 8,
            icon_size_px: 16,
            icon_gap_px: 8,
            title_max_width_px: 240,
            button_icon_size_px: 16,
            button_gap_px: 0,
            button_radius_px: 0,
            button_hover_opacity: 0.18,
            button_pressed_opacity: 0.30,
            color_focused: BorderColor {
                r: 0xe8 as f32 / 255.0,
                g: 0x77 as f32 / 255.0,
                b: 0x3a as f32 / 255.0,
            },
            color_unfocused: BorderColor {
                r: 0x24 as f32 / 255.0,
                g: 0x26 as f32 / 255.0,
                b: 0x2a as f32 / 255.0,
            },
            color_attention: BorderColor {
                r: 0xff as f32 / 255.0,
                g: 0x3b as f32 / 255.0,
                b: 0x5c as f32 / 255.0,
            },
            foreground_color_focused: BorderColor {
                r: 0x1b as f32 / 255.0,
                g: 0x12 as f32 / 255.0,
                b: 0x0c as f32 / 255.0,
            },
            foreground_color_unfocused: BorderColor {
                r: 0x9a as f32 / 255.0,
                g: 0xa0 as f32 / 255.0,
                b: 0xa8 as f32 / 255.0,
            },
            foreground_color_attention: BorderColor {
                r: 0x10 as f32 / 255.0,
                g: 0x14 as f32 / 255.0,
                b: 0x18 as f32 / 255.0,
            },
            button_hover_color: BorderColor {
                r: 1.0,
                g: 1.0,
                b: 1.0,
            },
            button_pressed_color: BorderColor {
                r: 0x10 as f32 / 255.0,
                g: 0x14 as f32 / 255.0,
                b: 0x18 as f32 / 255.0,
            },
            button_hover_color_focused: None,
            button_hover_color_unfocused: None,
            button_pressed_color_focused: None,
            button_pressed_color_unfocused: None,
        }
    }
}

/// Primary compositor window styling.
///
/// The radius describes the client-content corner. The renderer grows the
/// outer border radius concentrically by the configured border width. It also
/// clips unmanaged X11 popup content even though those surfaces receive no
/// compositor border or titlebar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decorations {
    pub border_width_px: i32,
    pub border_radius_px: i32,
    pub border_color_focused: BorderColor,
    pub border_color_unfocused: BorderColor,
    /// For a window that asks for attention.
    pub border_color_attention: BorderColor,
    pub resize_using_border: bool,
    pub screencast_indicator_size: i32,
    pub screencast_indicator_color: BorderColor,
    pub titlebars: Titlebars,
}

impl Default for Decorations {
    fn default() -> Self {
        Self {
            border_width_px: 2,
            border_radius_px: 10,
            border_color_focused: BorderColor {
                r: 0xe8 as f32 / 255.0,
                g: 0x77 as f32 / 255.0,
                b: 0x3a as f32 / 255.0,
            },
            border_color_unfocused: BorderColor {
                r: 0x33 as f32 / 255.0,
                g: 0x36 as f32 / 255.0,
                b: 0x3b as f32 / 255.0,
            },
            border_color_attention: BorderColor {
                r: 0xff as f32 / 255.0,
                g: 0x3b as f32 / 255.0,
                b: 0x5c as f32 / 255.0,
            },
            resize_using_border: true,
            screencast_indicator_size: 4,
            screencast_indicator_color: BorderColor {
                r: 0.94,
                g: 0.20,
                b: 0.24,
            },
            titlebars: Titlebars::default(),
        }
    }
}

pub(crate) fn parse_decorations(config: &Reader) -> Decorations {
    let defaults = Decorations::default();
    Decorations {
        border_width_px: config.ranged("decorations.border.size", defaults.border_width_px, 0..=64),
        border_radius_px: config.ranged(
            "decorations.border.radius",
            defaults.border_radius_px,
            0..=256,
        ),
        border_color_focused: color(
            config,
            "decorations.border.colour-focused",
            defaults.border_color_focused,
        ),
        border_color_unfocused: color(
            config,
            "decorations.border.colour-unfocused",
            defaults.border_color_unfocused,
        ),
        border_color_attention: color(
            config,
            "decorations.border.colour-attention",
            defaults.border_color_attention,
        ),
        resize_using_border: config.get(
            "decorations.resize-using-border",
            defaults.resize_using_border,
        ),
        screencast_indicator_size: config.ranged(
            "decorations.screencast-indicator.size",
            defaults.screencast_indicator_size,
            1..=32,
        ),
        screencast_indicator_color: color(
            config,
            "decorations.screencast-indicator.colour",
            defaults.screencast_indicator_color,
        ),
        titlebars: parse_titlebars(config, defaults.titlebars),
    }
}

fn parse_titlebars(config: &Reader, defaults: Titlebars) -> Titlebars {
    Titlebars {
        enabled: config.get("decorations.titlebars.enabled", defaults.enabled),
        button_position: config.choice(
            "decorations.titlebars.button-position",
            defaults.button_position,
            &[
                ("left", TitlebarButtonPosition::Left),
                ("right", TitlebarButtonPosition::Right),
            ],
        ),
        title_position: config.choice(
            "decorations.titlebars.title-position",
            defaults.title_position,
            &[
                ("left", TitlebarContentPosition::Left),
                ("center", TitlebarContentPosition::Center),
                ("right", TitlebarContentPosition::Right),
            ],
        ),
        show_buttons: config.get("decorations.titlebars.show-buttons", defaults.show_buttons),
        show_carry_button: config.get(
            "decorations.titlebars.show-carry-button",
            defaults.show_carry_button,
        ),
        show_icons: config.get("decorations.titlebars.show-icons", defaults.show_icons),
        show_title: config.get("decorations.titlebars.show-title", defaults.show_title),
        text_size_px: config
            .optional_ranged::<u32>("decorations.titlebars.text-size", 1..=96)
            .map(|size| size as u16),
        radius_px: config.ranged("decorations.titlebars.radius", defaults.radius_px, 0..=96),
        height_px: config.ranged("decorations.titlebars.height", defaults.height_px, 1..=96),
        padding_px: config.ranged("decorations.titlebars.padding", defaults.padding_px, 0..=96),
        icon_size_px: config.ranged(
            "decorations.titlebars.icon-size",
            defaults.icon_size_px,
            8..=64,
        ),
        icon_gap_px: config.ranged(
            "decorations.titlebars.icon-gap",
            defaults.icon_gap_px,
            0..=96,
        ),
        title_max_width_px: config.ranged(
            "decorations.titlebars.title-max-width",
            defaults.title_max_width_px,
            16..=4096,
        ),
        button_icon_size_px: config.ranged(
            "decorations.titlebars.button-icon-size",
            defaults.button_icon_size_px,
            8..=64,
        ),
        button_gap_px: config.ranged(
            "decorations.titlebars.button-gap",
            defaults.button_gap_px,
            0..=48,
        ),
        button_radius_px: config.ranged(
            "decorations.titlebars.button-radius",
            defaults.button_radius_px,
            0..=96,
        ),
        button_hover_opacity: config.ranged(
            "decorations.titlebars.button-hover-opacity",
            defaults.button_hover_opacity,
            0.0..=1.0,
        ),
        button_pressed_opacity: config.ranged(
            "decorations.titlebars.button-pressed-opacity",
            defaults.button_pressed_opacity,
            0.0..=1.0,
        ),
        color_focused: color(
            config,
            "decorations.titlebars.colour-focused",
            defaults.color_focused,
        ),
        color_unfocused: color(
            config,
            "decorations.titlebars.colour-unfocused",
            defaults.color_unfocused,
        ),
        color_attention: color(
            config,
            "decorations.titlebars.colour-attention",
            defaults.color_attention,
        ),
        foreground_color_focused: color(
            config,
            "decorations.titlebars.foreground-colour-focused",
            defaults.foreground_color_focused,
        ),
        foreground_color_unfocused: color(
            config,
            "decorations.titlebars.foreground-colour-unfocused",
            defaults.foreground_color_unfocused,
        ),
        foreground_color_attention: color(
            config,
            "decorations.titlebars.foreground-colour-attention",
            defaults.foreground_color_attention,
        ),
        button_hover_color: color(
            config,
            "decorations.titlebars.button-hover-colour",
            defaults.button_hover_color,
        ),
        button_pressed_color: color(
            config,
            "decorations.titlebars.button-pressed-colour",
            defaults.button_pressed_color,
        ),
        button_hover_color_focused: optional_color(
            config,
            "decorations.titlebars.button-hover-colour-focused",
        ),
        button_hover_color_unfocused: optional_color(
            config,
            "decorations.titlebars.button-hover-colour-unfocused",
        ),
        button_pressed_color_focused: optional_color(
            config,
            "decorations.titlebars.button-pressed-colour-focused",
        ),
        button_pressed_color_unfocused: optional_color(
            config,
            "decorations.titlebars.button-pressed-colour-unfocused",
        ),
    }
}

fn optional_color(config: &Reader, key: &str) -> Option<BorderColor> {
    config
        .parsed(
            key,
            "a hex colour such as \"#d65d26\"",
            crate::color::parse_hex_rgb,
        )
        .map(|[r, g, b]| BorderColor { r, g, b })
}

fn color(config: &Reader, key: &str, default: BorderColor) -> BorderColor {
    let [r, g, b] = config.rgb(key, [default.r, default.g, default.b]);
    BorderColor { r, g, b }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn reader(config: &RuneConfig) -> Reader {
        Reader::new(config).unwrap()
    }

    #[test]
    fn button_highlight_fills_its_slot_unless_set() {
        let config = RuneConfig::from_str("decorations:\n  titlebars:\n    button-radius 6\n    button-hover-opacity 0.0\n  end\nend\n").unwrap();
        let titlebars = parse_decorations(&reader(&config)).titlebars;
        assert_eq!(titlebars.button_gap_px, 0);
        assert_eq!(titlebars.button_radius_px, 6);
        assert_eq!(titlebars.button_hover_opacity, 0.0);
        assert_eq!(titlebars.button_pressed_opacity, 0.30);
    }

    #[test]
    fn button_colors_can_differ_by_focus() {
        let shared =
            "decorations:\n  titlebars:\n    button-hover-colour \"#112233\"\n  end\nend\n";
        let config = RuneConfig::from_str(shared).unwrap();
        let bars = parse_decorations(&reader(&config)).titlebars;
        assert_eq!(bars.button_hover_color_focused, None);
        assert_eq!(bars.button_hover_color_unfocused, None);
        assert_eq!(bars.button_pressed_color_focused, None);
        assert_eq!(bars.button_pressed_color_unfocused, None);

        let config = RuneConfig::from_str(
            "decorations:\n  titlebars:\n    button-hover-colour-focused \"#ff0000\"\n    button-hover-color-unfocused \"#00ff00\"\n    button-pressed-color-focused \"#0000ff\"\n    button-pressed-colour-unfocused \"#ffffff\"\n  end\nend\n",
        )
        .unwrap();
        let bars = parse_decorations(&reader(&config)).titlebars;
        let color = |r, g, b| Some(BorderColor { r, g, b });
        assert_eq!(bars.button_hover_color_focused, color(1.0, 0.0, 0.0));
        assert_eq!(bars.button_hover_color_unfocused, color(0.0, 1.0, 0.0));
        assert_eq!(bars.button_pressed_color_focused, color(0.0, 0.0, 1.0));
        assert_eq!(bars.button_pressed_color_unfocused, color(1.0, 1.0, 1.0));
        assert_eq!(
            bars.button_hover_color,
            Titlebars::default().button_hover_color
        );
    }

    #[test]
    fn screencast_indicator_parses_size_and_color() {
        let config = RuneConfig::from_str("decorations:\n  screencast-indicator:\n    size 7\n    colour \"#112233\"\n  end\nend\n").unwrap();
        let decorations = parse_decorations(&reader(&config));
        assert_eq!(decorations.screencast_indicator_size, 7);
        assert_eq!(
            decorations.screencast_indicator_color,
            BorderColor {
                r: 17.0 / 255.0,
                g: 34.0 / 255.0,
                b: 51.0 / 255.0
            }
        );
    }
}
