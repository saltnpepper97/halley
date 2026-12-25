//! Session policy for the staging `ext-workspace-v1` global.
//!
//! [`crate::wayland::ext_workspace`] owns protocol objects, snapshots, and
//! transactions. This module owns what only the session knows: which outputs
//! and workspaces exist, and how to switch. Each mapped output is one
//! workspace group.

use halley_core::workspace::{MAX_WORKSPACES, WorkspaceNumber};

use super::{Session, SessionDriver};
use crate::wayland::ext_workspace::{
    GroupSnapshot, Snapshot, TransactionPlan, WorkspaceId, WorkspaceSnapshot,
};

/// Which monitor and number each protocol workspace id stands for.
///
/// Built when it is needed. An id only has to stay the same while its output
/// stays connected, so it follows from the output's name.
pub(crate) struct Directory {
    entries: Vec<(WorkspaceId, String, WorkspaceNumber)>,
    active: Vec<(String, WorkspaceId)>,
}

impl Directory {
    pub(crate) fn new<D: SessionDriver>(session: &Session<D>) -> Self {
        let mut directory = Self {
            entries: Vec::new(),
            active: Vec::new(),
        };
        for output in session.wayland.space.outputs() {
            let name = output.name();
            for number in session.workspaces.on(&name).numbers() {
                directory
                    .entries
                    .push((id_for(&name, number), name.clone(), number));
            }
            let active = id_for(&name, session.workspaces.showing(&name));
            directory.active.push((name, active));
        }
        directory
    }

    pub(crate) fn owner(&self, id: WorkspaceId) -> Option<String> {
        self.entry(id).map(|(output, _)| output.to_string())
    }

    pub(crate) fn active(&self, output: &str) -> Option<WorkspaceId> {
        self.active
            .iter()
            .find(|(name, _)| name == output)
            .map(|(_, id)| *id)
    }

    fn entry(&self, id: WorkspaceId) -> Option<(&str, WorkspaceNumber)> {
        self.entries
            .iter()
            .find(|(candidate, _, _)| *candidate == id)
            .map(|(_, output, number)| (output.as_str(), *number))
    }
}

/// FNV-1a over the output name, with the number in the low digits.
fn id_for(output: &str, number: WorkspaceNumber) -> WorkspaceId {
    let hash = output
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    let slots = u64::from(MAX_WORKSPACES) + 1;
    WorkspaceId::new(hash / slots * slots + u64::from(number.get()))
}

/// Builds the protocol-visible view of the session's workspaces.
pub(crate) fn snapshot<D: SessionDriver>(session: &Session<D>) -> Snapshot {
    Snapshot {
        groups: session
            .wayland
            .space
            .outputs()
            .map(|output| {
                let name = output.name();
                let showing = session.workspaces.showing(&name);
                GroupSnapshot {
                    output: output.clone(),
                    workspaces: session
                        .workspaces
                        .on(&name)
                        .numbers()
                        .map(|number| {
                            let windows = session.workspaces.windows_on(session, &name, number);
                            WorkspaceSnapshot {
                                id: id_for(&name, number),
                                stable_id: format!("{name}:{number}"),
                                name: session.workspaces.on(&name).label(number),
                                order: number.get(),
                                active: number == showing,
                                urgent: windows.urgent,
                                hidden: number != showing && windows.count == 0,
                            }
                        })
                        .collect(),
                }
            })
            .collect(),
    }
}

/// Switches to what a client committed. Only one monitor may take the
/// keyboard: the one of the last activation.
pub(crate) fn apply_transaction<D: SessionDriver>(
    session: &mut Session<D>,
    directory: &Directory,
    plan: TransactionPlan,
) {
    for (output, id) in &plan.selections {
        if let Some((_, number)) = directory.entry(*id) {
            super::workspaces::switch(session, output, number);
        }
    }
    let Some((name, _)) = plan.focus.filter(|_| !session.session_lock.active()) else {
        return;
    };
    let output = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == name)
        .cloned();
    if let Some(output) = output {
        super::focus_last_on_output(session, &output);
    }
}

/// Pushes the current snapshot to every manager binding.
///
/// Called at the event-loop boundary before clients are flushed, so a change
/// is reflected without a notification call at each place that makes one.
pub(crate) fn sync_ext_workspace<D: SessionDriver>(session: &mut Session<D>) {
    if session.wayland.ext_workspace_state.is_idle() {
        return;
    }
    let snapshot = snapshot(session);
    let display = session.wayland.display_handle.clone();
    session
        .wayland
        .ext_workspace_state
        .sync::<Session<D>>(&display, &snapshot);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_per_monitor_and_number_and_stay_the_same() {
        let workspaces = halley_core::workspace::Layout::default();
        let ids = ["DP-1", "DP-2", "HDMI-A-1"]
            .into_iter()
            .flat_map(|output| {
                workspaces
                    .numbers()
                    .map(move |number| id_for(output, number))
            })
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(ids.len(), 30);
        assert!(ids.contains(&id_for("DP-2", WorkspaceNumber::FIRST)));
    }
}
