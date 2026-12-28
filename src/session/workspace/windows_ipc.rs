//! Requests about windows from `halleyctl` and other clients.

use halley_core::field::WindowId;
use smithay::desktop::PopupManager;
use smithay::utils::{Point, Rectangle};
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
use smithay::wayland::shell::xdg::dialog::ToplevelDialogHint;

use super::placement::{Destination, move_window, place_window};
use super::{Session, SessionDriver, latest_window, requested_outputs, resolve_window, travel};
use crate::window::records::WindowRecord;

pub(crate) fn handle_request<D: SessionDriver>(
    session: &mut Session<D>,
    request: halley_ipc::WindowRequest,
) -> halley_ipc::Response {
    session.windows.sync_from_space(&session.wayland.space);
    match request {
        halley_ipc::WindowRequest::List { output } => {
            let outputs = match requested_outputs(session, output.as_deref()) {
                Ok(outputs) => outputs,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            halley_ipc::Response::WindowList(halley_ipc::WindowListResponse {
                outputs: outputs
                    .into_iter()
                    .map(|output| {
                        let mut ids = session
                            .windows
                            .records()
                            .filter(|record| record.output == output)
                            .map(|record| record.id)
                            .collect::<Vec<_>>();
                        ids.sort_by_key(|id| id.as_u64());
                        halley_ipc::WindowOutputGroup {
                            output,
                            windows: ids
                                .into_iter()
                                .filter_map(|id| window_info(session, id))
                                .collect(),
                        }
                    })
                    .collect(),
            })
        }
        halley_ipc::WindowRequest::Info { selector, output } => {
            match resolve_window(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => window_info(session, id)
                    .map(halley_ipc::Response::WindowInfo)
                    .unwrap_or_else(|| {
                        halley_ipc::Response::Error("window disappeared".to_string())
                    }),
                Err(error) => halley_ipc::Response::Error(error),
            }
        }
        halley_ipc::WindowRequest::Focus { selector, output } => {
            let id = match resolve_window(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            let focused = super::activate_window(session, id, true);
            if focused {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("failed to focus window {id}"))
            }
        }
        halley_ipc::WindowRequest::Move {
            direction,
            selector,
            output,
        } => {
            let id = match resolve_window(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if move_window(session, id, direction, None) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("failed to move window {id}"))
            }
        }
        halley_ipc::WindowRequest::MoveBy {
            direction,
            distance,
            selector,
            output,
        } => {
            if distance == 0 || distance > i32::MAX as u32 {
                return halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                    halley_ipc::ServerErrorKind::InvalidRequest,
                    "movement distance must be a whole number in 1..=2147483647 Field units",
                ));
            }
            let id = match resolve_window(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if move_window(session, id, direction, Some(distance)) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("failed to move window {id}"))
            }
        }
        halley_ipc::WindowRequest::MoveTo {
            x,
            y,
            selector,
            output,
        } => {
            let id = match resolve_window(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            let origin = session.windows.record(id).and_then(|record| {
                session
                    .wayland
                    .space
                    .outputs()
                    .find(|o| o.name() == record.output)
                    .and_then(|o| session.wayland.space.output_geometry(o))
                    .map(|g| g.loc)
            });
            let destination = origin.and_then(|origin| {
                Some(Point::from((
                    origin.x.checked_add(x)?,
                    origin.y.checked_add(y)?,
                )))
            });
            if destination
                .is_some_and(|destination| place_window(session, id, Destination::At(destination)))
            {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                    halley_ipc::ServerErrorKind::InvalidRequest,
                    format!(
                        "cannot place window {id}: position is out of range, or the window cannot move"
                    ),
                ))
            }
        }
        halley_ipc::WindowRequest::SetState {
            state,
            on,
            selector,
            output,
        } => super::commands::set_state(session, state, on, selector, output),
        halley_ipc::WindowRequest::Resize {
            direction,
            selector,
            output,
        } => super::commands::resize(session, direction, selector, output),
        halley_ipc::WindowRequest::Close { selector, output } => {
            let id = match resolve_window(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if super::closing::close(session, id) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("window {id} disappeared"))
            }
        }
    }
}

pub(crate) fn window_info<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
) -> Option<halley_ipc::WindowInfo> {
    let record = session.windows.record(id)?;
    let field_window = session.windows.field().window(id)?;
    let latest = latest_window(
        session
            .windows
            .records()
            .filter(|candidate| candidate.output == record.output),
    ) == Some(id);
    let (role, family, modal, parent) = relation_metadata(session, record);
    Some(halley_ipc::WindowInfo {
        id: id.as_u64(),
        title: record.title.clone(),
        app_id: record.app_id.clone(),
        output: Some(record.output.clone()),
        workspace: session.workspaces.of(record).get(),
        kind: halley_ipc::WindowKind::Surface,
        visible: record.shown(),
        focused: session.windows.focused() == Some(id),
        latest,
        last_focus: session.windows.last_focus_ms().get(&id).copied(),
        pinned: super::pins::is_pinned(record),
        role,
        protocol_family: family,
        modal,
        parent: parent.clone(),
        transient_for: parent,
        tiled: crate::session::tiling::is_tile(session, id),
        child_popup_count: PopupManager::popups_for_surface(&record.surface).count(),
        pos_x: field_window.pos.x,
        pos_y: field_window.pos.y,
        width: field_window.intrinsic_size.x,
        height: field_window.intrinsic_size.y,
        screen: on_screen(session, record),
    })
}

/// Where a window is on its monitor now, unless nothing of it is there.
fn on_screen<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Option<halley_ipc::ScreenRect> {
    if !record.in_sight() || crate::window::closing::pending(&record.window) {
        return None;
    }
    let output = travel::output_named(session, &record.output)?;
    let screen = session.wayland.space.output_geometry(&output)?.size;
    let now = crate::frame_clock::monotonic_now();
    let shrunk = session.shell.overview.shrunk(&record.output, now);
    travel::place_on_screen(session, record, &output, now)
        .map(|rect| shrunk.map_or(rect, |shrunk| shrunk.rect(rect)))
        .filter(|rect| rect.overlaps(Rectangle::from_size(screen.to_physical(1))))
        .map(|rect| halley_ipc::ScreenRect {
            x: rect.loc.x,
            y: rect.loc.y,
            width: rect.size.w,
            height: rect.size.h,
        })
}

/// What each monitor shows, given all windows.
pub(crate) fn screens<D: SessionDriver>(
    session: &Session<D>,
    windows: &[halley_ipc::WindowInfo],
) -> Vec<halley_ipc::ScreenInfo> {
    let now = crate::frame_clock::monotonic_now();
    let stacked = session
        .wayland
        .space
        .elements()
        .filter_map(|window| {
            session
                .windows
                .id_for_surface(window.wl_surface()?.as_ref())
        })
        .filter_map(|id| windows.iter().find(|window| window.id == id.as_u64()))
        .collect::<Vec<_>>();
    session
        .wayland
        .space
        .outputs()
        .filter_map(|output| {
            let name = output.name();
            let view = session.cameras.view(&name)?;
            let geometry = session.wayland.space.output_geometry(output)?;
            let center = crate::presentation::camera::global_center(view.center, geometry);
            let zoom = view.scale.max(f32::EPSILON);
            let (width, height) = (geometry.size.w as f32 / zoom, geometry.size.h as f32 / zoom);
            let (x, y) = (center.x - width / 2.0, center.y - height / 2.0);
            // In the overview all of that is in the frame, and more would be around it.
            let (at, shrink) =
                session
                    .shell
                    .overview
                    .shrunk(&name, now)
                    .map_or(((0.0, 0.0), 1.0), |shrunk| {
                        (
                            (shrunk.at.x as f32, shrunk.at.y as f32),
                            shrunk.scale as f32,
                        )
                    });
            let zoom = zoom * shrink;
            Some(halley_ipc::ScreenInfo {
                workspace: session.workspaces.showing(&name).get(),
                view: halley_ipc::ViewInfo {
                    x: x - at.0 / zoom,
                    y: y - at.1 / zoom,
                    width: width / shrink,
                    height: height / shrink,
                    zoom,
                },
                windows: stacked
                    .iter()
                    .filter(|window| window.output.as_ref() == Some(&name))
                    .filter_map(|window| {
                        Some(halley_ipc::ScreenWindow {
                            id: window.id,
                            rect: window.screen?,
                        })
                    })
                    .collect(),
                output: name,
            })
        })
        .collect()
}

fn relation_metadata<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> (
    halley_ipc::WindowRole,
    halley_ipc::WindowProtocolFamily,
    bool,
    Option<halley_ipc::WindowRelationInfo>,
) {
    if crate::xwayland::is_x11(&record.window) {
        return (
            halley_ipc::WindowRole::NormalToplevel,
            halley_ipc::WindowProtocolFamily::Xwayland,
            false,
            None,
        );
    }
    let (parent, modal) = with_states(&record.surface, |states| {
        states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|data| data.lock().ok())
            .map(|data| {
                (
                    data.parent.clone(),
                    data.dialog_hint == ToplevelDialogHint::Modal,
                )
            })
            .unwrap_or((None, false))
    });
    let relation = parent.map(|parent| halley_ipc::WindowRelationInfo {
        window_id: session
            .windows
            .id_for_surface(&crate::wayland::compositor::root_surface(&parent))
            .map(WindowId::as_u64),
    });
    (
        if relation.is_some() || modal {
            halley_ipc::WindowRole::Dialog
        } else {
            halley_ipc::WindowRole::NormalToplevel
        },
        halley_ipc::WindowProtocolFamily::XdgToplevel,
        modal,
        relation,
    )
}
