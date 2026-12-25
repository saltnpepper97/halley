use crate::reader::Reader;

/// Global typography used by compositor-owned UI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    pub family: String,
    pub size: u16,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "monospace".to_string(),
            size: 11,
        }
    }
}

pub(crate) fn parse_font(config: &Reader) -> Font {
    let defaults = Font::default();
    let family = config
        .optional::<String>("font.family")
        .map(|family| family.trim().to_string())
        .filter(|family| !family.is_empty())
        .unwrap_or(defaults.family);
    Font {
        family,
        size: config.ranged("font.size", u32::from(defaults.size), 6..=96) as u16,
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
    fn parses_family_with_weight_suffix_and_size() {
        let config = RuneConfig::from_str(
            r#"
font:
  family "CommitMono Nerd Font Bold"
  size 12
end
"#,
        )
        .unwrap();

        assert_eq!(
            parse_font(&reader(&config)),
            Font {
                family: "CommitMono Nerd Font Bold".to_string(),
                size: 12,
            }
        );
    }
}
