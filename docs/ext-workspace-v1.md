# ext-workspace-v1

Halley advertises the staging `ext-workspace-v1` protocol, so taskbars, docks,
and scripts can enumerate workspaces and switch between them. A client binds
`ext_workspace_manager_v1` and receives one workspace group per mapped output.

Halley has no workspaces at the moment, so every group is empty and a committed
request changes nothing. The protocol layer itself is complete; the rest of
this page describes how it treats the workspaces it is given.

The session stays authoritative. The protocol layer holds no second mutable
workspace model: it publishes a read-only snapshot at the event-loop boundary
and reduces each committed batch of requests to one plan.

## Mapping

| Protocol concept | Halley |
|---|---|
| Workspace group | One currently mapped output |
| Workspace | One workspace of that output, including empty ones |
| 1-D coordinate | Published slot, 0-based |

Coordinates are sent as a single dense dimension: the workspace's slot
(1-based internally), minus one, as a native-endian `u32`. Clients should use
them only to order the workspaces of a group.

## Supported requests

| Request | Behaviour |
|---|---|
| `ext_workspace_manager_v1.commit` | Applies the queued transaction atomically |
| `ext_workspace_manager_v1.stop` | Answered with `finished`; the binding is dropped |
| `ext_workspace_handle_v1.activate` | Activates that workspace on its output |
| `ext_workspace_handle_v1.deactivate` | Clears the output only if that workspace is the active one |
| `ext_workspace_handle_v1.destroy` | Drops the client's handle; the workspace is untouched |
| `ext_workspace_group_handle_v1.destroy` | Drops the client's group handle; workspace handles keep working |

Advertised capabilities are deliberately narrow:

* workspace capabilities: `activate | deactivate` only
* group capabilities: empty, so `create_workspace` is never advertised

`remove`, `assign`, and `create_workspace` are therefore ignored. They never
mutate Halley, exactly as the protocol requires for unsupported requests.

## Transactions

Requests queue until `commit`. The transaction is then reduced against current
state before anything is applied:

* the last request for an output wins, so activating two workspaces on one
  output leaves only the second active;
* `deactivate` clears an output only when its target is the workspace that would
  be active there, so deactivating an unrelated workspace leaves the active
  selection alone;
* targets are revalidated at commit, so a request made on a handle that was
  since destroyed, or naming a workspace that no longer exists, is discarded;
* only the final state per output is applied, so a client never sees an
  intermediate animation or a transient focus change.

Repeating a request is idempotent, so a taskbar that re-sends "activate" cannot
close the workspace it is highlighting.

A transaction spanning several outputs switches all of them, but the keyboard
goes to at most one: the final applicable activation, or the single output of a
one-output transaction.

## Resource lifetimes

Protocol state is tracked per manager *binding*, not per client, so a client may
bind `ext_workspace_manager_v1` more than once and sees independent handles for
the same workspaces. Handles are owned per binding and never shared.

* A client destroying a handle never deletes a workspace.
* A retired handle (after `removed`) stays inert. A later re-advertisement uses
  a fresh object instead of reviving the old one.
* A handle a client destroyed outright is not re-advertised to that binding, so
  a client that prefers to manage its own objects cannot cause a
  create/destroy loop.
* Stopping the manager discards pending work and finishes the binding. Client
  disconnect drops the binding through the manager object's destruction.
* Every update batch ends with `done`; unchanged snapshots send nothing at all.

Event ordering follows the protocol's lifecycle rules: a workspace is a member
of at most one group, `workspace_leave` precedes any removal, and a workspace
handle is removed only while it belongs to no group.

## Outputs

One group is advertised per currently mapped output, and a workspace is advertised
only while its owning output is mapped.

When an output disappears, its group and the handles of its workspaces are
retired; Halley's own records are untouched, and no workspace is silently
migrated to another output. Membership is removed before the group is removed.

Output identity, not just the output name, is tracked. A monitor that
disconnects and reconnects under the same name is a new output, so its
re-advertised groups and workspaces always use fresh objects rather than
reviving stale handles.

`wl_output` association is handled for both orders: a `wl_output` bound after the
manager still receives `output_enter`, and binding `wl_output` more than once
associates every object exactly once.

## Limitations

* No persistent workspace identifiers are sent. The runtime `WorkspaceId` is not
  evidence of stable identity across compositor restarts, and the protocol
  reserves `id` for workspaces that clients may store preferences against.
* `urgent` and `hidden` are never set.
* Client-driven creation, removal, and reassignment are not supported.
* Advertised behaviour is driven from the event-loop boundary in both the nested
  (`winit`) and hardware (`tty`) sessions, immediately before clients are
  flushed.

## Tests

`src/wayland/desktop/ext_workspace.rs` carries the pure logic — snapshot types, the
transaction reducer, and capability constants — with unit tests for reduction
and idempotence.

`tests/ext_workspace_protocol.rs` compiles that module directly with `#[path]`
and drives the production dispatch code over a real Wayland socket with a stub
workspace model. It covers initial enumeration, commit atomicity, per-binding and
per-client independence, unsupported requests, external model changes, output
removal and reconnection ordering, late `wl_output` binds, and manager `stop`.
