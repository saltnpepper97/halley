//! Commands that do what a key does: window states, zoom, pins, Tiling, Browse
//! and Carry. They only turn words into a request.

use halley_ipc::{
    BrowseRequest, CarryRequest, ControlDirection, ControlRequest, Request, TilingRequest,
    WindowRequest, WindowSelector, WindowState, ZoomChange,
};

use super::window::parse_flags;
use super::{Action, Topic};
use crate::api::selector_wire;

/// What to ask for, and the capability a compositor needs for it.
fn act(capability: &'static str, request: Request) -> Result<Action, String> {
    Ok(Action::Act {
        capability,
        request: Box::new(request),
    })
}

fn direction(word: &str) -> Option<ControlDirection> {
    match word {
        "left" => Some(ControlDirection::Left),
        "right" => Some(ControlDirection::Right),
        "up" => Some(ControlDirection::Up),
        "down" => Some(ControlDirection::Down),
        _ => None,
    }
}

fn required_direction(args: &[String], what: &str) -> Result<ControlDirection, String> {
    args.first()
        .and_then(|word| direction(word))
        .ok_or_else(|| format!("{what} requires left, right, up or down"))
}

fn asks_for_help(args: &[String]) -> bool {
    args.is_empty() || args.iter().any(|arg| arg == "-h" || arg == "--help")
}

type Flags = (Option<WindowSelector>, Option<String>);

fn flags(args: &[String], allow_selector: bool) -> Result<Flags, String> {
    let (selector, output, json) = parse_flags(args, allow_selector)?;
    if json {
        return Err("--json is supported only by commands that list something".into());
    }
    Ok((selector.map(selector_wire), output))
}

fn output(args: &[String]) -> Result<Option<String>, String> {
    flags(args, false).map(|(_, output)| output)
}

/// A selector, for commands where a monitor means nothing.
fn selector(args: &[String]) -> Result<Option<WindowSelector>, String> {
    match flags(args, true)? {
        (selector, None) => Ok(selector),
        _ => Err("this command does not take a monitor".into()),
    }
}

fn nothing(args: &[String]) -> Result<(), String> {
    match args.first() {
        Some(unexpected) => Err(format!("unexpected argument {unexpected:?}")),
        None => Ok(()),
    }
}

/// `on`, `off` or `toggle`, which is also what no word means, and the rest.
fn switch<'a>(args: &'a [String], [on, off]: [&str; 2]) -> (Option<bool>, &'a [String]) {
    match args.first().map(String::as_str) {
        Some(word) if word == on => (Some(true), &args[1..]),
        Some(word) if word == off => (Some(false), &args[1..]),
        Some("toggle") => (None, &args[1..]),
        _ => (None, args),
    }
}

/// The `window` commands that are not about finding, moving or closing one.
pub(super) fn window(command: &str, args: &[String]) -> Option<Result<Action, String>> {
    let state = match command {
        "fullscreen" => WindowState::Fullscreen,
        "maximize" => WindowState::Maximized,
        "pin" => WindowState::Pinned,
        "resize" => return Some(resize(args)),
        "focus" => {
            let direction = direction(args.first()?)?;
            return Some(nothing(&args[1..]).and_then(|()| {
                let request = ControlRequest::WindowFocus(direction);
                act("window-focus-v1", Request::Control(request))
            }));
        }
        _ => return None,
    };
    let (on, rest) = switch(args, ["on", "off"]);
    Some(flags(rest, true).and_then(|(selector, output)| {
        let request = WindowRequest::SetState {
            state,
            on,
            selector,
            output,
        };
        act("window-state-v1", Request::Window(request))
    }))
}

fn resize(args: &[String]) -> Result<Action, String> {
    let direction = required_direction(args, "window resize")?;
    let (selector, output) = flags(&args[1..], true)?;
    let request = WindowRequest::Resize {
        direction,
        selector,
        output,
    };
    act("window-state-v1", Request::Window(request))
}

pub(super) fn zoom(args: &[String]) -> Result<Action, String> {
    if asks_for_help(args) {
        return Ok(Action::ActHelp(Topic::Zoom));
    }
    let change = match args[0].as_str() {
        "in" => ZoomChange::In,
        "out" => ZoomChange::Out,
        "reset" => ZoomChange::Reset,
        "fit" => {
            nothing(&args[1..])?;
            ZoomChange::Fit
        }
        other => return Err(format!("unknown zoom command {other:?}")),
    };
    let output = output(&args[1..])?;
    act(
        "zoom-v1",
        Request::Control(ControlRequest::Zoom { change, output }),
    )
}

pub(super) fn pins(args: &[String]) -> Result<Action, String> {
    if asks_for_help(args) {
        return Ok(Action::ActHelp(Topic::Pins));
    }
    let (shown, rest) = switch(args, ["show", "hide"]);
    if rest.len() == args.len() {
        return Err(format!("unknown pins command {:?}", args[0]));
    }
    let output = output(rest)?;
    act(
        "pins-v1",
        Request::Control(ControlRequest::Pins { shown, output }),
    )
}

pub(super) fn tiling(args: &[String]) -> Result<Action, String> {
    if asks_for_help(args) {
        return Ok(Action::ActHelp(Topic::Tiling));
    }
    let rest = &args[1..];
    let request = match args[0].as_str() {
        "on" | "off" | "toggle" => {
            let (on, rest) = switch(args, ["on", "off"]);
            TilingRequest::Set {
                on,
                output: output(rest)?,
            }
        }
        word @ ("tile" | "float") => {
            let (selector, output) = flags(rest, true)?;
            TilingRequest::Tile {
                tiled: word == "tile",
                selector,
                output,
            }
        }
        "move" => {
            let direction = required_direction(rest, "tiling move")?;
            let (selector, output) = flags(&rest[1..], true)?;
            TilingRequest::Move {
                direction,
                selector,
                output,
            }
        }
        "trade" => {
            let direction = required_direction(rest, "tiling trade")?;
            let (selector, output) = flags(&rest[1..], true)?;
            TilingRequest::Trade {
                direction,
                selector,
                output,
            }
        }
        "drop-behind" => TilingRequest::DropBehind {
            output: output(rest)?,
        },
        "fetch-behind" => TilingRequest::FetchBehind {
            output: output(rest)?,
        },
        // `rotate` is the older name.
        "flip" | "rotate" => TilingRequest::Flip {
            output: output(rest)?,
        },
        "undo" => TilingRequest::Undo {
            output: output(rest)?,
        },
        "even" => TilingRequest::Even {
            output: output(rest)?,
        },
        other => return Err(format!("unknown tiling command {other:?}")),
    };
    act("tiling-v1", Request::Tiling(request))
}

pub(super) fn browse(args: &[String]) -> Result<Action, String> {
    if asks_for_help(args) {
        return Ok(Action::ActHelp(Topic::Browse));
    }
    let rest = &args[1..];
    let request = match args[0].as_str() {
        "open" | "close" | "toggle" => {
            let (open, rest) = switch(args, ["open", "close"]);
            BrowseRequest::Show {
                open,
                output: output(rest)?,
            }
        }
        "bring" => {
            let (selector, output) = flags(rest, true)?;
            BrowseRequest::Bring {
                selector: selector.ok_or("browse bring requires a window, such as app:firefox")?,
                output,
            }
        }
        "send-back" => BrowseRequest::SendBack {
            selector: selector(rest)?,
        },
        other => return Err(format!("unknown browse command {other:?}")),
    };
    act("browse-v1", Request::Browse(request))
}

pub(super) fn carry(args: &[String]) -> Result<Action, String> {
    if asks_for_help(args) {
        return Ok(Action::ActHelp(Topic::Carry));
    }
    let rest = &args[1..];
    let request = match args[0].as_str() {
        "pick-up" => CarryRequest::PickUp {
            selector: selector(rest)?,
        },
        "put-down" if rest.first().is_some_and(|word| word == "all") => {
            nothing(&rest[1..])?;
            CarryRequest::PutDownAll
        }
        "put-down" => CarryRequest::PutDown {
            selector: selector(rest)?,
        },
        "drawer" => {
            nothing(rest)?;
            CarryRequest::Drawer
        }
        other => return Err(format!("unknown carry command {other:?}")),
    };
    act("carry-v1", Request::Carry(request))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(line: &str) -> Result<Request, String> {
        let args = line
            .split_whitespace()
            .map(str::to_string)
            .collect::<Vec<_>>();
        match super::super::parse(&args)? {
            Action::Act { request, .. } => Ok(*request),
            other => panic!("{line}: {other:?}"),
        }
    }

    fn app(name: &str) -> WindowSelector {
        WindowSelector::App(name.into())
    }

    #[test]
    fn words_become_what_they_say() {
        let dp1 = || Some("DP-1".to_string());
        let set = |on, output| Request::Tiling(TilingRequest::Set { on, output });
        for (line, request) in [
            ("tiling on", set(Some(true), None)),
            ("tiling off -o DP-1", set(Some(false), dp1())),
            ("tiling toggle", set(None, None)),
            (
                "tiling float app:foot",
                Request::Tiling(TilingRequest::Tile {
                    tiled: false,
                    selector: Some(app("foot")),
                    output: None,
                }),
            ),
            (
                "tiling rotate",
                Request::Tiling(TilingRequest::Flip { output: None }),
            ),
            (
                "tiling undo -o DP-1",
                Request::Tiling(TilingRequest::Undo { output: dp1() }),
            ),
            (
                "tiling trade up app:foot",
                Request::Tiling(TilingRequest::Trade {
                    direction: ControlDirection::Up,
                    selector: Some(app("foot")),
                    output: None,
                }),
            ),
            (
                "tiling move left",
                Request::Tiling(TilingRequest::Move {
                    direction: ControlDirection::Left,
                    selector: None,
                    output: None,
                }),
            ),
            (
                "browse bring app:firefox -o DP-1",
                Request::Browse(BrowseRequest::Bring {
                    selector: app("firefox"),
                    output: dp1(),
                }),
            ),
            (
                "browse open",
                Request::Browse(BrowseRequest::Show {
                    open: Some(true),
                    output: None,
                }),
            ),
            (
                "carry pick-up 7",
                Request::Carry(CarryRequest::PickUp {
                    selector: Some(WindowSelector::Id(7)),
                }),
            ),
            (
                "carry put-down all",
                Request::Carry(CarryRequest::PutDownAll),
            ),
            (
                "window fullscreen",
                Request::Window(WindowRequest::SetState {
                    state: WindowState::Fullscreen,
                    on: None,
                    selector: None,
                    output: None,
                }),
            ),
            (
                "window pin off app:mpv -o DP-1",
                Request::Window(WindowRequest::SetState {
                    state: WindowState::Pinned,
                    on: Some(false),
                    selector: Some(app("mpv")),
                    output: dp1(),
                }),
            ),
            (
                "window focus left",
                Request::Control(ControlRequest::WindowFocus(ControlDirection::Left)),
            ),
            (
                "zoom out -o DP-1",
                Request::Control(ControlRequest::Zoom {
                    change: ZoomChange::Out,
                    output: dp1(),
                }),
            ),
            (
                "pins hide",
                Request::Control(ControlRequest::Pins {
                    shown: Some(false),
                    output: None,
                }),
            ),
        ] {
            assert_eq!(parsed(line), Ok(request), "{line}");
        }
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for line in [
            "tiling sideways",
            "tiling on app:foot",
            "tiling move",
            "browse bring",
            "browse send-back -o DP-1",
            "carry put-down all app:foot",
            "carry drawer now",
            "window resize",
            "window focus left app:foot",
            "zoom fit -o DP-1",
            "pins app:foot",
            "window pin --json",
        ] {
            let args = line
                .split_whitespace()
                .map(str::to_string)
                .collect::<Vec<_>>();
            assert!(super::super::parse(&args).is_err(), "{line}");
        }
    }
}
