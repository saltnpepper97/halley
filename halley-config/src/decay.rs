use crate::reader::Reader;

/// Shrinks the windows you are not using into quiet icon cards while you work
/// in one. It only changes how windows look, never where or what they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decay {
    pub enabled: bool,
    /// How long after you last used the mouse and began typing.
    pub delay_seconds: u32,
    /// Keys to type in that time before windows decay.
    pub min_keys: u32,
    /// Windows left alone, counting the focused one.
    pub keep_windows: u32,
    pub focused_scale: f32,
    pub decayed_scale: f32,
    pub duration_ms: u32,
    pub restore_duration_ms: u32,
    /// Whether windows overshoot slightly as they come back.
    pub bounce: bool,
    pub bounce_duration_ms: u32,
    pub background_color: [f32; 3],
    pub background_opacity: f32,
    /// Icon size in logical pixels at 100% zoom.
    pub icon_size: u32,
}

impl Default for Decay {
    fn default() -> Self {
        Self {
            enabled: false,
            delay_seconds: 45,
            min_keys: 4,
            keep_windows: 2,
            focused_scale: 1.0,
            decayed_scale: 0.62,
            duration_ms: 1500,
            restore_duration_ms: 205,
            bounce: true,
            bounce_duration_ms: 264,
            background_color: [
                0x14 as f32 / 255.0,
                0x16 as f32 / 255.0,
                0x1a as f32 / 255.0,
            ],
            background_opacity: 0.88,
            icon_size: 64,
        }
    }
}

pub(crate) fn parse_decay(config: &Reader) -> Decay {
    let defaults = Decay::default();
    Decay {
        enabled: config.get("decay.enabled", defaults.enabled) && !is_old_decay(config),
        delay_seconds: config.ranged("decay.delay-seconds", defaults.delay_seconds, 1..=86_400),
        min_keys: config.ranged("decay.min-keys", defaults.min_keys, 1..=1000),
        keep_windows: config.ranged("decay.keep-windows", defaults.keep_windows, 1..=20),
        focused_scale: config.ranged("decay.focused-scale", defaults.focused_scale, 1.0..=1.08),
        decayed_scale: config.ranged("decay.decayed-scale", defaults.decayed_scale, 0.2..=1.0),
        duration_ms: config.ranged("decay.duration-ms", defaults.duration_ms, 0..=10_000),
        restore_duration_ms: config.ranged(
            "decay.restore-duration-ms",
            defaults.restore_duration_ms,
            0..=2000,
        ),
        bounce: config.get("decay.bounce", defaults.bounce),
        bounce_duration_ms: config.ranged(
            "decay.bounce-duration-ms",
            defaults.bounce_duration_ms,
            0..=2000,
        ),
        background_color: config.rgb("decay.background-colour", defaults.background_color),
        background_opacity: config.ranged(
            "decay.background-opacity",
            defaults.background_opacity,
            0.0..=1.0,
        ),
        icon_size: config.ranged("decay.icon-size", defaults.icon_size, 16..=256),
    }
}

/// Halley up to 0.9.2 wrote `enabled true` for a different feature into every new
/// config, together with its two delays. That is not asking for this one.
fn is_old_decay(config: &Reader) -> bool {
    let has = |key| config.peek(key).is_some();
    (has("decay.outside-delay-seconds") || has("decay.inside-delay-seconds"))
        && !has("decay.delay-seconds")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn parse(src: &str) -> Decay {
        parse_decay(&Reader::new(&RuneConfig::from_str(src).unwrap()).unwrap())
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        assert_eq!(parse("decay:\nend\n"), Decay::default());
    }

    #[test]
    fn reads_every_setting() {
        assert_eq!(
            parse(
                r##"
decay:
  enabled true
  delay-seconds 600
  min-keys 12
  keep-windows 3
  focused-scale 1.0
  decayed-scale 0.5
  duration-ms 900
  restore-duration-ms 100
  bounce false
  bounce-duration-ms 300
  background-colour "#ff0000"
  background-opacity 0.5
  icon-size 96
end
"##
            ),
            Decay {
                enabled: true,
                delay_seconds: 600,
                min_keys: 12,
                keep_windows: 3,
                focused_scale: 1.0,
                decayed_scale: 0.5,
                duration_ms: 900,
                restore_duration_ms: 100,
                bounce: false,
                bounce_duration_ms: 300,
                background_color: [1.0, 0.0, 0.0],
                background_opacity: 0.5,
                icon_size: 96,
            }
        );
    }

    #[test]
    fn an_older_decay_section_does_not_turn_it_on() {
        let old =
            "decay:\n  enabled true\n  outside-delay-seconds 600\n  inside-delay-seconds 5400\n";
        assert!(!parse(&format!("{old}end\n")).enabled);
        assert!(parse(&format!("{old}  delay-seconds 45\nend\n")).enabled);
        assert!(parse("decay:\n  enabled true\nend\n").enabled);
    }
}
