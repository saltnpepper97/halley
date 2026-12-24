use halley_api::WindowSelector;

use super::{Action, window};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceCommand {
    List {
        output: Option<String>,
        json: bool,
    },
    Switch {
        number: u8,
        output: Option<String>,
    },
    Move {
        number: u8,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
}

pub(super) fn parse(args: &[String]) -> Result<Action, String> {
    if args.is_empty() || args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Ok(Action::WorkspaceHelp);
    }
    let command = args[0].as_str();
    let command = match command {
        "list" => {
            let (_, output, json) = window::parse_flags(&args[1..], false)?;
            WorkspaceCommand::List { output, json }
        }
        "switch" | "move" => {
            let number = args
                .get(1)
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| format!("workspace {command} requires a workspace number"))?;
            let (selector, output, json) = window::parse_flags(&args[2..], command == "move")?;
            if json {
                return Err("--json is supported only by workspace list".to_string());
            }
            if command == "move" {
                WorkspaceCommand::Move {
                    number,
                    selector,
                    output,
                }
            } else {
                WorkspaceCommand::Switch { number, output }
            }
        }
        other => return Err(format!("unknown workspace command {other:?}")),
    };
    Ok(Action::Workspace(command))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Action, String> {
        parse(
            &line
                .split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn parses_workspace_commands() {
        assert_eq!(
            parsed("list -o DP-1 --json"),
            Ok(Action::Workspace(WorkspaceCommand::List {
                output: Some("DP-1".into()),
                json: true,
            }))
        );
        assert_eq!(
            parsed("switch 3"),
            Ok(Action::Workspace(WorkspaceCommand::Switch {
                number: 3,
                output: None,
            }))
        );
        assert_eq!(
            parsed("move 10 app:firefox"),
            Ok(Action::Workspace(WorkspaceCommand::Move {
                number: 10,
                selector: Some(WindowSelector::App("firefox".into())),
                output: None,
            }))
        );
        assert_eq!(parsed(""), Ok(Action::WorkspaceHelp));
    }

    #[test]
    fn rejects_incomplete_workspace_commands() {
        for line in [
            "switch",
            "switch web",
            "switch 1 latest",
            "move 2 --json",
            "make 3",
        ] {
            assert!(parsed(line).is_err(), "{line}");
        }
    }
}
