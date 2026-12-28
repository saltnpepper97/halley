use std::collections::BTreeMap;

use halley_core::workspace::{Layout, Layouts, MAX_WORKSPACES, same_name};
use rune_cfg::ast::Value;

use crate::problem::{Place, Problem};
use crate::reader::Reader;

/// Numbered workspaces. Every monitor has its own set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Workspaces {
    /// How many each monitor has, and their names.
    pub layouts: Layouts,
    /// Whether sending a window to another workspace also takes you there.
    pub follow_moved_window: bool,
    /// Whether the key of the workspace that is showing goes back to the one
    /// before.
    pub back_and_forth: bool,
}

impl Default for Workspaces {
    fn default() -> Self {
        Self {
            layouts: Layouts::default(),
            follow_moved_window: false,
            back_and_forth: true,
        }
    }
}

/// What a `view.output` block says about the workspaces of its monitor. The
/// rest comes from `workspaces:`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutputWorkspaces {
    pub count: Option<u8>,
    pub names: Option<Vec<String>>,
}

pub(crate) fn parse_workspaces(
    config: &Reader,
    outputs: BTreeMap<String, OutputWorkspaces>,
) -> Workspaces {
    let defaults = Workspaces::default();
    let count = config.ranged(
        "workspaces.count",
        u32::from(defaults.layouts.common.count()),
        1..=u32::from(MAX_WORKSPACES),
    ) as u8;
    let names = config
        .checked("workspaces.names", "a list", |value| Some(value.clone()))
        .map(|value| {
            config.section(
                parse_names(&value)
                    .map_err(|message| Problem::setting("workspaces.names", message)),
            )
        })
        .unwrap_or_default();
    if names.len() > usize::from(count) {
        config.warn(Problem::setting("workspaces.names", unused(&names, count)));
    }
    let outputs = outputs
        .into_iter()
        .map(|(output, own)| {
            let count = own.count.unwrap_or(count);
            if let Some(own) = own
                .names
                .as_ref()
                .filter(|own| own.len() > usize::from(count))
            {
                config.warn(Problem {
                    place: Place::Quoted(own[usize::from(count)].clone()),
                    message: format!(
                        "view.output {output:?}: workspace-names {}",
                        unused(own, count)
                    ),
                });
            }
            let names = own.names.unwrap_or_else(|| names.clone());
            (output, Layout::new(count, names))
        })
        .collect();
    Workspaces {
        layouts: Layouts {
            common: Layout::new(count, names),
            outputs,
        },
        follow_moved_window: config.get(
            "workspaces.follow-moved-window",
            defaults.follow_moved_window,
        ),
        back_and_forth: config.get("workspaces.back-and-forth", defaults.back_and_forth),
    }
}

fn unused(names: &[String], count: u8) -> String {
    format!(
        "has {} names for {count} workspaces; the rest are not used",
        names.len()
    )
}

/// The names of workspaces from the first one on. An empty name, or a
/// workspace's own number, leaves it without one. The error completes
/// "names ...".
pub(crate) fn parse_names(value: &Value) -> Result<Vec<String>, String> {
    let Value::Array(items) = value else {
        return Err("must be a list, such as [\"web\", \"code\"]".to_string());
    };
    let mut names: Vec<String> = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        let name = match item {
            Value::String(name) => name.trim().to_string(),
            Value::Number(number) => number.to_string(),
            _ => return Err("must hold only names in quotes".to_string()),
        };
        let name = match name.parse::<usize>() {
            Ok(number) if number == index + 1 => String::new(),
            Ok(_) => {
                return Err(format!(
                    "calls workspace {} {name:?}, but a name cannot be another number",
                    index + 1
                ));
            }
            Err(_) => name,
        };
        if name.chars().any(char::is_control) {
            return Err(format!(
                "has a name with a line break or tab in it: {name:?}"
            ));
        }
        if !name.is_empty() && names.iter().any(|other| same_name(other, &name)) {
            return Err(format!("has {name:?} twice"));
        }
        names.push(name);
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune_cfg::RuneConfig;

    fn config(src: &str) -> RuneConfig {
        let keys = if src.contains("keybinds:") {
            ""
        } else {
            "keybinds:\n  \"super+q\" \"quit\"\nend\n"
        };
        RuneConfig::from_str(&format!("{keys}{src}")).unwrap()
    }

    fn parse(src: &str) -> crate::RuntimeConfig {
        crate::parse_runtime_config(&config(src)).unwrap()
    }

    fn findings(src: &str) -> (Vec<String>, Vec<String>) {
        let (_, findings) = crate::runtime::parse(&config(src)).unwrap();
        let messages = |problems: Vec<Problem>| problems.into_iter().map(|p| p.message).collect();
        (messages(findings.errors), messages(findings.warnings))
    }

    #[test]
    fn parses_and_clamps_the_count() {
        let count = |src: &str| parse(src).workspaces.layouts.common.count();
        assert_eq!(
            parse("workspaces:\nend\n").workspaces,
            Workspaces::default()
        );
        assert_eq!(count("workspaces:\n  count 0\nend\n"), 1);
        assert_eq!(count("workspaces:\n  count 99\nend\n"), MAX_WORKSPACES);
        let some = parse(
            "workspaces:\n  count 4\n  follow-moved-window true\n  back-and-forth false\nend\n",
        )
        .workspaces;
        assert_eq!(some.layouts.common.count(), 4);
        assert!(some.follow_moved_window && !some.back_and_forth);
    }

    #[test]
    fn a_monitor_can_have_its_own_count_and_names() {
        let layouts = parse(
            r#"
workspaces:
  count 5
  names ["web", "2", "", "chat"]
end
view:
  output:
    name "DP-1"
    workspaces 2
  end
  output:
    name "DP-2"
    workspace-names ["games"]
  end
end
"#,
        )
        .workspaces
        .layouts;
        assert_eq!(layouts.common.names(), ["web", "", "", "chat"]);
        assert_eq!(layouts.on("HDMI-A-1"), &layouts.common);
        assert_eq!(layouts.on("DP-1").count(), 2);
        assert_eq!(layouts.on("DP-1").names(), layouts.common.names());
        assert_eq!(layouts.on("DP-2").count(), 5);
        assert_eq!(layouts.on("DP-2").names(), ["games"]);
    }

    #[test]
    fn names_that_cannot_work_are_errors() {
        for (names, problem) in [
            ("\"web\"", "must be a list"),
            ("[true]", "only names in quotes"),
            ("[\"3\"]", "cannot be another number"),
            ("[\"web\", \"Web\"]", "twice"),
        ] {
            for source in [
                format!("workspaces:\n  names {names}\nend\n"),
                format!(
                    "view:\n  output:\n    name \"DP-1\"\n    workspace-names {names}\n  end\nend\n"
                ),
            ] {
                let (errors, _) = findings(&source);
                assert_eq!(errors.len(), 1, "{source}: {errors:?}");
                assert!(errors[0].contains(problem), "{errors:?}");
            }
        }
        let (errors, _) =
            findings("view:\n  output:\n    name \"DP-1\"\n    workspaces 11\n  end\nend\n");
        assert!(errors[0].contains("from 1 through 10"), "{errors:?}");
    }

    #[test]
    fn more_names_than_workspaces_only_warn() {
        let (errors, warnings) = findings(
            "workspaces:\n  count 1\n  names [\"a\", \"b\"]\nend\nview:\n  output:\n    name \"DP-1\"\n    workspace-names [\"c\", \"d\"]\n  end\nend\n",
        );
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(warnings.len(), 2, "{warnings:?}");
    }

    #[test]
    fn keys_and_rules_can_use_a_name() {
        let source = |action: &str, rule: &str| {
            format!(
                "workspaces:\n  names [\"web\", \"My code\"]\nend\nkeybinds:\n  \"super+a\" \"{action}\"\nend\nrules:\n  window-rule:\n    app-id \"app\"\n    open-on-workspace \"{rule}\"\n  end\nend\n"
            )
        };
        let name = |name: &str| crate::WorkspaceTarget::Name(name.to_string());
        for (action, expected) in [
            ("workspace-web", crate::Action::Workspace(name("web"))),
            (
                "move-to-workspace-my code",
                crate::Action::MoveToWorkspace(name("my code")),
            ),
        ] {
            let source = source(action, "WEB");
            let config = parse(&source);
            assert_eq!(config.keybinds.binds[0].action, expected);
            assert_eq!(config.window_rules[0].open_on_workspace, Some(name("WEB")));
            assert_eq!(findings(&source).1, Vec::<String>::new());
        }
        let (errors, warnings) = findings(&source("workspace-wbe", "mail"));
        assert!(
            errors[0].contains("no workspace is called \"mail\""),
            "{errors:?}"
        );
        assert!(
            warnings[0].contains("did you mean `workspace-web`"),
            "{warnings:?}"
        );
    }
}
