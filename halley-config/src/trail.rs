use crate::reader::Reader;

pub const MIN_HISTORY_LENGTH: usize = 1;
pub const MAX_HISTORY_LENGTH: usize = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trail {
    pub history_length: usize,
    pub wrap: bool,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            history_length: 32,
            wrap: true,
        }
    }
}

pub(crate) fn parse_trail(config: &Reader) -> Trail {
    let defaults = Trail::default();
    Trail {
        history_length: config.ranged(
            "trail.history-length",
            defaults.history_length as u64,
            MIN_HISTORY_LENGTH as u64..=MAX_HISTORY_LENGTH as u64,
        ) as usize,
        wrap: config.get("trail.wrap", defaults.wrap),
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
    fn parses_and_clamps_history_length() {
        let low = RuneConfig::from_str("trail:\n  history-length 0\n  wrap false\nend\n").unwrap();
        assert_eq!(
            parse_trail(&reader(&low)).history_length,
            MIN_HISTORY_LENGTH
        );
        assert!(!parse_trail(&reader(&low)).wrap);

        let high = RuneConfig::from_str("trail:\n  history-length 9999\nend\n").unwrap();
        assert_eq!(
            parse_trail(&reader(&high)).history_length,
            MAX_HISTORY_LENGTH
        );
    }
}
