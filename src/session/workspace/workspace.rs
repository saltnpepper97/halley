//! Session policy for the staging `ext-workspace-v1` global.
//!
//! [`crate::wayland::ext_workspace`] owns protocol objects, snapshots, and
//! transactions. This module owns what only the session knows: which outputs
//! and workspaces exist. Each mapped output is one workspace group. Halley has
//! no workspaces yet, so every group is empty.

use super::{Session, SessionDriver};
use crate::wayland::ext_workspace::{GroupSnapshot, Snapshot};

/// Builds the protocol-visible view of the session's outputs.
pub(crate) fn snapshot<D: SessionDriver>(session: &Session<D>) -> Snapshot {
    Snapshot {
        groups: session
            .wayland
            .space
            .outputs()
            .map(|output| GroupSnapshot {
                output: output.clone(),
                workspaces: Vec::new(),
            })
            .collect(),
    }
}

/// Pushes the current snapshot to every manager binding.
///
/// Called at the event-loop boundary before clients are flushed, so output
/// changes are reflected without a notification call at each of them.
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
