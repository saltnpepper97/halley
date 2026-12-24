use rune_cfg::Value;

use crate::reader::{Reader, Setting};

pub const DEFAULT_SUCCESS_DURATION_MS: u64 = 4_000;
pub const DEFAULT_ERROR_DURATION_MS: u64 = 9_000;
pub const DEFAULT_MESSAGE_DURATION_MS: u64 = 2_000;
pub const DEFAULT_HINT_DURATION_MS: u64 = 7_000;
pub const DEFAULT_ZOOM_INDICATOR_HOLD_DURATION_MS: u64 = 750;
pub const DEFAULT_ZOOM_INDICATOR_FADE_DURATION_MS: u64 = 180;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OverlayColorMode {
    /// Halley's deterministic built-in palette and contrast behavior.
    Auto,
    /// Follow the desktop preference exposed by org.freedesktop.appearance.
    System,
    Light,
    Dark,
    Fixed {
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    },
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SystemColorScheme {
    #[default]
    NoPreference,
    PreferDark,
    PreferLight,
}

impl OverlayColorMode {
    /// A named mode or a hex colour.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            text => crate::color::parse_hex(text)
                .map(|crate::color::Rgba { r, g, b, a }| Self::Fixed { r, g, b, a }),
        }
    }

    fn resolved_for_system(self, scheme: SystemColorScheme) -> Self {
        if self != Self::System {
            return self;
        }
        match scheme {
            SystemColorScheme::PreferDark => Self::Dark,
            SystemColorScheme::PreferLight => Self::Light,
            SystemColorScheme::NoPreference => Self::Auto,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NotificationPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Notifications {
    pub position: NotificationPosition,
    pub offset_x: i32,
    pub offset_y: i32,
    pub success_duration_ms: u64,
    pub error_duration_ms: u64,
    /// For short answers in the middle of the monitor.
    pub message_duration_ms: u64,
    /// Whether Halley points out a feature, once, when it would help.
    pub hints: bool,
    pub hint_duration_ms: u64,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            position: NotificationPosition::TopCenter,
            offset_x: 0,
            offset_y: 0,
            success_duration_ms: DEFAULT_SUCCESS_DURATION_MS,
            error_duration_ms: DEFAULT_ERROR_DURATION_MS,
            message_duration_ms: DEFAULT_MESSAGE_DURATION_MS,
            hints: true,
            hint_duration_ms: DEFAULT_HINT_DURATION_MS,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomIndicator {
    pub enabled: bool,
    pub position: NotificationPosition,
    pub hold_duration_ms: u64,
    pub fade_duration_ms: u64,
    pub background: bool,
    pub text_size: Option<u16>,
    pub text_color: Option<OverlayColorMode>,
    pub background_color: Option<OverlayColorMode>,
    pub border_color: Option<OverlayColorMode>,
    pub opacity: f32,
    pub borders: Option<bool>,
    pub radius_px: Option<i32>,
}

impl Default for ZoomIndicator {
    fn default() -> Self {
        Self {
            enabled: true,
            position: NotificationPosition::BottomCenter,
            hold_duration_ms: DEFAULT_ZOOM_INDICATOR_HOLD_DURATION_MS,
            fade_duration_ms: DEFAULT_ZOOM_INDICATOR_FADE_DURATION_MS,
            background: true,
            text_size: None,
            text_color: None,
            background_color: None,
            border_color: None,
            opacity: 1.0,
            borders: None,
            radius_px: None,
        }
    }
}

/// The colours behind the `auto`, `light` and `dark` modes, shared by every
/// part of Halley's own interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    pub accent: [f32; 3],
    pub error: [f32; 3],
    pub light_background: [f32; 3],
    pub light_text: [f32; 3],
    pub dark_background: [f32; 3],
    pub dark_text: [f32; 3],
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            accent: rgb8(0xd6, 0x5d, 0x26),
            error: rgb8(0xfb, 0x49, 0x34),
            light_background: rgb8(0xeb, 0xf2, 0xfa),
            light_text: rgb8(0x14, 0x1a, 0x1f),
            dark_background: rgb8(0x26, 0x2e, 0x38),
            dark_text: rgb8(0xf0, 0xf5, 0xfa),
        }
    }
}

/// What covers the desktop behind a dialog, the screenshot tools and Alt+Tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub color: [f32; 3],
    pub opacity: f32,
}

impl Default for Backdrop {
    fn default() -> Self {
        Self {
            color: rgb8(0x05, 0x08, 0x0d),
            opacity: 0.62,
        }
    }
}

fn rgb8(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r, g, b].map(|channel| f32::from(channel) / 255.0)
}

/// Which of Halley's own cards have a border.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OverlayBorders {
    /// Those that wait for an answer, report an error or are selected.
    #[default]
    Meaningful,
    Everywhere,
    Never,
}

impl OverlayBorders {
    fn read(value: &Value) -> Option<Self> {
        match value {
            Value::Bool(true) => Some(Self::Everywhere),
            Value::Bool(false) => Some(Self::Never),
            Value::String(text) if text.trim().eq_ignore_ascii_case("meaningful") => {
                Some(Self::Meaningful)
            }
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlays {
    pub palette: Palette,
    pub backdrop: Backdrop,
    pub background_color: OverlayColorMode,
    pub text_color: OverlayColorMode,
    pub error_color: OverlayColorMode,
    pub border_color: OverlayColorMode,
    pub radius_px: i32,
    pub borders: OverlayBorders,
    pub border_size_px: i32,
    pub notifications: Notifications,
    pub zoom_indicator: ZoomIndicator,
}

impl Default for Overlays {
    fn default() -> Self {
        Self {
            palette: Palette::default(),
            backdrop: Backdrop::default(),
            background_color: OverlayColorMode::Auto,
            text_color: OverlayColorMode::Auto,
            error_color: OverlayColorMode::Auto,
            border_color: OverlayColorMode::Auto,
            radius_px: 8,
            borders: OverlayBorders::default(),
            border_size_px: 3,
            notifications: Notifications::default(),
            zoom_indicator: ZoomIndicator::default(),
        }
    }
}

impl Overlays {
    /// Resolve the explicit system mode once at the session boundary.
    ///
    /// Renderers then receive a deterministic palette and never perform D-Bus
    /// work or depend on desktop-global state.
    pub fn resolved_for_system(mut self, scheme: SystemColorScheme) -> Self {
        self.background_color = self.background_color.resolved_for_system(scheme);
        self.text_color = self.text_color.resolved_for_system(scheme);
        self.error_color = self.error_color.resolved_for_system(scheme);
        self.border_color = self.border_color.resolved_for_system(scheme);
        self.zoom_indicator.text_color = self
            .zoom_indicator
            .text_color
            .map(|mode| mode.resolved_for_system(scheme));
        self.zoom_indicator.background_color = self
            .zoom_indicator
            .background_color
            .map(|mode| mode.resolved_for_system(scheme));
        self.zoom_indicator.border_color = self
            .zoom_indicator
            .border_color
            .map(|mode| mode.resolved_for_system(scheme));
        self
    }
}

pub(crate) fn parse_overlays(config: &Reader) -> Overlays {
    let defaults = Overlays::default();
    Overlays {
        palette: parse_palette(config, defaults.palette),
        backdrop: Backdrop {
            color: config.rgb("overlays.backdrop.colour", defaults.backdrop.color),
            opacity: config.ranged(
                "overlays.backdrop.opacity",
                defaults.backdrop.opacity,
                0.0..=1.0,
            ),
        },
        background_color: color(config, "overlays.background-colour")
            .unwrap_or(defaults.background_color),
        text_color: color(config, "overlays.text-colour").unwrap_or(defaults.text_color),
        error_color: color(config, "overlays.error-colour").unwrap_or(defaults.error_color),
        border_color: color(config, "overlays.border-colour").unwrap_or(defaults.border_color),
        radius_px: config.ranged("overlays.radius", defaults.radius_px, 0..=256),
        borders: config
            .checked(
                "overlays.borders",
                "\"meaningful\", true or false",
                OverlayBorders::read,
            )
            .unwrap_or(defaults.borders),
        border_size_px: config.ranged("overlays.border-size", defaults.border_size_px, 0..=64),
        notifications: parse_notifications(config, defaults.notifications),
        zoom_indicator: parse_zoom_indicator(config, defaults.zoom_indicator),
    }
}

fn parse_palette(config: &Reader, defaults: Palette) -> Palette {
    let color = |name: &str, default| config.rgb(&format!("overlays.palette.{name}"), default);
    Palette {
        accent: color("accent", defaults.accent),
        error: color("error", defaults.error),
        light_background: color("light-background", defaults.light_background),
        light_text: color("light-text", defaults.light_text),
        dark_background: color("dark-background", defaults.dark_background),
        dark_text: color("dark-text", defaults.dark_text),
    }
}

fn parse_notifications(config: &Reader, defaults: Notifications) -> Notifications {
    Notifications {
        position: position(config, "overlays.notifications.position", defaults.position),
        offset_x: config.get("overlays.notifications.offset-x", defaults.offset_x),
        offset_y: config.get("overlays.notifications.offset-y", defaults.offset_y),
        success_duration_ms: duration(
            config,
            "overlays.notifications.success-duration-ms",
            defaults.success_duration_ms,
        ),
        error_duration_ms: duration(
            config,
            "overlays.notifications.error-duration-ms",
            defaults.error_duration_ms,
        ),
        message_duration_ms: duration(
            config,
            "overlays.notifications.message-duration-ms",
            defaults.message_duration_ms,
        ),
        hints: config.get("overlays.notifications.hints", defaults.hints),
        hint_duration_ms: duration(
            config,
            "overlays.notifications.hint-duration-ms",
            defaults.hint_duration_ms,
        ),
    }
}

fn parse_zoom_indicator(config: &Reader, defaults: ZoomIndicator) -> ZoomIndicator {
    ZoomIndicator {
        enabled: config.get("overlays.zoom-indicator.enabled", defaults.enabled),
        position: position(
            config,
            "overlays.zoom-indicator.position",
            defaults.position,
        ),
        hold_duration_ms: duration(
            config,
            "overlays.zoom-indicator.hold-duration-ms",
            defaults.hold_duration_ms,
        ),
        fade_duration_ms: duration(
            config,
            "overlays.zoom-indicator.fade-duration-ms",
            defaults.fade_duration_ms,
        ),
        background: config.get("overlays.zoom-indicator.background", defaults.background),
        text_size: config
            .optional_ranged::<u32>("overlays.zoom-indicator.text-size", 6..=96)
            .map(|size| size as u16),
        text_color: color(config, "overlays.zoom-indicator.text-colour"),
        background_color: color(config, "overlays.zoom-indicator.background-colour"),
        border_color: color(config, "overlays.zoom-indicator.border-colour"),
        opacity: config.ranged(
            "overlays.zoom-indicator.opacity",
            defaults.opacity,
            0.0..=1.0,
        ),
        borders: config.optional("overlays.zoom-indicator.borders"),
        radius_px: config.optional_ranged("overlays.zoom-indicator.radius", 0..=256),
    }
}

fn position(config: &Reader, key: &str, default: NotificationPosition) -> NotificationPosition {
    config.choice(
        key,
        default,
        &[
            ("top-left", NotificationPosition::TopLeft),
            ("top-center", NotificationPosition::TopCenter),
            ("top-right", NotificationPosition::TopRight),
            ("bottom-left", NotificationPosition::BottomLeft),
            ("bottom-center", NotificationPosition::BottomCenter),
            ("bottom-right", NotificationPosition::BottomRight),
        ],
    )
}

fn duration(config: &Reader, key: &str, default: u64) -> u64 {
    config
        .checked(key, "a whole number, 1 or more", |value| {
            u64::read(value).filter(|duration| *duration > 0)
        })
        .unwrap_or(default)
}

fn color(config: &Reader, key: &str) -> Option<OverlayColorMode> {
    config.parsed(
        key,
        "\"auto\", \"system\", \"light\", \"dark\" or a hex colour",
        OverlayColorMode::parse,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn reader(config: &RuneConfig) -> Reader {
        Reader::new(config).unwrap()
    }

    #[test]
    fn borders_are_meaningful_everywhere_or_nowhere() {
        let borders = |value: &str| {
            let src = format!("overlays:\n  borders {value}\nend\n");
            let config = RuneConfig::from_str(&src).unwrap();
            let reader = reader(&config);
            let borders = parse_overlays(&reader).borders;
            (borders, reader.finish(None).errors.len())
        };
        assert_eq!(borders("true"), (OverlayBorders::Everywhere, 0));
        assert_eq!(borders("false"), (OverlayBorders::Never, 0));
        assert_eq!(borders("\"meaningful\""), (OverlayBorders::Meaningful, 0));
        assert_eq!(borders("\"some\"").1, 1);
        assert_eq!(Overlays::default().borders, OverlayBorders::Meaningful);
    }

    #[test]
    fn parses_shared_style_and_notification_settings() {
        let config = RuneConfig::from_str(
            r##"
overlays:
  background-colour "#1238"
  text-color "dark"
  error-colour "#fb4934"
  border-color "#d65d26"
  radius 12
  borders false
  border-size 5
  notifications:
    position "bottom-right"
    offset-x -40
    offset-y 20
    success-duration-ms 1500
    error-duration-ms 12000
  end
  zoom-indicator:
    enabled false
    position "top-left"
    hold-duration-ms 600
    fade-duration-ms 240
    background false
    text-size 18
    text-color "#f0c8"
    background-colour "#ffffff80"
    border-colour "system"
    opacity 0.8
    borders true
    radius 20
  end
end
"##,
        )
        .unwrap();
        let overlays = parse_overlays(&reader(&config));

        assert_eq!(overlays.radius_px, 12);
        assert_eq!(overlays.borders, OverlayBorders::Never);
        assert_eq!(overlays.border_size_px, 5);
        assert_eq!(
            overlays.notifications.position,
            NotificationPosition::BottomRight
        );
        assert_eq!(overlays.notifications.offset_x, -40);
        assert_eq!(overlays.notifications.offset_y, 20);
        assert_eq!(overlays.notifications.success_duration_ms, 1_500);
        assert_eq!(overlays.notifications.error_duration_ms, 12_000);
        assert!(!overlays.zoom_indicator.enabled);
        assert_eq!(
            overlays.zoom_indicator.position,
            NotificationPosition::TopLeft
        );
        assert_eq!(overlays.zoom_indicator.hold_duration_ms, 600);
        assert_eq!(overlays.zoom_indicator.fade_duration_ms, 240);
        assert!(!overlays.zoom_indicator.background);
        assert_eq!(overlays.zoom_indicator.text_size, Some(18));
        assert!(matches!(
            overlays.zoom_indicator.text_color,
            Some(OverlayColorMode::Fixed { .. })
        ));
        assert!(matches!(
            overlays.zoom_indicator.background_color,
            Some(OverlayColorMode::Fixed { r, g, b, a })
                if r == 1.0
                    && g == 1.0
                    && b == 1.0
                    && (a - 128.0 / 255.0).abs() < f32::EPSILON
        ));
        assert_eq!(
            overlays.zoom_indicator.border_color,
            Some(OverlayColorMode::System)
        );
        assert_eq!(overlays.zoom_indicator.opacity, 0.8);
        assert_eq!(overlays.zoom_indicator.borders, Some(true));
        assert_eq!(overlays.zoom_indicator.radius_px, Some(20));
        assert!(matches!(
            overlays.background_color,
            OverlayColorMode::Fixed { .. }
        ));
        assert!(matches!(
            overlays.border_color,
            OverlayColorMode::Fixed { r, g, b, a }
                if (r - 0xd6 as f32 / 255.0).abs() < f32::EPSILON
                    && (g - 0x5d as f32 / 255.0).abs() < f32::EPSILON
                    && (b - 0x26 as f32 / 255.0).abs() < f32::EPSILON
                    && a == 1.0
        ));
    }
}
