//! What scripts can ask for that the keys do too. The rules are the same; the difference is that a script hears why nothing happened.

use halley_core::field::WindowId;
use halley_ipc::{
    BrowseRequest, CarryRequest, ControlDirection, Response, ServerError, ServerErrorKind,
    TilingRequest, WindowSelector, WindowState, ZoomChange,
};

use super::workspaces_ipc::output_or_selected;
use super::{Session, SessionDriver, travel};

type Outcome = Result<(), ServerError>;

pub(crate) fn direction(direction: ControlDirection) -> halley_config::Direction {
    match direction {
        ControlDirection::Left => halley_config::Direction::Left,
        ControlDirection::Right => halley_config::Direction::Right,
        ControlDirection::Up => halley_config::Direction::Up,
        ControlDirection::Down => halley_config::Direction::Down,
    }
}

pub(crate) fn set_state<D: SessionDriver>(
    session: &mut Session<D>,
    state: WindowState,
    on: Option<bool>,
    selector: Option<WindowSelector>,
    output: Option<String>,
) -> Response {
    answer(session, |session| {
        let id = window(session, selector.as_ref(), output.as_deref())?;
        let Some(record) = session.windows.record(id).cloned() else {
            return Err(refused("that window is gone"));
        };
        let surface = &record.surface;
        let was = match state {
            WindowState::Fullscreen => session.fullscreen.is_fullscreen_or_pending(surface),
            WindowState::Maximized => session.maximize.is_maximized_or_pending(surface),
            WindowState::Pinned => super::pins::is_pinned(&record),
        };
        let on = on.unwrap_or(!was);
        if on == was {
            return Ok(());
        }
        match state {
            WindowState::Fullscreen => super::set_record_fullscreen(session, record, on),
            WindowState::Maximized => {
                super::set_surface_field_maximized(session, surface, on);
            }
            WindowState::Pinned => {
                return done(super::pins::set_pinned(session, id, on), NOT_SHOWING);
            }
        }
        Ok(())
    })
}

pub(crate) fn resize<D: SessionDriver>(
    session: &mut Session<D>,
    toward: ControlDirection,
    selector: Option<WindowSelector>,
    output: Option<String>,
) -> Response {
    answer(session, |session| {
        let id = window(session, selector.as_ref(), output.as_deref())?;
        done(
            super::placement::resize_by_step(session, id, direction(toward)),
            "that window cannot change size that way now",
        )
    })
}

pub(crate) fn focus<D: SessionDriver>(
    session: &mut Session<D>,
    toward: halley_config::Direction,
) -> Response {
    answer(session, |session| {
        let output = output_or_selected(session, None)?;
        done(
            super::navigation::focus_directional_field(session, &output, toward),
            "there is no window on that side",
        )
    })
}

pub(crate) fn pins<D: SessionDriver>(
    session: &mut Session<D>,
    shown: Option<bool>,
    output: Option<String>,
) -> Response {
    answer(session, |session| {
        let output = output_or_selected(session, output)?;
        super::pins::set_shown(session, &output, shown);
        Ok(())
    })
}

pub(crate) fn zoom<D: SessionDriver>(
    session: &mut Session<D>,
    change: ZoomChange,
    output: Option<String>,
) -> Response {
    answer(session, |session| {
        let output = output_or_selected(session, output)?;
        if session.cameras.get_mut(&output).is_none() {
            return Err(refused("the view cannot zoom now"));
        }
        let Some(socket) = session.wayland_display.clone() else {
            return Err(refused("Halley is not ready"));
        };
        let action = match change {
            ZoomChange::In => halley_config::Action::ZoomIn,
            ZoomChange::Out => halley_config::Action::ZoomOut,
            ZoomChange::Reset => halley_config::Action::ZoomReset,
            ZoomChange::Fit => halley_config::Action::ZoomFit,
        };
        super::input::actions::dispatch(
            session,
            action,
            &socket,
            Some(&output),
            super::input::actions::DispatchOrigin::Other,
        );
        Ok(())
    })
}

pub(crate) fn tiling<D: SessionDriver>(
    session: &mut Session<D>,
    request: TilingRequest,
) -> Response {
    answer(session, |session| match request {
        TilingRequest::Set { on, output } => {
            let output = output_or_selected(session, output)?;
            super::tiling::set(session, &output, on).map_err(refused)
        }
        TilingRequest::Tile {
            tiled,
            selector,
            output,
        } => {
            let id = window(session, selector.as_ref(), output.as_deref())?;
            super::tiling::set_tile(session, id, tiled).map_err(refused)
        }
        TilingRequest::Move {
            direction: toward,
            selector,
            output,
        } => {
            let id = window(session, selector.as_ref(), output.as_deref())?;
            let side = super::tiling::side(direction(toward));
            done(
                super::tiling::move_tile(session, id, side),
                "that window is not a tile that can move there",
            )
        }
        TilingRequest::DropBehind { output } => {
            let output = output_or_selected(session, output)?;
            done(
                super::tiling::drop_behind(session, &output),
                "there is no focused window that can go behind",
            )
        }
        TilingRequest::FetchBehind { output } => {
            let output = output_or_selected(session, output)?;
            done(
                super::tiling::fetch_behind(session, &output),
                "no window is behind the tiles",
            )
        }
        TilingRequest::Trade {
            direction: toward,
            selector,
            output,
        } => {
            let id = window(session, selector.as_ref(), output.as_deref())?;
            let side = super::tiling::side(direction(toward));
            done(
                super::tiling::trade_tile(session, id, side),
                "that window is not a tile with another one on that side",
            )
        }
        TilingRequest::Flip { output } => {
            let output = output_or_selected(session, output)?;
            done(super::tiling::flip(session, &output), NO_TILE)
        }
        TilingRequest::Undo { output } => {
            let output = output_or_selected(session, output)?;
            done(
                super::tiling::undo(session, &output),
                "there is no change to the tiles to undo",
            )
        }
        TilingRequest::Even { output } => {
            let output = output_or_selected(session, output)?;
            done(super::tiling::even_out(session, &output), NO_TILE)
        }
    })
}

pub(crate) fn browse<D: SessionDriver>(
    session: &mut Session<D>,
    request: BrowseRequest,
) -> Response {
    answer(session, |session| match request {
        BrowseRequest::Show { open, output } => {
            let output = output_or_selected(session, output)?;
            super::browse::show(session, &output, open).map_err(refused)
        }
        BrowseRequest::Bring { selector, output } => {
            let id = window(session, Some(&selector), None)?;
            let output = output_or_selected(session, output)?;
            super::browse::bring(session, id, &output).map_err(refused)
        }
        BrowseRequest::SendBack { selector } => {
            super::browse::cancel(session);
            let id = selector
                .map(|selector| window(session, Some(&selector), None))
                .transpose()?;
            done(
                super::browse::send_back(session, id),
                "that window was not brought here",
            )
        }
    })
}

pub(crate) fn carry<D: SessionDriver>(session: &mut Session<D>, request: CarryRequest) -> Response {
    answer(session, |session| match request {
        CarryRequest::PickUp { selector } => {
            let id = window(session, selector.as_ref(), None)?;
            let full = super::carry::is_full(session);
            done(
                super::carry::pick_up(session, id),
                if full {
                    "the drawer is full"
                } else {
                    NOT_SHOWING
                },
            )
        }
        CarryRequest::PutDown {
            selector: Some(selector),
        } => {
            let id = window(session, Some(&selector), None)?;
            done(
                super::carry::call(session, id),
                "that window is not being carried",
            )
        }
        request => {
            if super::carry::is_empty(session) {
                return Err(refused("nothing is being carried"));
            }
            let output = output_or_selected(session, None)?;
            match request {
                CarryRequest::PutDownAll => super::carry::scatter(session, &output),
                CarryRequest::Drawer => super::carry::toggle_drawer(session, &output),
                _ => super::carry::drop_last(session, &output),
            }
            Ok(())
        }
    })
}

const NOT_SHOWING: &str = "that window is not on a workspace that is showing";
const NO_TILE: &str = "the focused window is not a tile";

fn answer<D: SessionDriver>(
    session: &mut Session<D>,
    act: impl FnOnce(&mut Session<D>) -> Outcome,
) -> Response {
    session.windows.sync_from_space(&session.wayland.space);
    let outcome = if travel::allowed(session) {
        act(session)
    } else {
        Err(ServerError::new(
            ServerErrorKind::Busy,
            "windows stay put while the session is locked and during a drag or a capture",
        ))
    };
    match outcome {
        Ok(()) => Response::Ack,
        Err(error) => Response::ApiError(error),
    }
}

fn window<D: SessionDriver>(
    session: &Session<D>,
    selector: Option<&WindowSelector>,
    output: Option<&str>,
) -> Result<WindowId, ServerError> {
    super::resolve_window(session, selector, output).map_err(crate::ipc::categorize)
}

fn done(happened: bool, otherwise: &str) -> Outcome {
    if happened {
        Ok(())
    } else {
        Err(refused(otherwise))
    }
}

fn refused(why: &str) -> ServerError {
    ServerError::new(ServerErrorKind::InvalidRequest, why)
}
