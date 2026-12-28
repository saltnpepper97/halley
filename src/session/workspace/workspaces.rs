//! Switching workspaces, moving windows between them, and keeping windows on
//! theirs when a monitor goes away.
//!
//! `halley_core::workspace` knows which workspace each monitor shows. A
//! window's workspace is the one it is parked on, or else the one its monitor
//! shows, so a window that moves between monitors needs no bookkeeping here.

use halley_core::field::{Vec2, WindowId};
use halley_core::workspace::{Layout, Layouts, WorkspaceNumber, WorkspaceTarget, Workspaces};
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, SERIAL_COUNTER};

use super::parking::{self, ParkedPopup};
use super::{Session, SessionDriver};
use crate::window::records::{Home, WindowRecord};

pub(crate) struct WorkspacesState {
    model: Workspaces,
    pub(super) popups: Vec<ParkedPopup>,
}

impl WorkspacesState {
    pub(crate) fn new(layouts: Layouts) -> Self {
        Self {
            model: Workspaces::new(layouts),
            popups: Vec::new(),
        }
    }

    /// The workspaces a monitor has.
    pub(crate) fn on(&self, output: &str) -> &Layout {
        self.model.on(output)
    }

    /// The workspace a monitor shows.
    pub(crate) fn showing(&self, output: &str) -> WorkspaceNumber {
        self.model.active(output)
    }

    /// The workspace a window is on.
    pub(crate) fn of(&self, record: &WindowRecord) -> WorkspaceNumber {
        record
            .parked
            .map_or_else(|| self.showing(&record.output), |parked| parked.workspace)
    }
}

/// What a pager shows about one workspace.
pub(crate) struct WorkspaceWindows {
    pub(crate) count: usize,
    pub(crate) urgent: bool,
}

impl WorkspacesState {
    pub(crate) fn windows_on<D: SessionDriver>(
        &self,
        session: &Session<D>,
        output: &str,
        number: WorkspaceNumber,
    ) -> WorkspaceWindows {
        session
            .windows
            .records()
            .filter(|record| {
                record.attached
                    && record.carried.is_none()
                    // Pinned windows are on the monitor, not on a workspace.
                    && !super::pins::stays(session, record)
                    && record.output == output
                    && self.of(record) == number
            })
            .fold(
                WorkspaceWindows {
                    count: 0,
                    urgent: false,
                },
                |windows, record| WorkspaceWindows {
                    count: windows.count + 1,
                    urgent: windows.urgent || record.urgent,
                },
            )
    }
}

/// Switching would pull windows out from under the lock screen, a drag or a
/// selection in progress, so it is refused until those end.
fn switching_allowed<D: SessionDriver>(session: &Session<D>) -> bool {
    !session.session_lock.active()
        && !session.interactions.has_grab()
        && !session.capture.is_active()
}

fn output_named<D: SessionDriver>(session: &Session<D>, name: &str) -> Option<Output> {
    session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == name)
        .cloned()
}

/// Show another workspace on one monitor. The others keep theirs.
pub(crate) fn switch<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    to: WorkspaceNumber,
) -> bool {
    if !switching_allowed(session) {
        return false;
    }
    show(session, output, to)
}

/// What the key of a workspace does: show it, or go back to the one before if
/// it is showing already. Bars and scripts say where to go and use [`switch`].
pub(crate) fn switch_by_key<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    to: WorkspaceNumber,
) -> bool {
    let before = session
        .workspaces
        .model
        .previous(output)
        .filter(|_| session.settings.workspaces.back_and_forth)
        .filter(|_| session.workspaces.showing(output) == to);
    switch(session, output, before.unwrap_or(to))
}

fn show<D: SessionDriver>(session: &mut Session<D>, name: &str, to: WorkspaceNumber) -> bool {
    let Some(output) = output_named(session, name) else {
        return false;
    };
    if session.workspaces.showing(name) == to || !session.workspaces.on(name).contains(to) {
        return false;
    }
    let now = crate::frame_clock::monotonic_now();
    dismiss_popup(session);
    super::zoom_fit::leave_output(session, name);
    crate::shell::focus_cycle::cancel(session);
    super::browse::cancel(session);
    session.windows.sync_from_space(&session.wayland.space);

    let owned_focus = crate::wayland::focus::selected_output(&session.wayland) == Some(&output)
        || session.windows.focused().is_some_and(|id| {
            session
                .windows
                .record(id)
                .is_some_and(|record| record.output == name)
        });
    let outgoing = super::workspace_slide::capture(session, &output);
    let Some(change) = session.workspaces.model.activate(name, to) else {
        return false;
    };

    let leaving = ids_on(session, name, |record| {
        record.parked.is_none() && !super::pins::stays(session, record)
    });
    for id in leaving {
        parking::park(session, id, change.from);
    }
    session.render.window_close_animations.remove_output(name);
    session
        .cameras
        .switch_workspace(name, change.from, change.to);
    let coming = ids_on(session, name, |record| {
        record.carried.is_none() && record.parked.is_some_and(|parked| parked.workspace == to)
    });
    let wanted = parking::unpark(session, coming);
    if let Some(keep) = session
        .windows
        .focused_on_output(name)
        .and_then(|id| session.windows.record(id))
        .map(|record| record.surface.clone())
    {
        session.fullscreen.keep_one_presenting(name, &keep);
    }
    session.sync_fullscreen_camera(&output, now);
    parking::apply_wants(session, wanted);
    super::overview::workspace_shown(session, name);
    if let Some(outgoing) = outgoing {
        super::workspace_slide::start(session, &output, outgoing, change, now);
    }

    session.wayland.space.refresh();
    if owned_focus {
        // The workspace comes before windows that are on all of them.
        let own = last_used_here(session, name);
        match own {
            Some(window) => {
                crate::wayland::focus::select_output(&mut session.wayland, &output);
                super::focus_window(session, &window, SERIAL_COUNTER.next_serial());
            }
            None => super::focus_last_on_output(session, &output),
        }
    } else {
        super::sync_keyboard_focus(session, SERIAL_COUNTER.next_serial());
    }
    super::pointer::update_client_state(session, session.start_time.elapsed().as_millis() as u32);
    session.request_redraw();
    true
}

/// The window used last on the workspace a monitor shows, pinned ones aside.
fn last_used_here<D: SessionDriver>(
    session: &Session<D>,
    output: &str,
) -> Option<smithay::desktop::Window> {
    let used = session.windows.last_focus_ms();
    session
        .windows
        .records()
        .filter(|record| {
            record.in_sight() && record.output == output && !super::pins::stays(session, record)
        })
        .filter_map(|record| Some((*used.get(&record.id)?, record.id.as_u64(), record)))
        .max_by_key(|(used, id, _)| (*used, *id))
        .map(|(.., record)| record.window.clone())
}

pub(super) fn dismiss_popup<D: SessionDriver>(session: &mut Session<D>) {
    let Some(mut grab) = session.popup_grab.take() else {
        return;
    };
    grab.ungrab(smithay::desktop::PopupUngrabStrategy::All);
    if let Some(pointer) = session.seat.get_pointer() {
        pointer.unset_grab(
            session,
            SERIAL_COUNTER.next_serial(),
            smithay::backend::input::InputTime::now(),
        );
    }
    if let Some(keyboard) = session.seat.get_keyboard() {
        keyboard.unset_grab(session);
    }
}

fn ids_on<D: SessionDriver>(
    session: &Session<D>,
    output: &str,
    filter: impl Fn(&WindowRecord) -> bool,
) -> Vec<WindowId> {
    session
        .windows
        .records()
        .filter(|record| record.output == output && filter(record))
        .map(|record| record.id)
        .collect()
}

/// Show the workspace a window is on, if it is not showing already.
pub(crate) fn reveal<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let Some(record) = session.windows.record(id) else {
        return false;
    };
    let Some(parked) = record.parked else {
        return true;
    };
    if record.carried.is_some() {
        return super::carry::drop_chosen(session, id);
    }
    let output = record.output.clone();
    switch(session, &output, parked.workspace)
}

/// Move a window, with its dialogs, to another workspace on its monitor.
pub(crate) fn move_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    to: WorkspaceNumber,
) -> bool {
    if !switching_allowed(session) {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    if record.carried.is_some()
        || session.workspaces.of(&record) == to
        || !session.workspaces.on(&record.output).contains(to)
    {
        return false;
    }
    if super::pins::stays(session, &record) {
        session.show_message("A pinned window is on every workspace");
        return false;
    }
    let had_focus = session.windows.focused() == Some(id);
    dismiss_popup(session);
    for member in with_dialogs(session, &record) {
        relocate(session, member, to);
        if let Some(record) = session.windows.record_mut(member) {
            record.home = None;
        }
    }
    super::tiling::arrive(session, id);
    let Some(output) = output_named(session, &record.output) else {
        return true;
    };
    session.sync_fullscreen_camera(&output, crate::frame_clock::monotonic_now());
    session.wayland.space.refresh();
    if had_focus && session.settings.workspaces.follow_moved_window {
        // The window was focused last, so the switch gives focus to it.
        show(session, &record.output, to);
    } else if had_focus {
        super::focus_last_on_output(session, &output);
    } else {
        super::sync_keyboard_focus(session, SERIAL_COUNTER.next_serial());
    }
    super::pointer::update_client_state(session, session.start_time.elapsed().as_millis() as u32);
    session.request_redraw();
    true
}

/// Move the window that has focus on a monitor.
pub(crate) fn move_focused<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    to: WorkspaceNumber,
) -> bool {
    session
        .windows
        .focused_on_output(output)
        .is_some_and(|id| move_window(session, id, to))
}

pub(super) fn with_dialogs<D: SessionDriver>(
    session: &Session<D>,
    root: &WindowRecord,
) -> Vec<WindowId> {
    let workspace = session.workspaces.of(root);
    let neighbours = session
        .windows
        .records()
        .filter(|record| {
            record.attached
                && record.carried.is_none()
                && record.output == root.output
                && session.workspaces.of(record) == workspace
        })
        .collect::<Vec<_>>();
    let mut family = vec![root];
    // Each pass adds one more level of nested dialogs.
    loop {
        let children = neighbours
            .iter()
            .copied()
            .filter(|record| {
                !family.iter().any(|member| member.id == record.id)
                    && crate::window::stacking::parent_window_from(
                        neighbours.iter().map(|record| &record.window),
                        &record.window,
                    )
                    .is_some_and(|parent| family.iter().any(|member| member.window == parent))
            })
            .collect::<Vec<_>>();
        if children.is_empty() {
            return family.iter().map(|record| record.id).collect();
        }
        family.extend(children);
    }
}

/// Take one window to another workspace of its monitor, keeping its place on
/// the screen: the two workspaces may be looking at different parts of their
/// Fields.
fn relocate<D: SessionDriver>(session: &mut Session<D>, id: WindowId, to: WorkspaceNumber) {
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    let from = session.workspaces.of(&record);
    let showing = session.workspaces.showing(&record.output);
    let delta = view_offset(session, &record.output, from, to);
    let surface = &record.surface;

    if session.maximize.contains(surface) {
        let resident = session.maximize.surface_on(&record.output, to).cloned();
        if let Some(restore) =
            resident.and_then(|_| session.maximize.take_scope_restore(&record.output, to))
        {
            super::configure_field_geometry(session, &restore);
        }
        session.maximize.move_to_workspace(surface, to);
        session.maximize.translate_restore(surface, delta);
    }
    session.fullscreen.translate_restore(surface, delta);

    if from == showing {
        parking::park(session, id, to);
    } else if let Some(parked) = session
        .windows
        .record_mut(id)
        .and_then(|record| record.parked.as_mut())
    {
        parked.workspace = to;
    }
    // A fullscreen or maximized window sits on the monitor, not in the Field.
    if !session.fullscreen.is_fullscreen_or_pending(surface)
        && !session.maximize.contains(surface)
        && let Some(location) = session
            .windows
            .record(id)
            .map(|record| record.geometry.loc + delta)
    {
        session.windows.place_offstage(id, &record.output, location);
    }
    if to == showing {
        let wanted = parking::unpark(session, vec![id]);
        session
            .fullscreen
            .keep_one_presenting(&record.output, surface);
        parking::apply_wants(session, wanted);
    }
}

fn view_offset<D: SessionDriver>(
    session: &Session<D>,
    output: &str,
    from: WorkspaceNumber,
    to: WorkspaceNumber,
) -> Point<i32, Logical> {
    let showing = session.workspaces.showing(output);
    let center = |workspace| session.cameras.workspace_center(output, workspace, showing);
    let (Some(from), Some(to)) = (center(from), center(to)) else {
        return Point::default();
    };
    let delta = Vec2 {
        x: to.x - from.x,
        y: to.y - from.y,
    };
    (delta.x.round() as i32, delta.y.round() as i32).into()
}

/// Where a window about to open belongs, before its monitor is certain.
#[derive(Clone, Debug)]
pub(crate) enum Destination {
    /// The workspace its monitor shows.
    Showing,
    /// The one it was on before it unmapped, or its parent's.
    Workspace(WorkspaceNumber),
    /// The one its rule asks for, on whichever monitor it opens.
    Rule(WorkspaceTarget),
    /// The drawer, with its parent.
    Drawer,
}

impl Destination {
    /// The workspace this means on `output`. A name that monitor does not have
    /// means the one it shows.
    pub(crate) fn on<D: SessionDriver>(
        &self,
        session: &Session<D>,
        output: &str,
    ) -> WorkspaceNumber {
        let layout = session.workspaces.on(output);
        match self {
            Self::Showing => None,
            Self::Workspace(number) => Some(layout.clamp(*number)),
            Self::Rule(WorkspaceTarget::Number(number)) => Some(layout.clamp(*number)),
            Self::Rule(name) => layout.find(name),
            Self::Drawer => Some(layout.last()),
        }
        .unwrap_or_else(|| session.workspaces.showing(output))
    }

    pub(crate) fn is_showing(&self) -> bool {
        matches!(self, Self::Showing)
    }
}

/// The destination of a window about to open: the workspace it was on before it
/// unmapped, its rule's, or its parent's when that is not showing.
pub(crate) fn destination<D: SessionDriver>(
    session: &Session<D>,
    surface: &WlSurface,
    window: &smithay::desktop::Window,
    rule: &crate::window::rules::ResolvedWindowRule,
) -> Destination {
    let parked = |record: &WindowRecord| {
        record.parked.map_or(Destination::Showing, |parked| {
            Destination::Workspace(parked.workspace)
        })
    };
    if let Some(record) = session
        .windows
        .id_for_surface(surface)
        .and_then(|id| session.windows.record(id))
    {
        return parked(record);
    }
    // A dialog of a carried window goes to its parent, not to a workspace.
    if super::carry::carried_parent(session, window).is_some() {
        return Destination::Drawer;
    }
    if let Some(target) = &rule.open_on_workspace {
        return Destination::Rule(target.clone());
    }
    crate::window::stacking::parent_window_from(
        session.windows.records().map(|record| &record.window),
        window,
    )
    .and_then(|parent| {
        session
            .windows
            .records()
            .find(|record| record.window == parent)
    })
    .map_or(Destination::Showing, parked)
}

/// Put a newly mapped window on its workspace. Returns whether that workspace
/// is hidden, so the window must neither animate nor take focus.
pub(crate) fn settle_new_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    destination: &Destination,
    first_map: bool,
) -> bool {
    if super::carry::keep_new_window(session, id, first_map) {
        return true;
    }
    if super::pins::adopt_dialog(session, id) {
        return true;
    }
    // A window that was parked when it unmapped is back in the `Space` now.
    if !first_map {
        session.windows.unpark(id);
    }
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    let showing = session.workspaces.showing(&record.output);
    let workspace = destination.on(session, &record.output);
    if workspace == showing {
        return false;
    }
    // A new window was placed in the view on screen; a returning one has its
    // own place already.
    let delta = if first_map {
        view_offset(session, &record.output, showing, workspace)
    } else {
        Point::default()
    };
    parking::park(session, id, workspace);
    if let Some(location) = session
        .windows
        .record(id)
        .map(|record| record.geometry.loc + delta)
    {
        session.windows.place_offstage(id, &record.output, location);
    }
    true
}

/// An app asked for attention, which marks its window until it is focused.
/// Returns whether that is all to do, because its workspace is hidden: nothing
/// pulls the user there.
pub(crate) fn ask_for_attention<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let focused = session.wayland.focused_window.clone();
    let Some(record) = session.windows.record_mut(id) else {
        return false;
    };
    let hidden = record.parked.is_some();
    if hidden || focused.as_ref() != Some(&record.surface) {
        record.urgent = true;
        record.waved = false;
        session.request_redraw();
    }
    hidden
}

/// Apply new counts and names. Windows on workspaces that go away move to the
/// last one left on their monitor.
pub(super) fn set_layouts<D: SessionDriver>(session: &mut Session<D>, layouts: &Layouts) {
    if session.workspaces.model.layouts() == layouts {
        return;
    }
    let outputs = session
        .wayland
        .space
        .outputs()
        .map(Output::name)
        .collect::<Vec<_>>();
    for output in outputs {
        let last = layouts.on(&output).last();
        if session.workspaces.showing(&output) > last {
            show(session, &output, last);
        }
    }
    let stranded = session
        .windows
        .records()
        .filter(|record| record.carried.is_none())
        .filter_map(|record| {
            let last = layouts.on(&record.output).last();
            (session.workspaces.of(record) > last).then_some((record.id, last))
        })
        .collect::<Vec<_>>();
    for (id, last) in stranded {
        relocate(session, id, last);
    }
    for record in session.windows.records_mut() {
        if record.carried.is_some()
            && let Some(parked) = record.parked.as_mut()
        {
            parked.workspace = layouts.on(&record.output).clamp(parked.workspace);
        }
        if let Some(home) = record.home.as_mut() {
            home.workspace = layouts.on(&home.output).clamp(home.workspace);
        }
    }
    session.workspaces.model.set_layouts(layouts.clone());
}

/// Tell the user that the monitor in use lacks a workspace they asked for.
pub(super) fn report_missing<D: SessionDriver>(session: &mut Session<D>, target: &WorkspaceTarget) {
    session.show_message(&format!("This monitor has no workspace {target}"));
}

/// Move the windows of a monitor that went away to the same workspaces of
/// another one, remembering where they came from.
pub(super) fn leave_output<D: SessionDriver>(
    session: &mut Session<D>,
    gone: &str,
    origin: Point<i32, Logical>,
    fallback: &Output,
) {
    session.shell.carry.forget_output(gone);
    session.shell.browse.forget_output(gone);
    session.shell.pins.forget_output(gone);
    for id in ids_on(session, gone, |_| true) {
        let Some(record) = session.windows.record(id) else {
            continue;
        };
        // Two monitors can go in a row; the first one is still home.
        let home = match &record.home {
            Some(home) => Home {
                fallback: fallback.name(),
                ..home.clone()
            },
            None => Home {
                output: gone.to_string(),
                workspace: session.workspaces.of(record),
                fallback: fallback.name(),
            },
        };
        let workspace = home.workspace;
        change_output(session, id, workspace, origin, fallback);
        super::tiling::arrive(session, id);
        if let Some(record) = session.windows.record_mut(id) {
            record.home = Some(home);
        }
    }
}

/// Bring back the windows that left when this monitor went away, unless they
/// were moved somewhere else since.
pub(super) fn return_to_output<D: SessionDriver>(session: &mut Session<D>, output: &Output) {
    let name = output.name();
    session.windows.sync_from_space(&session.wayland.space);
    let away = session
        .windows
        .records()
        .filter_map(|record| {
            let home = record.home.as_ref().filter(|home| home.output == name)?;
            // The fallback may have fewer workspaces.
            let refuge = session.workspaces.on(&home.fallback).clamp(home.workspace);
            let untouched = record.output == home.fallback
                && (session.workspaces.of(record) == refuge || super::pins::stays(session, record));
            Some((
                record.id,
                home.workspace,
                untouched.then(|| home.fallback.clone()),
            ))
        })
        .collect::<Vec<_>>();
    for (id, workspace, fallback) in away {
        let origin = fallback
            .and_then(|fallback| output_named(session, &fallback))
            .and_then(|fallback| session.wayland.space.output_geometry(&fallback))
            .map(|geometry| geometry.loc);
        if let Some(origin) = origin {
            change_output(session, id, workspace, origin, output);
            super::tiling::arrive(session, id);
        }
        if let Some(record) = session.windows.record_mut(id) {
            record.home = None;
        }
    }
}

/// Take a window to a workspace of another monitor, or the last one there, at
/// the same place in its Field.
fn change_output<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    workspace: WorkspaceNumber,
    origin: Point<i32, Logical>,
    target: &Output,
) {
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    let Some(target_origin) = session
        .wayland
        .space
        .output_geometry(target)
        .map(|geometry| geometry.loc)
    else {
        return;
    };
    // A pinned window comes along to whatever that monitor shows.
    let workspace = if super::pins::stays(session, &record) {
        session.workspaces.showing(&target.name())
    } else {
        session.workspaces.on(&target.name()).clamp(workspace)
    };
    // Its maximized size belongs to the other monitor.
    if let Some(restore) = session.maximize.take_restore(&record.surface) {
        session.render.fullscreen_textures.remove(&record.surface);
        super::configure_field_geometry(session, &restore);
        if record.parked.is_none() {
            let _ = session.cameras.apply_field_maximize(&record.output, None);
        }
    }
    parking::park(session, id, workspace);
    if let Some(parked) = session
        .windows
        .record_mut(id)
        .and_then(|record| record.parked.as_mut())
    {
        parked.workspace = workspace;
    }
    crate::wayland::set_window_output(&record.window, target);
    let location = session
        .windows
        .record(id)
        .map_or(record.geometry.loc, |record| record.geometry.loc)
        - origin
        + target_origin;
    session.windows.place_offstage(id, &target.name(), location);
    let reassigned = session.fullscreen.reassign_window(
        &session.wayland,
        &session.cameras,
        &record.window,
        target,
    );
    if let Some(reassigned) = reassigned {
        session.render.fullscreen_textures.remove(&record.surface);
        session
            .windows
            .place_offstage(id, &target.name(), reassigned.location);
        crate::xwayland::reconfigure_fullscreen(
            reassigned.external_configure.into_iter().collect(),
        );
    }
    // A carried window stays in the drawer.
    if record.carried.is_none() && session.workspaces.showing(&target.name()) == workspace {
        let wanted = parking::unpark(session, vec![id]);
        parking::apply_wants(session, wanted);
        super::pins::arrived_on(session, id, target);
    }
}
