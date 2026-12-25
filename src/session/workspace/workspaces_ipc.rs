//! Workspace requests from `halleyctl` and other local clients.

use halley_core::workspace::{Layout, WorkspaceNumber};
use halley_ipc::{
    Response, ServerError, ServerErrorKind, WorkspaceInfo, WorkspaceRequest, WorkspaceTarget,
};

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
            session.workspaces.on(&output).numbers().map(move |number| {
                let windows = session.workspaces.windows_on(session, &output, number);
                WorkspaceInfo {
                    output: output.clone(),
                    number: number.get(),
                    name: session
                        .workspaces
                        .on(&output)
                        .name(number)
                        .map(str::to_string),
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
        WorkspaceRequest::Switch { target, output } => {
            let output = output_or_selected(session, output)?;
            let number = existing(session.workspaces.on(&output), &output, &target)?;
            if session.workspaces.showing(&output) == number
                || workspaces::switch(session, &output, number)
            {
                Ok(Response::Ack)
            } else {
                Err(busy())
            }
        }
        WorkspaceRequest::Move {
            target,
            selector,
            output,
        } => {
            let id = crate::session::resolve_window(session, selector.as_ref(), output.as_deref())
                .map_err(crate::ipc::categorize)?;
            let Some(record) = session.windows.record(id) else {
                return Err(ServerError::new(
                    ServerErrorKind::NotFound,
                    "that window is gone",
                ));
            };
            let layout = session.workspaces.on(&record.output);
            let number = existing(layout, &record.output, &target)?;
            let there = session.workspaces.of(record) == number;
            if there || workspaces::move_window(session, id, number) {
                Ok(Response::Ack)
            } else {
                Err(busy())
            }
        }
    }
}

fn existing(
    layout: &Layout,
    output: &str,
    target: &WorkspaceTarget,
) -> Result<WorkspaceNumber, ServerError> {
    use halley_core::workspace::WorkspaceTarget as Target;
    let wanted = match target {
        WorkspaceTarget::Number(number) => WorkspaceNumber::new(*number).map(Target::Number),
        WorkspaceTarget::Name(name) => Some(Target::Name(name.clone())),
    };
    wanted
        .and_then(|wanted| layout.find(&wanted))
        .ok_or_else(|| {
            let missing = match target {
                WorkspaceTarget::Number(number) => {
                    format!("{number}; they go from 1 to {}", layout.count())
                }
                WorkspaceTarget::Name(name) => format!("called {name:?}"),
            };
            ServerError::new(
                ServerErrorKind::InvalidRequest,
                format!("{output} has no workspace {missing}"),
            )
        })
}

/// The output a request names, or the selected one.
pub(crate) fn output_or_selected<D: SessionDriver>(
    session: &Session<D>,
    output: Option<String>,
) -> Result<String, ServerError> {
    if let Some(output) = output {
        known_output(session, &output)?;
        return Ok(output);
    }
    Ok(
        crate::wayland::focus::selected_output(&session.wayland).map_or_else(
            || session.driver.primary_output().name(),
            |output| output.name(),
        ),
    )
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
