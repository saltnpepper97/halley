//! Finding the window a command means.

use super::*;

pub(super) fn focused_window_record<D: SessionDriver>(
    session: &Session<D>,
    output: Option<&str>,
) -> Option<crate::window::records::WindowRecord> {
    let belongs_to_output = |record: &&crate::window::records::WindowRecord| {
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
        .and_then(|surface| session.windows.id_for_surface(surface))
        .and_then(|id| session.windows.record(id))
        .filter(belongs_to_output)
        .cloned()
        .or_else(|| {
            let id = match output {
                Some(output) => session.windows.focused_on_output(output),
                None => session.windows.focused(),
            }?;
            session
                .windows
                .record(id)
                .filter(belongs_to_output)
                .cloned()
        })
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

pub(crate) fn resolve_window<D: SessionDriver>(
    session: &Session<D>,
    selector: Option<&halley_ipc::WindowSelector>,
    output: Option<&str>,
) -> Result<halley_core::field::WindowId, String> {
    if let Some(output) = output {
        requested_outputs(session, Some(output))?;
    }
    let on_output = |record: &&crate::window::records::WindowRecord| {
        output.is_none_or(|name| record.output == name)
    };
    let records = session
        .windows
        .records()
        .filter(on_output)
        .collect::<Vec<_>>();
    let direct = match selector {
        None | Some(halley_ipc::WindowSelector::Focused) => {
            session.windows.focused().filter(|id| {
                session
                    .windows
                    .record(*id)
                    .is_some_and(|record| output.is_none_or(|name| record.output == name))
            })
        }
        Some(halley_ipc::WindowSelector::Latest) => latest_window(records.iter().copied()),
        Some(halley_ipc::WindowSelector::Id(raw)) => records
            .iter()
            .find(|record| record.id.as_u64() == *raw)
            .map(|record| record.id),
        Some(halley_ipc::WindowSelector::Title(text)) => {
            return unique_match(
                records
                    .iter()
                    .filter(|record| contains_case_insensitive(&record.title, text))
                    .map(|record| record.id)
                    .collect(),
                &format!("title:{text}"),
            );
        }
        Some(halley_ipc::WindowSelector::App(text)) => {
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
                .then(|| latest_window(records.iter().copied()))
                .flatten()
        })
        .ok_or_else(|| "no window matched the selector".to_string())
}

/// The newest window on the workspaces that are showing. A command that names
/// no window must not reach one the user cannot see.
pub(super) fn latest_window<'a>(
    records: impl Iterator<Item = &'a crate::window::records::WindowRecord>,
) -> Option<halley_core::field::WindowId> {
    records
        .filter(|record| record.parked.is_none())
        .map(|record| record.id)
        .max_by_key(|id| id.as_u64())
}

fn unique_match(
    ids: Vec<halley_core::field::WindowId>,
    label: &str,
) -> Result<halley_core::field::WindowId, String> {
    match ids.as_slice() {
        [id] => Ok(*id),
        [] => Err(format!("no window matched selector {label}")),
        _ => Err(format!("selector {label} matched multiple windows")),
    }
}

fn contains_case_insensitive(value: &str, needle: &str) -> bool {
    value.to_lowercase().contains(&needle.to_lowercase())
}
