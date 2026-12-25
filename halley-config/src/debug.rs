use crate::reader::Reader;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Debug {
    pub overlay_fps: bool,
    /// Suppress linux-drm-syncobj-v1 advertisement for the entire session.
    /// This startup-only workaround does not change on configuration reload.
    pub disable_explicit_sync: bool,
}

pub(crate) fn parse_debug(config: &Reader) -> Debug {
    let defaults = Debug::default();
    Debug {
        overlay_fps: config.get("debug.overlay-fps", defaults.overlay_fps),
        disable_explicit_sync: config.get(
            "debug.disable-explicit-sync",
            defaults.disable_explicit_sync,
        ),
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
    fn explicit_sync_opt_out_is_disabled_by_default_and_accepts_both_values() {
        for (source, disabled) in [
            ("", false),
            ("debug:\n  overlay-fps true\nend\n", false),
            ("debug:\n  disable-explicit-sync false\nend\n", false),
            ("debug:\n  disable-explicit-sync true\nend\n", true),
        ] {
            let config = RuneConfig::from_str(source).unwrap();
            assert_eq!(
                parse_debug(&reader(&config)).disable_explicit_sync,
                disabled
            );
        }
    }
}
