mod act;
mod capture;
pub mod completions;
mod control;
mod events;
pub mod overview;
pub mod portal;
mod window;
mod workspace;

use std::path::PathBuf;

use crate::api::DpmsCommand;
use crate::api::{CaptureTarget, MonitorTarget};

pub use portal::PortalCommand;
pub use window::WindowCommand;
pub use workspace::WorkspaceCommand;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Completions(completions::Shell),
    CompletionsHelp,
    Outputs {
        json: bool,
    },
    Reload,
    Capture {
        target: CaptureTarget,
        silent: bool,
    },
    CaptureHelp,
    Dpms {
        command: DpmsCommand,
        output: Option<String>,
    },
    DpmsHelp,
    Window {
        request: WindowCommand,
        output: WindowOutput,
    },
    WindowHelp,
    Workspace(WorkspaceCommand),
    WorkspaceHelp,
    Act {
        capability: &'static str,
        request: Box<halley_ipc::Request>,
    },
    ActHelp(Topic),
    OverviewFrame,
    OverviewHelp,
    MonitorFocus(MonitorTarget),
    WindowTransfer(crate::api::Direction),
    PanField(crate::api::Direction),
    PanHelp,
    Events(Vec<crate::api::EventTopic>),
    EventsHelp,
    MonitorHelp,
    Portal {
        command: PortalCommand,
        json: bool,
    },
    PortalHelp,
    ConfigEdit(Option<PathBuf>),
    ConfigVerify(Option<PathBuf>),
    ConfigHelp,
    Basics,
    BasicsHelp,
    Quit,
    Version,
    Help,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    Zoom,
    Pins,
    Tiling,
    Browse,
    Carry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowOutput {
    List { json: bool },
    Info { json: bool },
    Ack,
}

pub fn parse(args: &[String]) -> Result<Action, String> {
    let action = match args.first().map(String::as_str) {
        None | Some("--help") | Some("-h") => Action::Help,
        Some("--version") | Some("-V") => Action::Version,
        Some("outputs") => {
            let json = args.get(1).is_some_and(|arg| arg == "--json");
            if let Some(unexpected) = args.get(1 + usize::from(json)) {
                return Err(format!("unexpected argument {unexpected:?}"));
            }
            return Ok(Action::Outputs { json });
        }
        Some("reload") => Action::Reload,
        Some("capture") => return capture::parse(&args[1..]),
        Some("completions") => return completions::parse(&args[1..]),
        Some("dpms") => return parse_dpms(&args[1..]),
        // `node` is what this command was called up to 0.9.
        Some("window" | "node") => return window::parse(&args[1..]),
        Some("workspace") => return workspace::parse(&args[1..]),
        Some("zoom") => return act::zoom(&args[1..]),
        Some("pins") => return act::pins(&args[1..]),
        Some("overview") => return overview::parse(&args[1..]),
        Some("tiling") => return act::tiling(&args[1..]),
        Some("browse") => return act::browse(&args[1..]),
        Some("carry") => return act::carry(&args[1..]),
        Some("pan") => return control::parse_pan(&args[1..]),
        Some("monitor") => return control::parse_monitor(&args[1..]),
        Some("events") => return events::parse(&args[1..]),
        Some("portal") => return portal::parse(&args[1..]),
        Some("config") => return parse_config(&args[1..]),
        Some("basics") => {
            if args
                .iter()
                .skip(1)
                .any(|arg| arg == "-h" || arg == "--help")
            {
                return Ok(Action::BasicsHelp);
            }
            if let Some(unexpected) = args.get(1) {
                return Err(format!("unexpected argument {unexpected:?}"));
            }
            Action::Basics
        }
        Some("quit") => Action::Quit,
        Some(other) => return Err(format!("unknown command {other:?}")),
    };

    if let Some(unexpected) = args.get(1) {
        return Err(format!("unexpected argument {unexpected:?}"));
    }
    Ok(action)
}

fn parse_dpms(args: &[String]) -> Result<Action, String> {
    if args.is_empty() || args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Ok(Action::DpmsHelp);
    }

    let mut command = None;
    let mut output = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| "dpms output option requires a connector name".to_string())?;
                if output.replace(value.clone()).is_some() {
                    return Err("dpms output option was specified more than once".to_string());
                }
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown dpms option {value:?}"));
            }
            value if command.is_none() => command = Some(value),
            value => return Err(format!("unexpected dpms argument {value:?}")),
        }
        index += 1;
    }

    let command = match command {
        Some("off") => DpmsCommand::Off,
        Some("on") => DpmsCommand::On,
        Some("toggle") => DpmsCommand::Toggle,
        Some(other) => return Err(format!("unknown dpms command {other:?}")),
        None => return Ok(Action::DpmsHelp),
    };
    Ok(Action::Dpms { command, output })
}

fn parse_config(args: &[String]) -> Result<Action, String> {
    let Some(command) = args.first().map(String::as_str) else {
        return Ok(Action::ConfigHelp);
    };
    if command == "-h" || command == "--help" {
        return Ok(Action::ConfigHelp);
    }
    if command != "edit" && command != "verify" {
        return Err(format!("unknown config command {command:?}"));
    }
    let mut path = None;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => return Ok(Action::ConfigHelp),
            "-c" | "--config" => {
                index += 1;
                let value = args
                    .get(index)
                    .ok_or_else(|| format!("config {command} path option requires a path"))?;
                set_config_path(&mut path, value, command)?;
            }
            value if value.starts_with("--config=") => {
                set_config_path(&mut path, &value["--config=".len()..], command)?;
            }
            value => return Err(format!("unexpected config {command} argument {value:?}")),
        }
        index += 1;
    }
    Ok(match command {
        "edit" => Action::ConfigEdit(path),
        "verify" => Action::ConfigVerify(path),
        _ => unreachable!("config command checked above"),
    })
}

fn set_config_path(path: &mut Option<PathBuf>, value: &str, command: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("config {command} path cannot be empty"));
    }
    if path.replace(PathBuf::from(value)).is_some() {
        return Err(format!(
            "config {command} path was specified more than once"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{WindowMoveDirection, WindowSelector};

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    #[test]
    fn parser_accepts_top_level_commands() {
        assert_eq!(parse(&[]), Ok(Action::Help));
        let outputs = |json| Ok(Action::Outputs { json });
        assert_eq!(parse(&args(&["outputs"])), outputs(false));
        assert_eq!(parse(&args(&["outputs", "--json"])), outputs(true));
        assert!(parse(&args(&["outputs", "--json", "extra"])).is_err());
        assert_eq!(parse(&args(&["--help"])), Ok(Action::Help));
        assert_eq!(parse(&args(&["--version"])), Ok(Action::Version));
        assert_eq!(parse(&args(&["quit"])), Ok(Action::Quit));
        assert!(parse(&args(&["output"])).is_err());
        assert!(parse(&args(&["outputs", "extra"])).is_err());
    }

    #[test]
    fn parser_covers_completions() {
        use completions::Shell;

        for (name, shell) in [
            ("bash", Shell::Bash),
            ("zsh", Shell::Zsh),
            ("fish", Shell::Fish),
        ] {
            assert_eq!(
                parse(&args(&["completions", name])),
                Ok(Action::Completions(shell))
            );
        }
        for tail in [&[][..], &["-h"], &["--help"]] {
            assert_eq!(
                parse(&args(&[&["completions"][..], tail].concat())),
                Ok(Action::CompletionsHelp)
            );
        }
        assert!(parse(&args(&["completions", "BASH"])).is_err());
        assert!(parse(&args(&["completions", "fish", "bash"])).is_err());
    }

    #[test]
    fn parser_covers_dpms_and_config() {
        assert_eq!(
            parse(&args(&["dpms", "-o", "DP-1", "on"])),
            Ok(Action::Dpms {
                command: DpmsCommand::On,
                output: Some("DP-1".to_string()),
            })
        );
        assert_eq!(
            parse(&args(&["config", "verify", "--config=/tmp/two.rune"])),
            Ok(Action::ConfigVerify(Some("/tmp/two.rune".into())))
        );
        assert_eq!(
            parse(&args(&["config", "edit"])),
            Ok(Action::ConfigEdit(None))
        );
        assert_eq!(
            parse(&args(&["config", "edit", "-c", "/tmp/two.rune"])),
            Ok(Action::ConfigEdit(Some("/tmp/two.rune".into())))
        );
        assert!(parse(&args(&["config", "migrate"])).is_err());
        assert!(
            parse(&args(&[
                "config",
                "migrate",
                "--dry-run",
                "-c",
                "/tmp/two.rune"
            ]))
            .is_err()
        );
        assert!(parse(&args(&["dpms", "sleep"])).is_err());
        assert!(parse(&args(&["config", "verify", "-c"])).is_err());
        assert!(parse(&args(&["config", "edit", "--config="])).is_err());
        assert!(parse(&args(&["config", "verify", "--dry-run"])).is_err());
    }

    #[test]
    fn parser_covers_window_state_controls() {
        assert_eq!(
            parse(&args(&["window", "list", "-o", "DP-1", "--json"])),
            Ok(Action::Window {
                request: WindowCommand::List {
                    output: Some("DP-1".into())
                },
                output: WindowOutput::List { json: true },
            })
        );
        assert_eq!(
            parse(&args(&["window", "close", "focused"])),
            Ok(Action::Window {
                request: WindowCommand::Close {
                    selector: Some(WindowSelector::Focused),
                    output: None,
                },
                output: WindowOutput::Ack,
            })
        );
        assert_eq!(
            parse(&args(&["window", "move", "left", "app:firefox"])),
            Ok(Action::Window {
                request: WindowCommand::Move {
                    direction: WindowMoveDirection::Left,
                    distance: None,
                    selector: Some(WindowSelector::App("firefox".into())),
                    output: None,
                },
                output: WindowOutput::Ack,
            })
        );
        assert!(parse(&args(&["window", "collapse", "--json"])).is_err());
    }

    #[test]
    fn the_older_command_name_still_works() {
        for rest in [&["list", "--json"][..], &["move", "left"], &["--help"], &[]] {
            let with = |name| parse(&args(&[&[name], rest].concat()));
            assert_eq!(with("node"), with("window"));
        }
    }

    #[test]
    fn window_move_distance_retains_selectors_and_output_in_any_order() {
        for arguments in [
            vec![
                "window",
                "move",
                "right",
                "--distance",
                "10",
                "app:firefox",
                "-o",
                "DP-1",
            ],
            vec![
                "window",
                "move",
                "right",
                "app:firefox",
                "--output",
                "DP-1",
                "--distance=10",
            ],
        ] {
            assert_eq!(
                parse(&args(&arguments)),
                Ok(Action::Window {
                    request: WindowCommand::Move {
                        direction: WindowMoveDirection::Right,
                        distance: Some(10),
                        selector: Some(WindowSelector::App("firefox".into())),
                        output: Some("DP-1".into()),
                    },
                    output: WindowOutput::Ack,
                })
            );
        }
        for value in ["0", "-1", "1.5", "abc", "2147483648", ""] {
            assert!(parse(&args(&["window", "move", "right", "--distance", value])).is_err());
        }
        for arguments in [
            vec!["window", "move", "right", "--distance"],
            vec![
                "window",
                "move",
                "right",
                "--distance",
                "10",
                "--distance=20",
            ],
            vec!["window", "focus", "--distance", "10"],
            vec!["window", "move", "right", "--distance=10", "--json"],
        ] {
            assert!(parse(&args(&arguments)).is_err());
        }
    }
}
