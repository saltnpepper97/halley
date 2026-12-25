use crate::reader::Reader;

const DEFAULT_SIZE: u8 = 24;
const DEFAULT_HIDE_AFTER_MS: u32 = 2_000;

/// Cursor appearance and presentation-only visibility policy.
///
/// `hide_after_ms` is `None` when inactivity hiding is explicitly disabled
/// with `hide-after-ms 0`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub theme: String,
    pub size: u8,
    pub disable_hardware_cursor: bool,
    pub hide_when_typing: bool,
    pub hide_on_keyboard_nav: bool,
    pub hide_on_touch: bool,
    pub hide_after_ms: Option<u32>,
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            theme: "default".to_string(),
            size: DEFAULT_SIZE,
            disable_hardware_cursor: false,
            hide_when_typing: false,
            hide_on_keyboard_nav: true,
            hide_on_touch: true,
            hide_after_ms: Some(DEFAULT_HIDE_AFTER_MS),
        }
    }
}

pub(crate) fn parse_cursor(config: &Reader) -> Cursor {
    let defaults = Cursor::default();
    let theme = config
        .optional::<String>("cursor.theme")
        .filter(|theme| !theme.trim().is_empty())
        .unwrap_or(defaults.theme);
    // 0 asks for the default size.
    let size = match config.ranged("cursor.size", u32::from(defaults.size), 0..=255) {
        0 => defaults.size,
        size => size as u8,
    };
    let hide_after_ms = match config.optional("cursor.hide-after-ms") {
        None => defaults.hide_after_ms,
        Some(0) => None,
        timeout => timeout,
    };

    Cursor {
        theme,
        size,
        disable_hardware_cursor: config.get(
            "cursor.disable-hardware-cursor",
            defaults.disable_hardware_cursor,
        ),
        hide_when_typing: config.get("cursor.hide-when-typing", defaults.hide_when_typing),
        hide_on_keyboard_nav: config
            .get("cursor.hide-on-keyboard-nav", defaults.hide_on_keyboard_nav),
        hide_on_touch: config.get("cursor.hide-on-touch", defaults.hide_on_touch),
        hide_after_ms,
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
    fn parses_cursor_section() {
        let config = RuneConfig::from_str(
            r#"
cursor:
  theme "Breeze"
  size 32
  disable-hardware-cursor true
  hide-when-typing true
  hide-on-keyboard-nav false
  hide-on-touch false
  hide-after-ms 750
end
"#,
        )
        .expect("valid Rune config");

        assert_eq!(
            parse_cursor(&reader(&config)),
            Cursor {
                theme: "Breeze".to_string(),
                size: 32,
                disable_hardware_cursor: true,
                hide_when_typing: true,
                hide_on_keyboard_nav: false,
                hide_on_touch: false,
                hide_after_ms: Some(750),
            }
        );
    }
}
