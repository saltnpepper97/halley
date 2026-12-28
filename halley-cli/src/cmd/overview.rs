use std::collections::BTreeMap;
use std::process::ExitCode;
use std::sync::mpsc;

use halley_ipc::{OverviewRequest, OverviewRoom, Request};
use serde::Deserialize;

use super::Action;
use crate::api::{Client, Error, ErrorKind, Result as ApiResult};

pub(super) fn parse(args: &[String]) -> Result<Action, String> {
    let Some(command) = args.first() else {
        return Ok(Action::OverviewHelp);
    };
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        return Ok(Action::OverviewHelp);
    }
    if let Some(unexpected) = args.get(1) {
        return Err(format!("unexpected argument {unexpected:?}"));
    }
    let open = match command.as_str() {
        "open" => Some(true),
        "close" => Some(false),
        "toggle" => None,
        "frame" => return Ok(Action::OverviewFrame),
        other => return Err(format!("unknown overview command {other:?}")),
    };
    Ok(Action::Act {
        capability: "overview-v1",
        request: Box::new(Request::Overview(OverviewRequest::Set { open })),
    })
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Margins {
    top: u32,
    right: u32,
    bottom: u32,
    left: u32,
}

impl From<Margins> for halley_ipc::Margins {
    fn from(v: Margins) -> Self {
        Self {
            top: v.top,
            right: v.right,
            bottom: v.bottom,
            left: v.left,
        }
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Room {
    margins: Margins,
    outputs: BTreeMap<String, Margins>,
}

fn room(line: &str) -> Result<OverviewRoom, serde_json::Error> {
    let room = serde_json::from_str::<Room>(line)?;
    Ok(OverviewRoom {
        margins: room.margins.into(),
        outputs: room
            .outputs
            .into_iter()
            .map(|(name, margins)| (name, margins.into()))
            .collect(),
    })
}

enum Heard {
    Line(String),
    InputEnded,
    /// The connection with this number ended.
    HalleyLeft(u64),
}

/// Ask for the frame with the room each line of standard input says, until it ends.
pub fn frame(client: &Client) -> ApiResult<ExitCode> {
    let (sender, heard) = mpsc::channel();
    let lines = sender.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines().map_while(Result::ok) {
            if lines.send(Heard::Line(line)).is_err() {
                return;
            }
        }
        let _ = lines.send(Heard::InputEnded);
    });
    let mut number = 0;
    let mut held: Option<halley_ipc::Closer> = None;
    for heard in heard {
        match heard {
            Heard::Line(line) if line.trim().is_empty() => {}
            Heard::Line(line) => {
                let room = room(&line)
                    .map_err(|error| Error::new(ErrorKind::InvalidRequest, error.to_string()))?;
                let mut connection = client.frame_overview(room)?;
                let closer = connection
                    .closer()
                    .map_err(|error| Error::new(ErrorKind::Connection, error.to_string()))?;
                number += 1;
                let (mine, sender) = (number, sender.clone());
                std::thread::spawn(move || {
                    // Nothing is ever sent, so this waits for the end.
                    while connection.receive().is_ok() {}
                    let _ = sender.send(Heard::HalleyLeft(mine));
                });
                // Only now, so that there is always one that asks.
                if let Some(before) = held.replace(closer) {
                    before.close();
                }
            }
            Heard::InputEnded => return Ok(ExitCode::SUCCESS),
            Heard::HalleyLeft(which) if which == number => {
                return Err(Error::new(ErrorKind::Connection, "Halley went away"));
            }
            Heard::HalleyLeft(_) => {}
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Action, String> {
        super::parse(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn commands_open_close_and_hold_the_frame() {
        let set = |open| {
            Ok(Action::Act {
                capability: "overview-v1",
                request: Box::new(Request::Overview(OverviewRequest::Set { open })),
            })
        };
        assert_eq!(parse(&["open"]), set(Some(true)));
        assert_eq!(parse(&["close"]), set(Some(false)));
        assert_eq!(parse(&["toggle"]), set(None));
        assert_eq!(parse(&["frame"]), Ok(Action::OverviewFrame));
        assert_eq!(parse(&[]), Ok(Action::OverviewHelp));
        assert!(parse(&["open", "now"]).is_err());
        assert!(parse(&["shut"]).is_err());
    }

    #[test]
    fn a_line_says_the_room_and_a_wrong_name_is_refused() {
        let room = room(r#"{"margins":{"left":408},"outputs":{"DP-2":{"top":10}}}"#).unwrap();
        assert_eq!((room.margins.left, room.margins.top), (408, 0));
        assert_eq!(room.outputs[0].0, "DP-2");
        assert_eq!(room.outputs[0].1.top, 10);
        assert!(super::room(r#"{"margin":{}}"#).is_err());
        assert!(super::room(r#"{"margins":{"left":-1}}"#).is_err());
    }
}
