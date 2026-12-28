use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use rune_cfg::RuneConfig;

use crate::alt_tab::parse_alt_tab;
use crate::animations::parse_animations;
use crate::attention::parse_attention;
use crate::background::parse_background;
use crate::browse::parse_browse;
use crate::carry::parse_carry;
use crate::cursor::parse_cursor;
use crate::debug::parse_debug;
use crate::decay::parse_decay;
use crate::decorations::parse_decorations;
use crate::effects::parse_effects;
use crate::field::parse_field;
use crate::font::parse_font;
use crate::overlays::parse_overlays;
use crate::overview::parse_overview;
use crate::problem::Problem;
use crate::reader::{Findings, Reader};
use crate::screenshot::parse_screenshot;
use crate::tiling::parse_tiling;
use crate::workspaces::parse_workspaces;
use crate::{
    Animations, Attention, Autostart, Background, Browse, Carry, ConfigDiagnostic, Cursor, Debug,
    Decay, Decorations, Effects, Field, Font, Input, Keybinds, LayerRule, OutputConfig, Overlays,
    Screenshot, Tiling, ViewConfig, WindowRule, Workspaces, parse_autostart, parse_env,
    parse_input, parse_keybinds, parse_rules, parse_view_checked,
};

/// One validated snapshot of every setting the running compositor currently
/// understands. Loading the file once avoids independently parsing the same
/// bytes for each subsystem and gives live reload a single atomic unit.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RuntimeConfig {
    pub env: BTreeMap<String, String>,
    pub autostart: Autostart,
    pub keybinds: Keybinds,
    pub decorations: Decorations,
    pub background: Background,
    pub window_rules: Vec<WindowRule>,
    pub layer_rules: Vec<LayerRule>,
    pub field: Field,
    pub workspaces: Workspaces,
    pub screenshot: Screenshot,
    pub cursor: Cursor,
    pub input: Input,
    pub animations: Animations,
    pub alt_tab: crate::AltTab,
    pub decay: Decay,
    pub attention: Attention,
    pub overview: crate::Overview,
    pub browse: Browse,
    pub carry: Carry,
    pub tiling: Tiling,
    pub font: Font,
    pub overlays: Overlays,
    pub effects: Effects,
    pub debug: Debug,
    pub outputs: Vec<OutputConfig>,
}

#[derive(Debug)]
pub enum RuntimeConfigError {
    /// The file could not be read or is not valid Rune.
    Rune(rune_cfg::RuneError),
    /// Every setting whose value Halley cannot use.
    Settings(Vec<Problem>),
}

impl fmt::Display for RuntimeConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rune(error) => write!(f, "{error}"),
            Self::Settings(problems) => {
                for (index, problem) in problems.iter().enumerate() {
                    let separator = if index == 0 { "" } else { "; " };
                    write!(f, "{separator}{problem}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for RuntimeConfigError {}

impl From<rune_cfg::RuneError> for RuntimeConfigError {
    fn from(value: rune_cfg::RuneError) -> Self {
        Self::Rune(value)
    }
}

/// Reads every section and collects everything wrong with them. A section
/// with an error holds defaults, so use the result only without errors.
pub(crate) fn parse(config: &RuneConfig) -> Result<(RuntimeConfig, Findings), rune_cfg::RuneError> {
    let reader = Reader::new(config)?;
    let ViewConfig {
        outputs,
        carry_sides,
        workspaces,
    } = reader.section(parse_view_checked(config));
    let rules = reader.section(parse_rules(config));
    let workspaces = parse_workspaces(&reader, workspaces);
    let mut keybinds = reader.section(parse_keybinds(config));
    for bind in &mut keybinds.binds {
        crate::parse::use_workspace_name(&mut bind.action, &workspaces.layouts);
        if let Some(problem) = crate::parse::mistyped_action(&bind.action, &workspaces.layouts) {
            reader.warn(problem);
        }
    }
    reader.section(crate::rules::check_workspaces(
        &rules.windows,
        &workspaces.layouts,
    ));
    let runtime = RuntimeConfig {
        env: reader.section(parse_env(config)),
        autostart: reader.section(parse_autostart(config)),
        keybinds,
        decorations: parse_decorations(&reader),
        background: parse_background(&reader),
        window_rules: rules.windows,
        layer_rules: rules.layers,
        field: parse_field(&reader),
        workspaces,
        screenshot: parse_screenshot(&reader),
        cursor: parse_cursor(&reader),
        input: reader.section(parse_input(config)),
        animations: parse_animations(&reader),
        alt_tab: parse_alt_tab(&reader),
        decay: parse_decay(&reader),
        attention: parse_attention(&reader),
        overview: parse_overview(&reader),
        browse: parse_browse(&reader),
        carry: parse_carry(&reader, carry_sides),
        tiling: parse_tiling(&reader),
        font: parse_font(&reader),
        overlays: parse_overlays(&reader),
        effects: parse_effects(&reader),
        debug: parse_debug(&reader),
        outputs,
    };
    Ok((runtime, reader.finish(config.document())))
}

pub fn parse_runtime_config(config: &RuneConfig) -> Result<RuntimeConfig, RuntimeConfigError> {
    let (runtime, findings) = parse(config)?;
    if findings.errors.is_empty() {
        Ok(runtime)
    } else {
        Err(RuntimeConfigError::Settings(findings.errors))
    }
}

pub fn load_runtime_config_at(path: &Path) -> Result<RuntimeConfig, RuntimeConfigError> {
    parse_runtime_config(&RuneConfig::from_file(path)?)
}

/// One attempt at loading a config, with everything there is to tell the user
/// about it.
#[derive(Clone, Debug)]
pub struct CheckedConfig {
    /// The config, or every reason it was rejected.
    pub config: Result<RuntimeConfig, Vec<ConfigDiagnostic>>,
    /// Likely mistakes that do not stop the config from loading.
    pub warnings: Vec<ConfigDiagnostic>,
}

/// Strict, read-only load used by the compositor and `halleyctl config
/// verify`.
pub fn check_config_at(path: &Path) -> CheckedConfig {
    let parsed = RuneConfig::from_file(path).and_then(|config| parse(&config));
    let (runtime, findings) = match parsed {
        Ok(parsed) => parsed,
        Err(error) => {
            return CheckedConfig {
                config: Err(vec![ConfigDiagnostic::from_rune_error(path, &error)]),
                warnings: Vec::new(),
            };
        }
    };
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let locate = |problems: Vec<Problem>| {
        let mut located = problems
            .iter()
            .map(|problem| ConfigDiagnostic::from_problem(path, &source, problem))
            .collect::<Vec<_>>();
        located.sort_by_key(|diagnostic| diagnostic.line.unwrap_or(usize::MAX));
        located
    };
    CheckedConfig {
        warnings: locate(findings.warnings),
        config: if findings.errors.is_empty() {
            Ok(runtime)
        } else {
            Err(locate(findings.errors))
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_supported_sections_as_one_snapshot() {
        let config = RuneConfig::from_str(
            r##"
view:
  output:
    name "DP-1"
    width 2560
    height 1440
  end
end

zoom:
  enabled false
end

screenshot:
  directory "/tmp/screenshots"
end

cursor:
  theme "Breeze"
  size 32
  hide-when-typing true
  hide-on-touch false
  hide-after-ms 750
end

input:
  repeat-rate 45
  focus-mode "hover"
end

env:
  QT_QPA_PLATFORM "wayland"
end

autostart:
  once "waybar"
  once "mako"
  on-reload "notify-send reloaded"
end

decorations:
  border:
    size 7
  end
end

animations:
  enabled false
end

keybinds:
  mod "super"
  "$var.mod+t" "open-terminal"
end
"##,
        )
        .expect("valid Rune config");

        let runtime = parse_runtime_config(&config).unwrap();
        assert_eq!(
            runtime.env,
            BTreeMap::from([("QT_QPA_PLATFORM".to_string(), "wayland".to_string())])
        );
        assert_eq!(runtime.autostart.once, ["waybar", "mako"]);
        assert_eq!(runtime.autostart.on_reload, ["notify-send reloaded"]);
        assert_eq!(runtime.outputs.len(), 1);
        assert!(!runtime.field.zoom.enabled);
        assert_eq!(runtime.screenshot.directory, "/tmp/screenshots");
        assert_eq!(runtime.cursor.theme, "Breeze");
        assert_eq!(runtime.cursor.size, 32);
        assert!(runtime.cursor.hide_when_typing);
        assert!(!runtime.cursor.hide_on_touch);
        assert_eq!(runtime.cursor.hide_after_ms, Some(750));
        assert_eq!(runtime.input.repeat_rate, 45);
        assert_eq!(runtime.input.focus_mode, crate::FocusMode::Hover);
        assert_eq!(runtime.decorations.border_width_px, 7);
        assert!(!runtime.animations.enabled);
        assert_eq!(runtime.keybinds.binds.len(), 1);
    }

    #[test]
    fn valid_keybind_section_is_authoritative_without_embedded_defaults() {
        let config = RuneConfig::from_str(
            r#"
keybinds:
  mod "super"
  "$var.mod+x" "open-terminal"
end
"#,
        )
        .expect("valid Rune config");

        let runtime = parse_runtime_config(&config).unwrap();
        assert_eq!(runtime.background, crate::Background::default());
        assert_eq!(runtime.screenshot, crate::Screenshot::default());
        assert_eq!(runtime.cursor, crate::Cursor::default());
        assert_eq!(runtime.decorations, crate::Decorations::default());
        assert_eq!(runtime.field.zoom, crate::Zoom::default());
        assert_eq!(runtime.keybinds.binds.len(), 1);
        assert_eq!(runtime.keybinds.binds[0].key, "x");
        assert_eq!(
            runtime.keybinds.binds[0].action,
            crate::Action::OpenTerminal
        );
    }
}
