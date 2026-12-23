use halley_core::workspace::MAX_WORKSPACES;
use rune_cfg::RuneConfig;

/// Numbered workspaces. Every monitor has its own set of `count`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Workspaces {
    pub count: u8,
    /// Whether sending a window to another workspace also takes you there.
    pub follow_moved_window: bool,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self {
            count: MAX_WORKSPACES,
            follow_moved_window: false,
        }
    }
}

pub fn parse_workspaces(config: &RuneConfig) -> Workspaces {
    let defaults = Workspaces::default();
    Workspaces {
        count: config
            .get_or("workspaces.count", u64::from(defaults.count))
            .clamp(1, u64::from(MAX_WORKSPACES)) as u8,
        follow_moved_window: config.get_or(
            "workspaces.follow-moved-window",
            defaults.follow_moved_window,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_clamps_the_count() {
        let parse = |src: &str| parse_workspaces(&RuneConfig::from_str(src).unwrap());
        assert_eq!(parse("workspaces:\nend\n"), Workspaces::default());
        assert_eq!(parse("workspaces:\n  count 0\nend\n").count, 1);
        assert_eq!(
            parse("workspaces:\n  count 99\nend\n").count,
            MAX_WORKSPACES
        );
        assert_eq!(
            parse("workspaces:\n  count 4\n  follow-moved-window true\nend\n"),
            Workspaces {
                count: 4,
                follow_moved_window: true,
            }
        );
    }
}
