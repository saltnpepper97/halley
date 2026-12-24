//! Requests about windows from `halleyctl` and other clients.

use halley_core::field::NodeId;
use smithay::desktop::PopupManager;
use smithay::utils::Point;
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::XdgToplevelSurfaceData;
use smithay::wayland::shell::xdg::dialog::ToplevelDialogHint;

use super::placement::{Destination, move_node, place_node};
use super::{Session, SessionDriver, latest_node, requested_outputs, resolve_node};
use crate::nodes::NodeRecord;

pub(crate) fn handle_request<D: SessionDriver>(
    session: &mut Session<D>,
    request: halley_ipc::NodeRequest,
) -> halley_ipc::Response {
    session.nodes.sync_from_space(&session.wayland.space);
    match request {
        halley_ipc::NodeRequest::List { output } => {
            let outputs = match requested_outputs(session, output.as_deref()) {
                Ok(outputs) => outputs,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            halley_ipc::Response::NodeList(halley_ipc::NodeListResponse {
                outputs: outputs
                    .into_iter()
                    .map(|output| {
                        let mut ids = session
                            .nodes
                            .records()
                            .filter(|record| record.output == output)
                            .map(|record| record.id)
                            .collect::<Vec<_>>();
                        ids.sort_by_key(|id| id.as_u64());
                        halley_ipc::NodeOutputGroup {
                            output,
                            nodes: ids
                                .into_iter()
                                .filter_map(|id| node_info(session, id))
                                .collect(),
                        }
                    })
                    .collect(),
            })
        }
        halley_ipc::NodeRequest::Info { selector, output } => {
            match resolve_node(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => node_info(session, id)
                    .map(halley_ipc::Response::NodeInfo)
                    .unwrap_or_else(|| halley_ipc::Response::Error("node disappeared".to_string())),
                Err(error) => halley_ipc::Response::Error(error),
            }
        }
        halley_ipc::NodeRequest::Focus { selector, output } => {
            let id = match resolve_node(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            let focused = super::activate_node(session, id, true);
            if focused {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("failed to focus node {id}"))
            }
        }
        halley_ipc::NodeRequest::Move {
            direction,
            selector,
            output,
        } => {
            let id = match resolve_node(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if move_node(session, id, direction, None) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("failed to move node {id}"))
            }
        }
        halley_ipc::NodeRequest::MoveBy {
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
            let id = match resolve_node(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if move_node(session, id, direction, Some(distance)) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("failed to move node {id}"))
            }
        }
        halley_ipc::NodeRequest::MoveTo {
            x,
            y,
            selector,
            output,
        } => {
            let id = match resolve_node(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            let origin = session.nodes.record(id).and_then(|record| {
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
                .is_some_and(|destination| place_node(session, id, Destination::At(destination)))
            {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::ApiError(halley_ipc::ServerError::new(
                    halley_ipc::ServerErrorKind::InvalidRequest,
                    format!(
                        "cannot place node {id}: position is out of range, or the node cannot move"
                    ),
                ))
            }
        }
        halley_ipc::NodeRequest::Close { selector, output } => {
            let id = match resolve_node(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if super::closing::close(session, id) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("node {id} disappeared"))
            }
        }
    }
}

pub(crate) fn node_info<D: SessionDriver>(
    session: &Session<D>,
    id: NodeId,
) -> Option<halley_ipc::NodeInfo> {
    let record = session.nodes.record(id)?;
    let node = session.nodes.field().node(id)?;
    let latest = latest_node(
        session
            .nodes
            .records()
            .filter(|candidate| candidate.output == record.output),
    ) == Some(id);
    let (role, family, modal, parent) = relation_metadata(session, record);
    Some(halley_ipc::NodeInfo {
        id: id.as_u64(),
        title: record.title.clone(),
        app_id: record.app_id.clone(),
        output: Some(record.output.clone()),
        workspace: session.workspaces.of(record).get(),
        kind: halley_ipc::NodeKind::Surface,
        visible: record.shown(),
        focused: session.nodes.focused() == Some(id),
        latest,
        pinned: super::node_user_pinned(session, id),
        role,
        protocol_family: family,
        modal,
        parent: parent.clone(),
        transient_for: parent,
        child_popup_count: PopupManager::popups_for_surface(&record.surface).count(),
        pos_x: node.pos.x,
        pos_y: node.pos.y,
        width: node.intrinsic_size.x,
        height: node.intrinsic_size.y,
    })
}

fn relation_metadata<D: SessionDriver>(
    session: &Session<D>,
    record: &NodeRecord,
) -> (
    halley_ipc::NodeRole,
    halley_ipc::NodeProtocolFamily,
    bool,
    Option<halley_ipc::NodeRelationInfo>,
) {
    if crate::xwayland::is_x11(&record.window) {
        return (
            halley_ipc::NodeRole::NormalToplevel,
            halley_ipc::NodeProtocolFamily::Xwayland,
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
    let relation = parent.map(|parent| halley_ipc::NodeRelationInfo {
        node_id: session
            .nodes
            .id_for_surface(&crate::wayland::compositor::root_surface(&parent))
            .map(NodeId::as_u64),
    });
    (
        if relation.is_some() || modal {
            halley_ipc::NodeRole::Dialog
        } else {
            halley_ipc::NodeRole::NormalToplevel
        },
        halley_ipc::NodeProtocolFamily::XdgToplevel,
        modal,
        relation,
    )
}
