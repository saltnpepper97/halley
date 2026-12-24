use crate::reader::Reader;

/// The Alt+Tab switcher.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AltTab {
    /// Whether it lists the windows on every monitor, not just the one in use.
    pub all_monitors: bool,
}

pub(crate) fn parse_alt_tab(config: &Reader) -> AltTab {
    let defaults = AltTab::default();
    AltTab {
        all_monitors: config.get("alt-tab.all-monitors", defaults.all_monitors),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    #[test]
    fn lists_one_monitor_unless_told_otherwise() {
        let parse = |src: &str| {
            parse_alt_tab(&Reader::new(&RuneConfig::from_str(src).unwrap()).unwrap()).all_monitors
        };
        assert!(!parse("alt-tab:\nend\n"));
        assert!(parse("alt-tab:\n  all-monitors true\nend\n"));
    }
}
