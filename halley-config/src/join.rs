use crate::reader::Reader;

/// Two windows joined side by side or one above the other.
#[derive(Clone, Debug, PartialEq)]
pub struct Join {
    /// Space between the two windows. `None` uses `field.gap`.
    pub gap: Option<i32>,
    /// Letters that name the windows to choose from, the best ones first.
    pub hint_letters: String,
    /// Text size of those letters. `None` uses the size of the global font.
    pub hint_size: Option<u16>,
    /// How far everything that cannot be chosen is dimmed, from 0 to 1.
    pub dim: f32,
    /// Whether H, J, K and L pick a side like the arrow keys. They are then
    /// not used to name windows.
    pub vim_keys: bool,
    /// How far to drag a window to pick a side, in screen pixels.
    pub drag_distance: u32,
    pub outline_width: i32,
    /// `None` uses the border colour of focused windows.
    pub outline_color: Option<[f32; 3]>,
    /// The handle in the middle of the divider. A length of 0 hides it.
    pub handle_length: i32,
    pub handle_width: i32,
    /// `None` uses the border colour of focused windows.
    pub handle_color: Option<[f32; 3]>,
    pub duration_ms: u32,
    /// Whether windows get back their own sizes when they are separated.
    pub restore_size: bool,
}

impl Default for Join {
    fn default() -> Self {
        Self {
            gap: None,
            hint_letters: "asdfghjklqwertyuiopzxcvbnm".into(),
            hint_size: None,
            dim: 0.62,
            vim_keys: false,
            drag_distance: 28,
            outline_width: 3,
            outline_color: None,
            handle_length: 48,
            handle_width: 4,
            handle_color: None,
            duration_ms: 220,
            restore_size: true,
        }
    }
}

pub(crate) fn parse_join(config: &Reader) -> Join {
    let defaults = Join::default();
    let color = |key| {
        config.parsed(
            key,
            "a hex colour such as \"#d65d26\"",
            crate::color::parse_hex_rgb,
        )
    };
    Join {
        gap: config.optional_ranged("join.gap", 0..=256),
        hint_letters: config
            .parsed(
                "join.hint-letters",
                "at least two different letters",
                letters,
            )
            .unwrap_or(defaults.hint_letters),
        hint_size: config
            .optional_ranged::<u32>("join.hint-size", 6..=96)
            .map(|size| size as u16),
        dim: config.ranged("join.dim", defaults.dim, 0.0..=1.0),
        vim_keys: config.get("join.vim-keys", defaults.vim_keys),
        drag_distance: config.ranged("join.drag-distance", defaults.drag_distance, 4..=400),
        outline_width: config.ranged("join.outline-width", defaults.outline_width, 0..=16),
        outline_color: color("join.outline-colour"),
        handle_length: config.ranged("join.handle-length", defaults.handle_length, 0..=1000),
        handle_width: config.ranged("join.handle-width", defaults.handle_width, 1..=64),
        handle_color: color("join.handle-colour"),
        duration_ms: config.ranged("join.duration-ms", defaults.duration_ms, 0..=2000),
        restore_size: config.get("join.restore-size", defaults.restore_size),
    }
}

/// Two are needed to name any number of windows, by using more than one each.
fn letters(text: &str) -> Option<String> {
    let text = text.trim().to_lowercase();
    let mut seen = Vec::new();
    for letter in text.chars() {
        if !letter.is_alphabetic() || seen.contains(&letter) {
            return None;
        }
        seen.push(letter);
    }
    (seen.len() >= 2).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn parse(src: &str) -> Result<Join, crate::RuntimeConfigError> {
        let src = format!("{src}keybinds:\nend\n");
        crate::parse_runtime_config(&RuneConfig::from_str(&src).unwrap()).map(|config| config.join)
    }

    #[test]
    fn missing_settings_use_the_defaults() {
        assert_eq!(parse("join:\nend\n").unwrap(), Join::default());
    }

    #[test]
    fn letters_must_be_able_to_name_every_window() {
        for bad in ["", "a", "aa", "a1", "a b"] {
            let src = format!("join:\n  hint-letters \"{bad}\"\nend\n");
            assert!(parse(&src).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn reads_every_setting() {
        assert_eq!(
            parse(
                r##"
join:
  gap 6
  hint-letters "JKL"
  hint-size 22
  dim 0.5
  vim-keys true
  drag-distance 40
  outline-width 2
  outline-colour "#ffffff"
  handle-length 60
  handle-width 6
  handle-colour "#000000"
  duration-ms 100
  restore-size false
end
"##
            )
            .unwrap(),
            Join {
                gap: Some(6),
                hint_letters: "jkl".into(),
                hint_size: Some(22),
                dim: 0.5,
                vim_keys: true,
                drag_distance: 40,
                outline_width: 2,
                outline_color: Some([1.0; 3]),
                handle_length: 60,
                handle_width: 6,
                handle_color: Some([0.0; 3]),
                duration_ms: 100,
                restore_size: false,
            }
        );
    }
}
