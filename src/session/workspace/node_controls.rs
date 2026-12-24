//! Finding the window a command means, and pinning.

use super::*;

pub(super) fn focused_window_record<D: SessionDriver>(
    session: &Session<D>,
    output: Option<&str>,
) -> Option<crate::nodes::NodeRecord> {
    let belongs_to_output = |record: &&crate::nodes::NodeRecord| {
        output.is_none_or(|output| {
            crate::wayland::window_output_name(&record.window)
                .as_deref()
                .unwrap_or(&record.output)
                == output
        })
    };
    session
        .wayland
        .focused_window
        .as_ref()
        .and_then(|surface| session.nodes.id_for_surface(surface))
        .and_then(|id| session.nodes.record(id))
        .filter(belongs_to_output)
        .cloned()
        .or_else(|| {
            let id = match output {
                Some(output) => session.nodes.focused_on_output(output),
                None => session.nodes.focused(),
            }?;
            session.nodes.record(id).filter(belongs_to_output).cloned()
        })
}

pub(super) fn node_belongs_to_output<D: SessionDriver>(
    session: &Session<D>,
    id: halley_core::field::NodeId,
    output: Option<&str>,
) -> bool {
    output.is_none_or(|output| {
        session
            .nodes
            .record(id)
            .is_some_and(|record| record.output == output)
    })
}

pub(crate) fn node_user_pinned<D: SessionDriver>(
    session: &Session<D>,
    id: halley_core::field::NodeId,
) -> bool {
    session
        .nodes
        .field()
        .node(id)
        .is_some_and(|node| node.pinned)
}

pub(crate) fn set_node_user_pinned<D: SessionDriver>(
    session: &mut Session<D>,
    id: halley_core::field::NodeId,
    pinned: bool,
) -> bool {
    session.nodes.field_mut().set_pinned(id, pinned)
}

pub(super) fn toggle_focused_pin<D: SessionDriver>(
    session: &mut Session<D>,
    output: Option<&str>,
) -> bool {
    let live_focus = session
        .wayland
        .focused_window
        .as_ref()
        .and_then(|surface| session.nodes.id_for_surface(surface))
        .filter(|id| node_belongs_to_output(session, *id, output));
    let logical_focus = session
        .nodes
        .focused()
        .filter(|id| node_belongs_to_output(session, *id, output));
    let output_focus = output.and_then(|name| session.nodes.focused_on_output(name));
    let Some(id) = live_focus.or(logical_focus).or(output_focus) else {
        return false;
    };
    if !session.nodes.field().is_visible(id) {
        return false;
    }
    let pinned = !node_user_pinned(session, id);
    if !set_node_user_pinned(session, id, pinned) {
        return false;
    }
    session.request_redraw();
    true
}

pub(super) fn requested_outputs<D: SessionDriver>(
    session: &Session<D>,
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

pub(crate) fn resolve_node<D: SessionDriver>(
    session: &Session<D>,
    selector: Option<&halley_ipc::NodeSelector>,
    output: Option<&str>,
) -> Result<halley_core::field::NodeId, String> {
    if let Some(output) = output {
        requested_outputs(session, Some(output))?;
    }
    let on_output =
        |record: &&crate::nodes::NodeRecord| output.is_none_or(|name| record.output == name);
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
        Some(halley_ipc::NodeSelector::Latest) => latest_node(records.iter().copied()),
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
                .then(|| latest_node(records.iter().copied()))
                .flatten()
        })
        .ok_or_else(|| "no node matched the selector".to_string())
}

/// The newest window on the workspaces that are showing. A command that names
/// no window must not reach one the user cannot see.
pub(super) fn latest_node<'a>(
    records: impl Iterator<Item = &'a crate::nodes::NodeRecord>,
) -> Option<halley_core::field::NodeId> {
    records
        .filter(|record| record.parked.is_none())
        .map(|record| record.id)
        .max_by_key(|id| id.as_u64())
}

fn unique_match(
    ids: Vec<halley_core::field::NodeId>,
    label: &str,
) -> Result<halley_core::field::NodeId, String> {
    match ids.as_slice() {
        [id] => Ok(*id),
        [] => Err(format!("no node matched selector {label}")),
        _ => Err(format!("selector {label} matched multiple nodes")),
    }
}

fn contains_case_insensitive(value: &str, needle: &str) -> bool {
    value.to_lowercase().contains(&needle.to_lowercase())
}
