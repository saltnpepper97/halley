# Halley compositor API

`halley-api` is Halley's supported integration boundary for launchers, panels,
automation, testing tools, and desktop components. It is the layer external
programs should build against. `halley-ipc` is the private wire codec used by
the SDK and compositor; its postcard representation is not a public contract.

`halley --version` reports the installed compositor binary's version and Halley
API version. `halleyctl --version` reports only the CLI's own version and works
without a running compositor. To inspect a running compositor, use the SDK's
`Client::server_info()` handshake result.

## Add the SDK

From a sibling project beside the active Halley checkout, use a path dependency:

```toml
[dependencies]
halley-api = { path = "../halley/halley-api" }
```

An application normally opens one `Client` and retains it. The client performs
an API-version handshake when it connects and keeps its command socket open:

```rust
use halley_api::{Client, NodeSelector};

fn main() -> halley_api::Result<()> {
    let client = Client::connect()?;
    println!("Halley {}", client.server_info().compositor_version);
    client.focus_node(Some(NodeSelector::Latest), None)
}
```

`Client::connect()` discovers the compositor socket beneath
`$XDG_RUNTIME_DIR/halley`. `Client::connect_to()` supports tests and custom
session wiring. `Client::connect_with()` additionally accepts read and write
timeouts.

`Client` is safe to share between threads. Commands on one client are
serialized over its persistent connection; a subscription owns a separate
connection so a blocking event reader never blocks commands.

## Supported operations

The version-2 semantic API includes:

| Area | Operations |
| --- | --- |
| Server | handshake, version and capability discovery, quit request |
| Outputs | list output modes, logical placement, and display scale; set DPMS state |
| Nodes | list, inspect, focus, move (default, explicit distance, or exact position), close, collapse, restore, and toggle |
| Workspaces | list each output's workspaces, show one, move a window to one |
| Bearings | query visibility; show, hide, or toggle |
| Capture | interactive menu/selection; immediate output, node-ID, or rectangle screenshots |
| Configuration | discover the selected path and request a live reload |
| Events | output, node, node-geometry, workspace, and config changes |

Selectors and IDs are semantic types such as `NodeId` and `NodeSelector`;
callers do not construct wire requests.
Public state and event values implement Serde serialization and deserialization
for application persistence, logging, and JSON output.

## Movement distances

`Client::move_node` retains the original 80-Field-unit nearest-free placement.
`Client::move_node_by` requests up to a positive whole-number distance along one
axis, stopping at the first landmark obstruction. It requires the optional
`node-move-distance-v1` capability and returns `Unsupported` before sending a new
request when the running compositor lacks it. Invalid distances return
`InvalidRequest`; the accepted range is `1..=i32::MAX`.

```rust
use halley_api::{Client, NodeMoveDirection, NodeSelector};

fn nudge(client: &Client) -> halley_api::Result<()> {
    client.move_node_by(NodeMoveDirection::Right, 10, Some(NodeSelector::Focused), None)
}
```

Field units match logical coordinates at native camera zoom. Output scaling and
camera zoom affect screen distance, not the requested Field distance. Explicit
movement does not jump sideways or tunnel through obstructions; expanded windows
may overlap each other. A blocked move succeeds without displacement; pinned
objects reject movement. Existing selectors and output filters apply unchanged.
`Client::move_node_to(x, y, selector, output)` requests exact placement of the
client top-left (or collapsed marker center) relative to the selected window's
monitor Field origin. Signed coordinates allow negative positions. Blocked or
unrepresentable targets fail without relocating the node. It checks the optional
`node-move-to-v1` capability before sending a request, returning `Unsupported`
when absent. The existing selector/default/output-filter rules still apply.

Ordinary expanded-window movement follows `animations.window-move`; the API
acknowledges the committed destination, while the compositor presents the motion.
Repeated movement retargets from the visible position. Pinned, detached,
fullscreen, maximized, or grabbed windows reject movement. Collapsed markers retain node animation behavior.

Public API version 2 and private IPC version 29 removed clusters and added
workspaces. Everything else keeps its meaning and its existing encoding. Rebuild companion tools with the compositor.

## Workspaces

`Client::workspaces(output)` lists the [workspaces](workspaces.md) of one output
or of all of them, with how many windows each holds, whether it is showing, and
whether an app on it wants attention. `Client::switch_workspace(number, output)`
shows one, on the selected output when none is named, without moving focus to
another monitor. `Client::move_node_to_workspace(number, selector, output)`
sends a window to a workspace of the output it is on. A number that does not
exist fails with `InvalidRequest`, and a locked session or a drag in progress
with `Busy`.

`NodeInfo::workspace` is the workspace a window is on; `visible` is `false`
while that workspace is hidden. The `Latest` selector, and a request without a
selector, only consider windows on workspaces that are showing.
`EventTopic::Workspaces` delivers the complete list whenever it changes.

## Screenshots and automation

`Client::capture_target(CaptureTarget)` requires the `direct-capture-v1`
capability. It returns `CaptureOutcome::Saved(path)` only after the PNG has
been written, or `Cancelled` after interactive cancellation. Explicit targets
capture immediately without confirmation or keyboard/pointer grabs. They show
the normal saved-image notification with a preview and Copy/Open actions:

```rust
use halley_api::{CaptureRect, CaptureTarget, Client, NodeId};

fn capture(client: &Client, node_id: NodeId) -> halley_api::Result<()> {
    client.capture_target(CaptureTarget::Screen { output: Some("DP-1".into()) })?;
    client.capture_target(CaptureTarget::Window { node_id })?;
    client.capture_target(CaptureTarget::Region {
        output: Some("DP-1".into()),
        rect: Some(CaptureRect { x: 100, y: 50, width: 800, height: 600 }),
    })?;
    Ok(())
}
```

Obtain window IDs from `Client::nodes` or `halleyctl node list --json`. Capture
uses the node's window directly without focusing or revealing it. Titles are
not capture selectors. Closed nodes fail with `NotFound`; unavailable window
content or encoding failures return an error rather than opening a picker.

The matching CLI commands are:

```sh
halleyctl capture screen -o DP-1
halleyctl capture window 123
halleyctl capture region -o DP-1 --rect 100 50 800 600
```

Notifications are enabled by default for screen, window, and region captures.
For automation, opt out with `--silent`, for example:

```sh
halleyctl capture screen -o DP-1 --silent
halleyctl capture window 123 --silent
halleyctl capture region -o DP-1 --rect 100 50 800 600 --silent
```

SDK callers use `Client::capture_target_with_options(target, CaptureOptions {
silent: true })`. Silent capture requires the `silent-capture-v1` capability;
unsupported servers return `Unsupported` without sending the new wire request.
Silent mode suppresses the saved notification, not any required selection UI,
and still returns the completed PNG path. Starting a direct capture clears the
previous screenshot card so repeated captures do not include that card.

Rectangles use **logical pixels relative to the output's top-left**. X/Y must
be nonnegative, dimensions positive, and the complete rectangle must fit within
the output. Invalid rectangles fail with `InvalidRequest`, without clipping.
Display scale determines the saved physical pixel dimensions; for example,
a 100 by 80 logical rectangle at scale 1.5 produces a 150 by 120 PNG.

`Screen { output: None }` opens a screen picker. `Region { rect: None, .. }`
opens region selection, restricted to the specified output when provided;
removing that output cancels selection. `Menu` opens the existing native menu,
including interactive window selection. These interactive requests retain the
saved preview card and can be cancelled. The Print shortcut and portal consent
flows retain their existing behavior. Locked sessions reject capture, and an
active picker causes competing requests to fail with `Busy`.

The existing `Client::capture(mode, output)` remains supported. Its explicit
screen output also captures immediately; window mode retains the legacy picker.
The new CLI requires the new compositor capability and reports `Unsupported`
until an upgraded compositor is running. The public API version remains 1;
the private IPC version is 25, with new requests appended so existing request
encodings remain valid.

## Subscriptions

A subscription returns a race-free initial snapshot and then ordered deltas:

```rust
use halley_api::{Client, Event, EventTopic};

fn watch() -> halley_api::Result<()> {
    let client = Client::connect()?;
    let mut subscription = client.subscribe([EventTopic::Nodes])?;
    render_full_state(&subscription.initial.nodes);

    for event in &mut subscription.events {
        match event? {
            Event::NodeAdded { node, .. } | Event::NodeChanged { node, .. } => {
                update_node(node)
            }
            Event::NodeRemoved { id, .. } => remove_node(id),
            _ => {}
        }
    }
    Ok(())
}

# fn render_full_state(_: &[halley_api::NodeInfo]) {}
# fn update_node(_: halley_api::NodeInfo) {}
# fn remove_node(_: halley_api::NodeId) {}
```

Every delta carries a monotonically increasing sequence number. The SDK checks
continuity and returns `ErrorKind::Protocol` on a gap; reconnect and rebuild
from the next initial snapshot in that case. The compositor uses a bounded
queue per subscriber and disconnects a consumer that cannot keep up, so a
stalled panel cannot consume unbounded compositor memory.

`EventTopic::NodeGeometry` is separate from `EventTopic::Nodes` because motion
can be high-volume. Subscribe only when live geometry is actually required.

## Errors and compatibility

All SDK operations return `halley_api::Result<T>`. Branch on `Error::kind()`;
messages are diagnostics for humans and are not stable parsing targets. Public
categories include `Connection`, `Protocol`, `InvalidRequest`, `NotFound`,
`Ambiguous`, `Unsupported`, `VersionMismatch`, `Busy`, and `Internal`.

`HALLEY_API_VERSION` versions the semantic contract. The handshake fails with
`VersionMismatch` when a compositor cannot provide that contract. Capability
strings allow optional extensions to be detected without guessing from the
compositor version. Changes to the private IPC codec do not by themselves
change the API version.

The workspace's `halleyctl` and the standalone [Halley Lift](https://github.com/saltnpepper97/halley-lift) are reference consumers: neither
constructs low-level wire messages.

## Surface dismissal

SDK 0.6 provides optional `wayland-client` and `wayland-server` features for
`halley-surface-dismissal-v1`. This is a surface-bound Wayland interface, separate
from the command socket. The protocol XML ships in `halley-api/protocols`.

Bind `halley_surface_dismissal_manager_v1` if advertised, then call `watch` with
an owned surface that already has a layer-shell role. Handle `outside_press` on
the resulting object in the application's Wayland dispatch. Destroy the watch
to cancel it or after its one event. The application decides how to dismiss its
UI; Halley never closes it on the application's behalf.

Only an outside left-button press while a buffer-mapped surface owns keyboard
focus (directly or through a popup) produces an event. Passive layers cannot
observe outside input.
The watch is one-shot; inside presses, including the layer's popups, right
buttons, and releases do not trigger it. Unmapping permanently cancels existing
watches; remapping needs a new watch. Initial configuration before the first
buffer does not cancel a watch. Destroying the manager does not cancel watches.
The outside press and release retain ordinary delivery to the underlying target.
Session-lock input isolation applies before notifications. The protocol exposes
no pointer coordinates, target identities, or events for another client's
surface. Surface references are scoped to the requesting Wayland connection.

An absent global is normal on older compositors. Applications retain their
Escape and optional focus-loss paths. Older Lift builds do not opt in, so update
Lift together with a compositor that removes its old application-specific rule.

## Consumer tests

Enable `halley-api`'s `test-support` feature in dev-dependencies to use
`test_support::request` and `test_support::reply` with Unix sockets. Fixtures
exchange public SDK values, while the SDK owns private encoding and versioning.
The helpers cover handshake, subscriptions, node queries, focus, basics,
and config operations. Unsupported fixture operations return a typed error.
Tests own their accept deadlines, socket timeouts, stalls, and disconnects.

## Library ownership

`halley-api` owns compositor commands, observations, and optional public
protocol bindings. It does not own an application event loop, launcher search,
widgets, or dismissal decisions. `halley-ui` owns reusable layout, components,
text editing, rendering, and accessibility. Applications interpret UI events and
invoke the SDK themselves; the UI toolkit does not depend on the SDK.
