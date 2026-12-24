//! Joined windows: putting both where their join says, and ending joins.
//!
//! `session.joins` holds where every joined window belongs. A change of size
//! needs an answer from both apps, which take their own time. The new contents
//! of whichever answers first are held back until the other is ready, and both
//! show in the same frame, so the two never come apart. An app that does not
//! answer is waited for only briefly.

use std::time::Duration;

use calloop::timer::{TimeoutAction, Timer};
use calloop::{LoopHandle, RegistrationToken};
use halley_core::field::WindowId;
use halley_core::join::{Axis, Edges, Frame, Join, Limits, Side};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, Resource};
use smithay::utils::{Logical, Point, Rectangle, Serial, Size};
use smithay::wayland::compositor::{Barrier, CompositorHandler, add_blocker, with_states};
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::xdg::{SurfaceCachedState, XdgToplevelSurfaceData};

pub(crate) mod choose;

use super::travel::LocalRect;
use super::{Session, SessionDriver};
use crate::window::records::WindowRecord;

/// How long both windows wait for an app that does not answer.
const PATIENCE: Duration = Duration::from_millis(200);

/// Changes of size the apps have been asked for and not yet answered.
pub(super) struct Policy<D: SessionDriver> {
    handle: LoopHandle<'static, Session<D>>,
    changes: Vec<Change>,
}

impl<D: SessionDriver> Policy<D> {
    pub(super) fn new(handle: LoopHandle<'static, Session<D>>) -> Self {
        Self {
            handle,
            changes: Vec::new(),
        }
    }

    fn take(&mut self, id: WindowId) -> Option<Change> {
        let index = self
            .changes
            .iter()
            .position(|change| change.join.contains(id))?;
        let change = self.changes.swap_remove(index);
        if let Some(alarm) = change.alarm {
            self.handle.remove(alarm);
        }
        Some(change)
    }
}

/// One change of size on its way.
struct Change {
    join: Join,
    /// What each app still has to answer, in the order of the members.
    waiting: [Option<(WlSurface, Serial)>; 2],
    /// New contents held back until both are ready.
    held: Vec<(Client, Barrier)>,
    alarm: Option<RegistrationToken>,
    motion: Motion,
}

/// How a change shows.
#[derive(Clone, Copy)]
pub(super) enum Motion {
    /// At once, for one that follows the user's hand.
    None,
    /// Both windows glide from where they are.
    Glide,
    Arrive(Arrival),
}

/// A window on its way into a join, and where it was on screen.
#[derive(Clone, Copy)]
pub(super) struct Arrival {
    pub window: WindowId,
    pub from: LocalRect,
}

fn rectangle(frame: Frame) -> Rectangle<i32, Logical> {
    Rectangle::new((frame.x, frame.y).into(), (frame.w, frame.h).into())
}

/// Where a window is with its titlebar and border.
pub(super) fn frame_of<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> Frame {
    let outer = crate::titlebar::outer_rect_for_client(
        &record.window,
        Rectangle::new(record.geometry.loc, record.window.geometry().size),
        &session.settings.decorations,
        &session.settings.font,
    );
    Frame {
        x: outer.loc.x,
        y: outer.loc.y,
        w: outer.size.w,
        h: outer.size.h,
    }
}

/// The sizes an app accepts, with its titlebar and border.
pub(super) fn limits_of<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Limits {
    let Some(record) = session.windows.record(id) else {
        return Limits::default();
    };
    let window = &record.window;
    let (min, max) = match window.toplevel() {
        Some(toplevel) => with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            let state = cached.current();
            (state.min_size, state.max_size)
        }),
        None => (
            crate::xwayland::constrain_window_size(window, (1, 1).into()),
            crate::xwayland::constrain_window_size(window, (i32::MAX, i32::MAX).into()),
        ),
    };
    let field = &session.settings.field;
    let (left, right, top, bottom) = crate::titlebar::frame_extents(
        window,
        &session.settings.decorations,
        &session.settings.font,
    );
    let (across, down) = (left + right, top + bottom);
    // Zero means the app has no limit.
    let most = |length: i32, extra: i32| match length {
        ..=0 => i32::MAX,
        length => length.saturating_add(extra),
    };
    let max = (most(max.w, across), most(max.h, down));
    Limits {
        min: (
            (min.w.max(field.min_window_width) + across).min(max.0),
            (min.h.max(field.min_window_height) + down).min(max.1),
        ),
        max,
    }
}

pub(super) fn limits<D: SessionDriver>(session: &Session<D>, join: &Join) -> [Limits; 2] {
    join.members().map(|id| limits_of(session, id))
}

/// Put both windows where `join` says.
pub(super) fn place<D: SessionDriver>(session: &mut Session<D>, join: Join, motion: Motion) {
    session.joins.set(join);
    let [first, _] = join.members();
    // A change on its way is finished first, and then this one follows it.
    if session
        .join_changes
        .changes
        .iter()
        .any(|change| change.join.contains(first))
    {
        return;
    }
    let mut change = Change {
        join,
        waiting: [None, None],
        held: Vec::new(),
        alarm: None,
        motion,
    };
    for (index, id) in join.members().into_iter().enumerate() {
        change.waiting[index] = ask(session, &join, id);
    }
    if change.waiting.iter().all(Option::is_none) {
        finish(session, change);
        return;
    }
    let alarm = session.join_changes.handle.insert_source(
        Timer::from_duration(PATIENCE),
        move |_, _, session| {
            if let Some(mut change) = session.join_changes.take(first) {
                // This is its alarm, which ends by itself.
                change.alarm = None;
                finish(session, change);
            }
            TimeoutAction::Drop
        },
    );
    match alarm {
        Ok(token) => {
            change.alarm = Some(token);
            session.join_changes.changes.push(change);
        }
        // Without an alarm an app could hold the other one up for good.
        Err(_) => finish(session, change),
    }
}

fn client_rect<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    frame: Frame,
) -> Rectangle<i32, Logical> {
    crate::titlebar::client_rect_for_outer(
        &record.window,
        rectangle(frame),
        &session.settings.decorations,
        &session.settings.font,
    )
}

/// Ask an app for the size its join gives it. Returns what to wait for.
fn ask<D: SessionDriver>(
    session: &mut Session<D>,
    join: &Join,
    id: WindowId,
) -> Option<(WlSurface, Serial)> {
    let record = session.windows.record(id)?.clone();
    let target = client_rect(session, &record, join.frame(id)?);
    let Some(toplevel) = record.window.toplevel() else {
        // X11 has no such answer to wait for.
        crate::xwayland::configure_window(session, &record.window, target);
        return None;
    };
    toplevel.with_pending_state(|state| state.size = Some(target.size));
    let serial = toplevel.send_pending_configure()?;
    (record.window.geometry().size != target.size).then_some((record.surface, serial))
}

/// Runs before a surface shows new contents. Holds back an app's answer until
/// both have answered.
pub(super) fn before_commit<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let Some(change) = session.join_changes.changes.iter_mut().find(|change| {
        change
            .waiting
            .iter()
            .flatten()
            .any(|(waiting, _)| waiting == surface)
    }) else {
        return;
    };
    let answered = with_states(surface, |states| {
        let data = states.data_map.get::<XdgToplevelSurfaceData>()?;
        data.lock().ok()?.last_acked.as_ref().map(|ack| ack.serial)
    });
    let Some(answered) = answered else {
        return;
    };
    for waiting in &mut change.waiting {
        if waiting.as_ref().is_some_and(|(waiting, serial)| {
            waiting == surface && answered.is_no_older_than(serial)
        }) {
            *waiting = None;
            if let Some(client) = surface.client() {
                let barrier = Barrier::new(false);
                add_blocker(surface, barrier.clone());
                change.held.push((client, barrier));
            }
        }
    }
    if change.waiting.iter().all(Option::is_none) {
        let [id, _] = change.join.members();
        // Not from inside the commit itself.
        session.join_changes.handle.insert_idle(move |session| {
            let ready = session.join_changes.changes.iter().any(|change| {
                change.join.contains(id) && change.waiting.iter().all(Option::is_none)
            });
            if ready && let Some(change) = session.join_changes.take(id) {
                finish(session, change);
            }
        });
    }
}

/// Show both windows where the change puts them, in one go.
fn finish<D: SessionDriver>(session: &mut Session<D>, change: Change) {
    let now = crate::frame_clock::monotonic_now();
    let joined = session.joins.of(change.join.members()[0]);
    // Moves do not wait, so the change may have been moved since.
    let current = joined.filter(|join| join.members() == change.join.members());
    if current.is_some() {
        for id in change.join.members() {
            let (Some(record), Some(frame)) =
                (session.windows.record(id).cloned(), change.join.frame(id))
            else {
                continue;
            };
            let target = client_rect(session, &record, frame);
            let from = match change.motion {
                Motion::Arrive(arrival) if arrival.window == id => Some(arrival.from),
                Motion::Glide if record.shown() => on_screen(session, &record, now),
                _ => None,
            };
            keep_maximized(session, &record, target);
            relocate(session, id, target.loc);
            if let Some(from) = from {
                let motion = crate::animation::motion(
                    session.settings.join.duration_ms,
                    session.settings.animations.enabled,
                );
                session
                    .window_animations
                    .land(record.surface.clone(), now, from, motion);
            }
        }
    }
    release(session, change.held);
    if let Some(join) = current
        && join != change.join
    {
        place(session, join, Motion::None);
    }
    session.request_redraw();
}

/// Where a window's contents are on its monitor now.
fn on_screen<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    now: Duration,
) -> Option<LocalRect> {
    let output = super::travel::output_named(session, &record.output)?;
    super::travel::visual_on(session, record, &output, now).map(|visual| visual.animated_rect)
}

/// A change to a maximized pair also changes how it goes back.
fn keep_maximized<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    target: Rectangle<i32, Logical>,
) {
    if let Some(frame) = floating(session, record.id).and_then(|floating| floating.frame(record.id))
    {
        let restore = client_rect(session, record, frame);
        session.maximize.set_rects(&record.surface, target, restore);
    }
}

/// A maximized pair as it will be once it is restored.
fn floating<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Option<Join> {
    let join = session.joins.of(id)?;
    let floating = session.joins.floating(id)?;
    Some(join.within_about(floating, limits(session, &join)))
}

/// Maximize a pair as a whole into `area`, or restore it.
pub(super) fn toggle_maximized<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    output: &smithay::output::Output,
    area: Rectangle<i32, Logical>,
) -> bool {
    let Some(join) = session.joins.of(record.id) else {
        return false;
    };
    let entering = !session.maximize.contains(&record.surface);
    // The one in use goes last, so it ends up in front.
    let mut members = join
        .members()
        .into_iter()
        .filter_map(|id| session.windows.record(id).cloned())
        .collect::<Vec<_>>();
    members.sort_by_key(|member| member.id == record.id);
    let [other, own] = &members[..] else {
        return false;
    };
    if session.fullscreen.is_fullscreen_or_pending(&other.surface) {
        return false;
    }
    drop_change(session, record.id);
    let next = if entering {
        let area = Frame {
            x: area.loc.x,
            y: area.loc.y,
            w: area.size.w,
            h: area.size.h,
        };
        let Ok(next) = join.within(area, limits(session, &join)) else {
            session.show_message("These windows can't fill the monitor together");
            return false;
        };
        for member in [own, other] {
            super::settle_window_movement(session, &member.window);
        }
        session.joins.set_floating(record.id, Some(join.outer()));
        next
    } else {
        let Some(next) = floating(session, record.id) else {
            return false;
        };
        next
    };
    session.joins.set(next);
    let mut changed = false;
    for (member, partner) in [(other, own), (own, other)] {
        if session.maximize.contains(&member.surface) == entering {
            continue;
        }
        let Some(frame) = next.frame(member.id) else {
            continue;
        };
        changed |= super::toggle_one(
            session,
            member.clone(),
            output,
            rectangle(frame),
            Some(&partner.surface),
        );
    }
    if !entering {
        session.joins.set_floating(record.id, None);
    }
    changed
}

/// One of a pair is no longer maximized, so neither is the other.
pub(super) fn leave_maximized<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let partner = session
        .windows
        .id_for_surface(surface)
        .and_then(|id| session.joins.partner(id))
        .and_then(|partner| session.windows.record(partner))
        .map(|partner| partner.surface.clone());
    if let Some(restore) = partner.and_then(|partner| session.maximize.take_restore(&partner)) {
        session.render.fullscreen_textures.remove(&restore.surface);
        super::configure_field_geometry(session, &restore);
    }
    left_maximized(session, surface);
}

/// A pair's windows have been put back where they were before maximizing.
pub(super) fn left_maximized<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let Some(id) = session.windows.id_for_surface(surface) else {
        return;
    };
    if let Some(join) = floating(session, id) {
        drop_change(session, id);
        session.joins.set(join);
        session.joins.set_floating(id, None);
        session.windows.sync_from_space(&session.wayland.space);
    }
}

/// Forget a change that something else replaces.
fn drop_change<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    if let Some(change) = session.join_changes.take(id) {
        release(session, change.held);
    }
}

/// Put every join back around its windows after something else moved them.
pub(super) fn follow<D: SessionDriver>(session: &mut Session<D>) {
    for id in session.joins.first_members() {
        let (Some(join), Some(record)) = (session.joins.of(id), session.windows.record(id)) else {
            continue;
        };
        let rest = super::travel::frame_at_rest(session, record).loc;
        match session.joins.floating(id) {
            Some(floating) => {
                let floating = Frame {
                    x: rest.x,
                    y: rest.y,
                    ..floating
                };
                session.joins.set_floating(id, Some(floating));
            }
            None => session.joins.set(join.moved_to(rest.x, rest.y)),
        }
    }
}

/// Whether a join can be laid out differently right now. While one of its
/// windows is fullscreen, or changes to or from maximized, it cannot.
fn at_ease<D: SessionDriver>(session: &Session<D>, join: &Join) -> bool {
    join.members().into_iter().all(|id| {
        session.windows.record(id).is_some_and(|record| {
            record.carried.is_none()
                && !session.fullscreen.is_fullscreen_or_pending(&record.surface)
                && !session.maximize.is_changing(&record.surface)
                && !super::window_user_pinned(session, id)
        })
    })
}

/// [`divider_handle`] and the space there, for a pair the user can change.
pub(crate) fn divider<D: SessionDriver>(
    session: &Session<D>,
    surface: &WlSurface,
) -> Option<(crate::input::grab::ResizeHandle, i32)> {
    let id = session.windows.id_for_surface(surface)?;
    let join = session.joins.of(id).filter(|join| at_ease(session, join))?;
    Some((divider_handle(session, id)?, join.gap()))
}

/// The mouse moved, perhaps onto or off a divider.
pub(super) fn hover<D: SessionDriver>(session: &mut Session<D>) {
    let hovered = hovered(session);
    if session.shell.join.hovered != hovered {
        session.shell.join.hovered = hovered;
        session.request_redraw();
    }
}

fn hovered<D: SessionDriver>(session: &Session<D>) -> Option<WindowId> {
    // Most of the time there is nothing to look for.
    if session.joins.is_empty() {
        return None;
    }
    let (window, handle) = match session.interactions.grab() {
        crate::input::grab::Grab::ResizeWindow(state) => (state.window.clone(), state.handle),
        crate::input::grab::Grab::None => {
            let route = super::pointer::route_client(session)?;
            let crate::input::pointer::PointerTarget::Decoration {
                window,
                hit: crate::titlebar::Hit::Resize(handle),
            } = route.target
            else {
                return None;
            };
            (window, handle)
        }
        _ => return None,
    };
    let surface = window.wl_surface()?;
    let id = session.windows.id_for_surface(&surface)?;
    (divider_handle(session, id)? == handle).then_some(id)
}

/// Where the handle of the hovered divider is on a monitor.
fn handle_on<D: SessionDriver>(
    session: &Session<D>,
    output: &smithay::output::Output,
    now: Duration,
) -> Option<LocalRect> {
    let id = session.shell.join.hovered?;
    let join = session.joins.of(id)?;
    let [first, second] = join.members().map(|id| {
        let record = session
            .windows
            .record(id)
            .filter(|record| record.shown() && record.output == output.name())?;
        super::travel::seen_rect(session, record, output, now)
    });
    let (first, second) = (first?, second?);
    let config = &session.settings.join;
    let middle = |near: i32, far: i32, length: i32| (near + far - length) / 2;
    let whole = first.merge(second);
    let (size, loc) = match join.axis() {
        Axis::Horizontal => {
            let size = (
                config.handle_width,
                config.handle_length.min(whole.size.h / 2),
            );
            let x = middle(first.loc.x + first.size.w, second.loc.x, size.0);
            let y = middle(whole.loc.y, whole.loc.y + whole.size.h, size.1);
            (size, (x, y))
        }
        Axis::Vertical => {
            let size = (
                config.handle_length.min(whole.size.w / 2),
                config.handle_width,
            );
            let x = middle(whole.loc.x, whole.loc.x + whole.size.w, size.0);
            let y = middle(first.loc.y + first.size.h, second.loc.y, size.1);
            (size, (x, y))
        }
    };
    (size.0 > 0 && size.1 > 0).then(|| Rectangle::new(loc.into(), size.into()))
}

/// Work out what the next frame of a monitor shows of joining.
pub(super) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &smithay::output::Output,
    now: Duration,
) {
    session.shell.join.handle = handle_on(session, output, now);
    choose::refresh(session, output, now);
}

/// The edge a joined window shares with its partner.
pub(super) fn divider_handle<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
) -> Option<crate::input::grab::ResizeHandle> {
    use crate::input::grab::ResizeHandle;
    Some(match session.joins.of(id)?.partner_side(id)? {
        Side::Left => ResizeHandle::Left,
        Side::Right => ResizeHandle::Right,
        Side::Up => ResizeHandle::Top,
        Side::Down => ResizeHandle::Bottom,
    })
}

fn release<D: SessionDriver>(session: &mut Session<D>, held: Vec<(Client, Barrier)>) {
    for (_, barrier) in &held {
        barrier.signal();
    }
    let display = session.wayland.display_handle.clone();
    for (client, _) in held {
        session
            .client_compositor_state(&client)
            .blocker_cleared(session, &display);
    }
}

fn relocate<D: SessionDriver>(session: &mut Session<D>, id: WindowId, to: Point<i32, Logical>) {
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    if record.shown() {
        session.wayland.space.relocate_element(&record.window, to);
        session.windows.sync_from_space(&session.wayland.space);
    } else {
        session.windows.place_offstage(id, &record.output, to);
    }
}

/// Space between two joined windows.
pub(super) fn gap<D: SessionDriver>(session: &Session<D>) -> i32 {
    session
        .settings
        .join
        .gap
        .unwrap_or(session.settings.field.gap.round() as i32)
}

/// The partner goes along when a joined window moves.
pub(super) fn moved<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    delta: Point<i32, Logical>,
) {
    let Some(join) = session.joins.of(id) else {
        return;
    };
    let shift = |join: Join| {
        let outer = join.outer();
        join.moved_to(outer.x + delta.x, outer.y + delta.y)
    };
    session.joins.set(shift(join));
    for change in &mut session.join_changes.changes {
        if change.join.contains(id) {
            change.join = shift(change.join);
        }
    }
    let Some(partner) = join
        .partner(id)
        .and_then(|partner| session.windows.record(partner))
        .cloned()
    else {
        return;
    };
    if session
        .fullscreen
        .is_fullscreen_or_pending(&partner.surface)
    {
        session
            .fullscreen
            .translate_restore(&partner.surface, delta);
        return;
    }
    relocate(session, partner.id, partner.geometry.loc + delta);
    if crate::xwayland::is_x11(&partner.window) {
        let target = Rectangle::new(partner.geometry.loc + delta, partner.geometry.size);
        crate::xwayland::configure_window(session, &partner.window, target);
    }
}

/// The join of the focused window on a monitor.
fn focused<D: SessionDriver>(session: &Session<D>, output: &str) -> Option<Join> {
    let record = super::focused_window_record(session, Some(output))?;
    session.joins.of(record.id)
}

/// Which side of the focused window its partner is on.
pub(super) fn partner_side<D: SessionDriver>(
    session: &Session<D>,
    output: &str,
) -> Option<halley_config::Direction> {
    let record = super::focused_window_record(session, Some(output))?;
    Some(
        match session.joins.of(record.id)?.partner_side(record.id)? {
            Side::Left => halley_config::Direction::Left,
            Side::Right => halley_config::Direction::Right,
            Side::Up => halley_config::Direction::Up,
            Side::Down => halley_config::Direction::Down,
        },
    )
}

/// Resize a join by a drag on one of its windows, which on its own would now
/// be `size`.
pub(super) fn resize<D: SessionDriver>(
    session: &mut Session<D>,
    drag: &crate::input::grab::ResizeState,
    start: Join,
    size: Size<i32, Logical>,
) {
    let Some(id) = drag
        .window
        .wl_surface()
        .and_then(|surface| session.windows.id_for_surface(&surface))
    else {
        return;
    };
    // Its partner may have closed since the drag began.
    if session.joins.of(id).map(|join| join.members()) != Some(start.members())
        || !at_ease(session, &start)
    {
        return;
    }
    let edges = Edges {
        left: drag.handle.moves_left(),
        right: drag.handle.moves_right(),
        top: drag.handle.moves_top(),
        bottom: drag.handle.moves_bottom(),
    };
    let grown = size - drag.start_rect.size;
    let travel = (
        if edges.left { -grown.w } else { grown.w },
        if edges.top { -grown.h } else { grown.h },
    );
    let limits = limits(session, &start);
    place(
        session,
        start.resized(id, edges, travel, limits),
        Motion::None,
    );
}

/// Resize a join from the keyboard. Along it the divider moves, and across it
/// the lower or right edge.
pub(super) fn resize_by_step<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    direction: halley_config::Direction,
) -> bool {
    use halley_config::Direction::{Down, Left, Right, Up};
    let Some(join) = session.joins.of(id).filter(|join| at_ease(session, join)) else {
        return false;
    };
    let step = session.settings.field.resize_step;
    let (axis, travel) = match direction {
        Left => (Axis::Horizontal, -step),
        Right => (Axis::Horizontal, step),
        Up => (Axis::Vertical, -step),
        Down => (Axis::Vertical, step),
    };
    let limits = limits(session, &join);
    let next = if axis == join.axis() {
        join.with_divider_moved(travel, limits)
    } else if session.joins.floating(id).is_some() {
        // It already fills the monitor that way.
        return false;
    } else {
        let edges = Edges {
            right: axis == Axis::Horizontal,
            bottom: axis == Axis::Vertical,
            ..Edges::default()
        };
        join.resized(id, edges, (travel, travel), limits)
    };
    if next == join {
        return false;
    }
    place(session, next, Motion::None);
    true
}

/// A change to how the focused join is laid out.
#[derive(Clone, Copy)]
pub(super) enum Layout {
    Swap,
    Rotate,
    Equalize,
}

pub(super) fn arrange<D: SessionDriver>(session: &mut Session<D>, output: &str, layout: Layout) {
    let Some(join) = focused(session, output).filter(|join| at_ease(session, join)) else {
        return;
    };
    let limits = limits(session, &join);
    let next = match layout {
        Layout::Swap => Ok(join.swapped()),
        Layout::Rotate => join.turned(limits),
        Layout::Equalize => join.equalized(limits),
    };
    match next {
        Ok(next) => place(session, next, Motion::Glide),
        Err(_) => session.show_message("These windows can't fit that way"),
    }
}

/// Move and zoom a monitor's view to show the whole join.
pub(super) fn fit_view<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let Some(join) = focused(session, output) else {
        return;
    };
    if session.settings.zoom.enabled {
        let bounds = super::zoom_fit::Bounds::around(rectangle(join.outer()));
        super::zoom_fit::show(session, output, bounds);
    }
}

/// Let a window go from its join. Both stay where they are, at their own sizes
/// again if the user wants that.
pub(super) fn part<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    let floating = floating(session, id);
    let change = session.join_changes.take(id);
    let Some((join, before)) = session.joins.remove(id) else {
        return;
    };
    if let Some(change) = change {
        release(session, change.held);
    }
    let restore = session.settings.join.restore_size;
    for (member, size) in before {
        let Some(record) = session.windows.record(member).cloned() else {
            continue;
        };
        session.wayland.managed_windows.part(&record.surface);
        let frame = floating.unwrap_or(join).frame(member);
        let Some(mut rest) = frame.map(|frame| client_rect(session, &record, frame)) else {
            continue;
        };
        if restore {
            rest.size = size;
        }
        if session.maximize.contains(&record.surface) {
            fill_monitor(session, &record, rest);
        } else if !session.fullscreen.is_fullscreen_or_pending(&record.surface) {
            set_size(session, &record, rest);
        }
    }
    session.request_redraw();
}

fn set_size<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    target: Rectangle<i32, Logical>,
) {
    if let Some(toplevel) = record.window.toplevel() {
        toplevel.with_pending_state(|state| state.size = Some(target.size));
        toplevel.send_pending_configure();
    } else {
        crate::xwayland::configure_window(session, &record.window, target);
    }
}

/// The other window of a maximized pair closed, so this one gets the monitor to
/// itself. `rest` is where it goes once it is restored.
fn fill_monitor<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    rest: Rectangle<i32, Logical>,
) {
    let Some(output) = super::travel::output_named(session, &record.output) else {
        return;
    };
    let Some(area) = super::maximized_area(session, &output) else {
        return;
    };
    let now = crate::frame_clock::monotonic_now();
    let target = crate::titlebar::client_rect_for_outer(
        &record.window,
        area,
        &session.settings.decorations,
        &session.settings.font,
    );
    let from = on_screen(session, record, now);
    session.maximize.set_rects(&record.surface, target, rest);
    relocate(session, record.id, target.loc);
    set_size(session, record, target);
    if let Some(from) = from {
        let motion = crate::animation::motion(
            session.settings.join.duration_ms,
            session.settings.animations.enabled,
        );
        session
            .window_animations
            .land(record.surface.clone(), now, from, motion);
    }
}
