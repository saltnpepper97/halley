//! Workspace requests from `halleyctl` and other local clients.

use halley_core::workspace::WorkspaceNumber;
use halley_ipc::{Response, ServerError, ServerErrorKind, WorkspaceInfo, WorkspaceRequest};

use super::{Session, SessionDriver, workspaces};

/// Every workspace of every monitor, or of one.
pub(crate) fn list<D: SessionDriver>(
    session: &Session<D>,
    output: Option<&str>,
) -> Vec<WorkspaceInfo> {
    let mut outputs = session
        .wayland
        .space
        .outputs()
        .map(|candidate| candidate.name())
        .filter(|name| output.is_none_or(|output| output == name))
        .collect::<Vec<_>>();
    outputs.sort();
    outputs
        .into_iter()
        .flat_map(|output| {
            let showing = session.workspaces.showing(&output);
            session.workspaces.model().numbers().map(move |number| {
                let windows = session.workspaces.windows_on(session, &output, number);
                WorkspaceInfo {
                    output: output.clone(),
                    number: number.get(),
                    showing: number == showing,
                    windows: windows.count,
                    urgent: windows.urgent,
                }
            })
        })
        .collect()
}

pub(crate) fn handle_request<D: SessionDriver>(
    session: &mut Session<D>,
    request: WorkspaceRequest,
) -> Response {
    session.windows.sync_from_space(&session.wayland.space);
    match respond(session, request) {
        Ok(response) => response,
        Err(error) => Response::ApiError(error),
    }
}

fn respond<D: SessionDriver>(
    session: &mut Session<D>,
    request: WorkspaceRequest,
) -> Result<Response, ServerError> {
    match request {
        WorkspaceRequest::List { output } => {
            if let Some(output) = &output {
                known_output(session, output)?;
            }
            Ok(Response::Workspaces(list(session, output.as_deref())))
        }
        WorkspaceRequest::Switch { number, output } => {
            let number = existing(session, number)?;
            let output = match output {
                Some(output) => {
                    known_output(session, &output)?;
                    output
                }
                None => crate::wayland::focus::selected_output(&session.wayland)
                    .map(|output| output.name())
                    .unwrap_or_else(|| session.driver.primary_output().name()),
            };
            if session.workspaces.showing(&output) == number
                || workspaces::switch(session, &output, number)
            {
                Ok(Response::Ack)
            } else {
                Err(busy())
            }
        }
        WorkspaceRequest::Move {
            number,
            selector,
            output,
        } => {
            let number = existing(session, number)?;
            let id = crate::session::resolve_window(session, selector.as_ref(), output.as_deref())
                .map_err(crate::ipc::categorize)?;
            let there = session
                .windows
                .record(id)
                .is_some_and(|record| session.workspaces.of(record) == number);
            if there || workspaces::move_window(session, id, number) {
                Ok(Response::Ack)
            } else {
                Err(busy())
            }
        }
    }
}

fn existing<D: SessionDriver>(
    session: &Session<D>,
    number: u8,
) -> Result<WorkspaceNumber, ServerError> {
    let model = session.workspaces.model();
    WorkspaceNumber::new(number)
        .filter(|number| model.contains(*number))
        .ok_or_else(|| {
            ServerError::new(
                ServerErrorKind::InvalidRequest,
                format!(
                    "there is no workspace {number}; they go from 1 to {}",
                    model.count()
                ),
            )
        })
}

fn known_output<D: SessionDriver>(session: &Session<D>, name: &str) -> Result<(), ServerError> {
    if session
        .wayland
        .space
        .outputs()
        .any(|output| output.name() == name)
    {
        Ok(())
    } else {
        Err(ServerError::new(
            ServerErrorKind::NotFound,
            format!("unknown output {name:?}"),
        ))
    }
}

fn busy() -> ServerError {
    ServerError::new(
        ServerErrorKind::Busy,
        "workspaces cannot change while the session is locked or during a drag or a capture",
    )
}
