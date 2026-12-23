use super::*;

const KEYBOARD_RESIZE_STEP: i32 = 80;
const KEYBOARD_RESIZE_MIN_WIDTH: i32 = 96;
const KEYBOARD_RESIZE_MIN_HEIGHT: i32 = 72;

fn keyboard_resize_dimensions(
    width: i32,
    height: i32,
    direction: halley_config::Direction,
) -> (i32, i32) {
    match direction {
        halley_config::Direction::Left => (
            width
                .saturating_sub(KEYBOARD_RESIZE_STEP)
                .max(KEYBOARD_RESIZE_MIN_WIDTH),
            height,
        ),
        halley_config::Direction::Right => (width.saturating_add(KEYBOARD_RESIZE_STEP), height),
        halley_config::Direction::Up => (
            width,
            height
                .saturating_sub(KEYBOARD_RESIZE_STEP)
                .max(KEYBOARD_RESIZE_MIN_HEIGHT),
        ),
        halley_config::Direction::Down => (width, height.saturating_add(KEYBOARD_RESIZE_STEP)),
    }
}

pub fn handle_request<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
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
            match resolve(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => node_info(session, id)
                    .map(halley_ipc::Response::NodeInfo)
                    .unwrap_or_else(|| halley_ipc::Response::Error("node disappeared".to_string())),
                Err(error) => halley_ipc::Response::Error(error),
            }
        }
        halley_ipc::NodeRequest::Focus { selector, output } => {
            let id = match resolve(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            let focused = crate::session::activate_node(session, id, true);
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
            let id = match resolve(session, selector.as_ref(), output.as_deref()) {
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
            let id = match resolve(session, selector.as_ref(), output.as_deref()) {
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
            let id = match resolve(session, selector.as_ref(), output.as_deref()) {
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
            let id = match resolve(session, selector.as_ref(), output.as_deref()) {
                Ok(id) => id,
                Err(error) => return halley_ipc::Response::Error(error),
            };
            if super::close(session, id) {
                halley_ipc::Response::Ack
            } else {
                halley_ipc::Response::Error(format!("node {id} disappeared"))
            }
        }
    }
}

fn requested_outputs<D: crate::session::SessionDriver>(
    session: &crate::session::Session<D>,
    requested: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut outputs = session
        .wayland
        .space
        .outputs()
        .map(|output| output.name())
        .collect::<Vec<_>>();
    outputs.sort();
    if let Some(requested) = requested {
        if outputs.iter().any(|output| output == requested) {
            Ok(vec![requested.to_string()])
        } else {
            Err(format!("unknown output {requested:?}"))
        }
    } else {
        Ok(outputs)
    }
}

pub(crate) fn resolve<D: crate::session::SessionDriver>(
    session: &crate::session::Session<D>,
    selector: Option<&halley_ipc::NodeSelector>,
    output: Option<&str>,
) -> Result<NodeId, String> {
    if let Some(output) = output {
        requested_outputs(session, Some(output))?;
    }
    let on_output = |record: &&NodeRecord| output.is_none_or(|name| record.output == name);
    let records = session
        .nodes
        .records()
        .filter(on_output)
        .collect::<Vec<_>>();
    let direct = match selector {
        None | Some(halley_ipc::NodeSelector::Focused) => session.nodes.focused().filter(|id| {
            session
                .nodes
                .record(*id)
                .is_some_and(|record| output.is_none_or(|name| record.output == name))
        }),
        Some(halley_ipc::NodeSelector::Latest) => latest(records.iter().copied()),
        Some(halley_ipc::NodeSelector::Id(raw)) => records
            .iter()
            .find(|record| record.id.as_u64() == *raw)
            .map(|record| record.id),
        Some(halley_ipc::NodeSelector::Title(text)) => {
            return unique_match(
                records
                    .iter()
                    .filter(|record| contains_case_insensitive(&record.title, text))
                    .map(|record| record.id)
                    .collect(),
                &format!("title:{text}"),
            );
        }
        Some(halley_ipc::NodeSelector::App(text)) => {
            return unique_match(
                records
                    .iter()
                    .filter(|record| {
                        record
                            .app_id
                            .as_deref()
                            .is_some_and(|app| contains_case_insensitive(app, text))
                    })
                    .map(|record| record.id)
                    .collect(),
                &format!("app:{text}"),
            );
        }
    };
    direct
        .or_else(|| {
            selector
                .is_none()
                .then(|| latest(records.iter().copied()))
                .flatten()
        })
        .ok_or_else(|| "no node matched the selector".to_string())
}

/// The newest window on the workspaces that are showing. A command that names
/// no window must not reach one the user cannot see.
fn latest<'a>(records: impl Iterator<Item = &'a NodeRecord>) -> Option<NodeId> {
    records
        .filter(|record| record.parked.is_none())
        .map(|record| record.id)
        .max_by_key(|id| id.as_u64())
}

fn unique_match(ids: Vec<NodeId>, label: &str) -> Result<NodeId, String> {
    match ids.as_slice() {
        [id] => Ok(*id),
        [] => Err(format!("no node matched selector {label}")),
        _ => Err(format!("selector {label} matched multiple nodes")),
    }
}

fn contains_case_insensitive(value: &str, needle: &str) -> bool {
    value.to_lowercase().contains(&needle.to_lowercase())
}

pub(crate) fn move_selected_direction<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    direction: halley_config::Direction,
    output: Option<&str>,
) -> bool {
    move_selected(session, direction, None, output)
}

pub(crate) fn move_selected_by<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    direction: halley_config::Direction,
    distance: u32,
    output: Option<&str>,
) -> bool {
    move_selected(session, direction, Some(distance), output)
}

fn move_selected<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    direction: halley_config::Direction,
    distance: Option<u32>,
    output: Option<&str>,
) -> bool {
    session.nodes.sync_from_space(&session.wayland.space);
    let Ok(id) = resolve(session, None, output) else {
        return false;
    };
    let direction = match direction {
        halley_config::Direction::Left => halley_ipc::NodeMoveDirection::Left,
        halley_config::Direction::Right => halley_ipc::NodeMoveDirection::Right,
        halley_config::Direction::Up => halley_ipc::NodeMoveDirection::Up,
        halley_config::Direction::Down => halley_ipc::NodeMoveDirection::Down,
    };
    move_node(session, id, direction, distance)
}

pub(crate) fn resize_selected_direction<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    direction: halley_config::Direction,
    output: Option<&str>,
) -> bool {
    session.nodes.sync_from_space(&session.wayland.space);
    let Ok(id) = resolve(session, None, output) else {
        return false;
    };
    let Some(record) = session.nodes.record(id).cloned() else {
        return false;
    };
    if crate::session::node_user_pinned(session, id)
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.contains(&record.surface)
    {
        return false;
    }
    let Some(current) = session.wayland.space.element_geometry(&record.window) else {
        return false;
    };
    let requested = keyboard_resize_dimensions(current.size.w, current.size.h, direction).into();
    let size = if crate::xwayland::is_x11(&record.window) {
        crate::xwayland::constrain_window_size(&record.window, requested)
    } else {
        requested
    };
    if size == current.size {
        return false;
    }
    // Resize from the visible position, just as a pointer resize does. Changing
    // size would otherwise invalidate the move animation and expose its endpoint.
    crate::session::settle_window_movement(session, &record.window);
    let Some(current) = session.wayland.space.element_geometry(&record.window) else {
        return false;
    };
    if let Some(toplevel) = record.window.toplevel() {
        toplevel.with_pending_state(|pending| pending.size = Some(size));
        toplevel.send_pending_configure();
    } else {
        crate::xwayland::configure_window(
            session,
            &record.window,
            Rectangle::new(current.loc, size),
        );
    }
    session.request_redraw();
    true
}

fn move_node<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    direction: halley_ipc::NodeMoveDirection,
    distance: Option<u32>,
) -> bool {
    if distance.is_some_and(|distance| distance == 0 || distance > i32::MAX as u32) {
        return false;
    }
    let step = distance.unwrap_or(80) as i32;
    let delta = match direction {
        halley_ipc::NodeMoveDirection::Left => (-step, 0),
        halley_ipc::NodeMoveDirection::Right => (step, 0),
        halley_ipc::NodeMoveDirection::Up => (0, -step),
        halley_ipc::NodeMoveDirection::Down => (0, step),
    };
    place_node(session, id, Destination::Offset(delta))
}

enum Destination {
    /// Relative to where the window is.
    Offset((i32, i32)),
    /// Top-left corner of the client area.
    At(Point<i32, Logical>),
}

fn place_node<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    destination: Destination,
) -> bool {
    let Some(record) = session.nodes.record(id).cloned() else {
        return false;
    };
    if crate::session::node_user_pinned(session, id)
        || !record.shown()
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.contains(&record.surface)
        || crate::input::grab::belongs_to_surface(session.interactions.grab(), &record.surface)
    {
        return false;
    }
    let Some(current) = session.wayland.space.element_geometry(&record.window) else {
        return false;
    };
    let next: Point<i32, Logical> = match destination {
        Destination::Offset((dx, dy)) => (
            current.loc.x.saturating_add(dx),
            current.loc.y.saturating_add(dy),
        )
            .into(),
        Destination::At(point) => point,
    };
    if !frame_fits_coordinates(session, &record.window, Rectangle::new(next, current.size)) {
        return false;
    }
    if next != current.loc {
        session.window_animations.move_window(
            record.surface.clone(),
            crate::frame_clock::monotonic_now(),
            current,
            Rectangle::new(next, current.size),
        );
    }
    session.wayland.space.relocate_element(&record.window, next);
    if crate::xwayland::is_x11(&record.window) {
        crate::xwayland::configure_window(
            session,
            &record.window,
            Rectangle::new(next, current.size),
        );
    }
    session.request_redraw();
    true
}

/// Whether a window and its frame stay inside the coordinates the compositor
/// can represent.
fn frame_fits_coordinates<D: crate::session::SessionDriver>(
    session: &crate::session::Session<D>,
    window: &smithay::desktop::Window,
    client: Rectangle<i32, Logical>,
) -> bool {
    let (left, right, top, bottom) = crate::titlebar::frame_extents(
        window,
        &session.settings.decorations,
        &session.settings.font,
    );
    client.loc.x.checked_sub(left).is_some()
        && client.loc.y.checked_sub(top).is_some()
        && client
            .loc
            .x
            .checked_add(client.size.w)
            .and_then(|x| x.checked_add(right))
            .is_some()
        && client
            .loc
            .y
            .checked_add(client.size.h)
            .and_then(|y| y.checked_add(bottom))
            .is_some()
}

pub(crate) fn node_info<D: crate::session::SessionDriver>(
    session: &crate::session::Session<D>,
    id: NodeId,
) -> Option<halley_ipc::NodeInfo> {
    let record = session.nodes.record(id)?;
    let node = session.nodes.field.node(id)?;
    let latest = latest(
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
        pinned: crate::session::node_user_pinned(session, id),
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

fn relation_metadata<D: crate::session::SessionDriver>(
    session: &crate::session::Session<D>,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_resize_uses_directional_axes_and_safe_minima() {
        assert_eq!(
            keyboard_resize_dimensions(800, 600, halley_config::Direction::Left),
            (720, 600)
        );
        assert_eq!(
            keyboard_resize_dimensions(800, 600, halley_config::Direction::Right),
            (880, 600)
        );
        assert_eq!(
            keyboard_resize_dimensions(800, 600, halley_config::Direction::Up),
            (800, 520)
        );
        assert_eq!(
            keyboard_resize_dimensions(800, 600, halley_config::Direction::Down),
            (800, 680)
        );
        assert_eq!(
            keyboard_resize_dimensions(100, 80, halley_config::Direction::Left),
            (KEYBOARD_RESIZE_MIN_WIDTH, 80)
        );
        assert_eq!(
            keyboard_resize_dimensions(100, 80, halley_config::Direction::Up),
            (100, KEYBOARD_RESIZE_MIN_HEIGHT)
        );
    }
}
