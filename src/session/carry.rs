//! Carrying windows: picking them up into the drawer, travelling, and putting
//! them down again. The drawer goes with the user from monitor to monitor.
//!
//! A carried window is parked, like one on a workspace that is not showing,
//! and its record says where it came from. Only the user picks windows up;
//! nothing an app asks for gets here. `shell::carry` holds what the drawer
//! looks like.

use std::collections::{BTreeMap, HashMap};
use std::time::Duration;

use halley_config::Direction;
use halley_core::field::{Vec2, WindowId};
use smithay::desktop::layer_map_for_output;
use smithay::output::Output;
use smithay::utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER};
use smithay::wayland::shell::wlr_layer::Layer;

use super::travel::{
    self, LocalRect, allowed, body, family, frame_corner, header, make_room, members, origin_of,
    output_named, settle, unit_of,
};
use super::{Session, SessionDriver, parking, workspaces};
use crate::animation::motion;
use crate::shell::carry::{Arrangement, Call, Called, Dragged, Hit, Place, Unit};
use crate::window::records::WindowRecord;

fn carry_motion<D: SessionDriver>(session: &Session<D>) -> halley_config::AnimationMotion {
    motion(
        session.settings.carry.motion,
        session.settings.animations.enabled,
    )
}

/// What the user carries, in the order it was picked up.
fn units<D: SessionDriver>(session: &Session<D>) -> Vec<Unit> {
    let mut units = BTreeMap::<u64, (Option<&WindowRecord>, bool)>::new();
    for record in session.windows.records() {
        let Some(carried) = record.carried.as_ref().filter(|_| record.attached) else {
            continue;
        };
        let unit = units.entry(carried.order).or_default();
        unit.1 |= record.urgent;
        if carried.unit == record.id {
            unit.0 = Some(record);
        }
    }
    units
        .into_values()
        .filter_map(|(record, urgent)| {
            let record = record?;
            Some(Unit {
                id: record.id,
                size: body(
                    session,
                    record,
                    Rectangle::from_size(record.window.geometry().size),
                )
                .size,
                urgent,
            })
        })
        .collect()
}

/// A dialog can outlive the window it was carried with. It carries on alone.
fn adopt_orphans<D: SessionDriver>(session: &mut Session<D>) {
    let mut heirs = HashMap::<WindowId, WindowId>::new();
    for record in session.windows.records().filter(|record| record.attached) {
        let Some(carried) = &record.carried else {
            continue;
        };
        let led = session.windows.record(carried.unit).is_some_and(|unit| {
            unit.attached
                && unit
                    .carried
                    .as_ref()
                    .is_some_and(|carried| carried.unit == unit.id)
        });
        if !led {
            let heir = heirs.entry(carried.unit).or_insert(record.id);
            if record.id.as_u64() < heir.as_u64() {
                *heir = record.id;
            }
        }
    }
    if heirs.is_empty() {
        return;
    }
    for record in session.windows.records_mut() {
        if let Some(carried) = record.carried.as_mut()
            && let Some(heir) = heirs.get(&carried.unit)
        {
            carried.unit = *heir;
        }
    }
}

/// Take the drawer to the monitor in use. It waits for a drag to end.
fn follow<D: SessionDriver>(session: &mut Session<D>) {
    if session.interactions.has_grab() {
        return;
    }
    let Some(output) = crate::wayland::focus::selected_output(&session.wayland).map(Output::name)
    else {
        return;
    };
    if session.shell.carry.follow(&output) {
        session.request_redraw();
    }
}

/// Close the drawer for a window that goes fullscreen on the monitor it is on.
fn close_for_fullscreen<D: SessionDriver>(session: &mut Session<D>) {
    let Some(output) = crate::wayland::focus::selected_output(&session.wayland).map(Output::name)
    else {
        return;
    };
    let windows = session
        .fullscreen
        .fullscreen_windows(&output)
        .filter_map(|(surface, seen)| Some((session.windows.id_for_surface(surface)?, seen)))
        .collect::<Vec<_>>();
    if session.shell.carry.close_for_fullscreen(&windows) {
        session.request_redraw();
    }
}

/// Lay the drawer out on a monitor for the next frame. Returns whether it is still
/// moving.
pub(super) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    adopt_orphans(session);
    follow(session);
    close_for_fullscreen(session);
    let name = output.name();
    let units = units(session);
    if units.is_empty() {
        // The next thing picked up starts afresh.
        session.shell.carry.set_open(true);
    }
    if units.is_empty() && session.shell.carry.strip(&name).is_none() {
        return false;
    }
    let Some(screen) = session.wayland.space.output_geometry(output) else {
        return false;
    };
    let fullscreen = session.fullscreen.presents_immersive_on_output(output);
    let screen_rect = Rectangle::from_size(screen.size.to_physical(1));
    let place = Place {
        side: session.settings.carry.side_on(&name),
        usable: if fullscreen {
            screen_rect
        } else {
            layer_map_for_output(output)
                .non_exclusive_zone()
                .to_physical(1)
        },
        screen: screen_rect.size,
    };
    let pointer = pointer_on(session, output);
    let carried = |id: &WindowId| units.iter().any(|unit| unit.id == *id);
    if let Some(gone) = session.shell.carry.selected_on(&name)
        && !carried(&gone)
    {
        // One that closed is still in the strip, so the next is known.
        let strip = session.shell.carry.strip(&name);
        let next = strip.and_then(|strip| strip.beside(gone)).filter(carried);
        session.shell.carry.selecting = next.map(|next| (name.clone(), next));
    }
    let selected = session.shell.carry.selected_on(&name);
    let choosing = session.shell.browse.output() == Some(name.as_str());
    let selected = selected.or_else(|| {
        let browsed = session.shell.browse.selected().filter(|_| choosing);
        browsed.filter(|id| units.iter().any(|unit| unit.id == *id))
    });
    let here = session.shell.carry.is_on(&name);
    let open = session.shell.carry.is_open();
    let strip = session.shell.carry.strip_mut(&name);
    strip.arrange(Arrangement {
        here,
        open,
        units: &units,
        place,
        fullscreen,
        choosing,
        pointer,
        selected,
        config: &session.settings.carry,
        animate: session.settings.animations.enabled,
        now,
    });
    let (shown, animating) = (strip.shown(), strip.animating(now));
    if !shown && session.shell.carry.selected_on(&name).is_some() {
        session.shell.carry.selecting = None;
    }
    animating
}

/// The mouse in a monitor's own pixels, while the drawer may use it.
fn pointer_on<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<Point<f64, Physical>> {
    usable_point(session, output, session.pointer.position().into())
}

/// A place on screen in a monitor's own pixels, if the drawer may use input
/// there.
pub(super) fn usable_point<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    position: Point<f64, Logical>,
) -> Option<Point<f64, Physical>> {
    if !allowed(session) || session.shell.choosing_window() || session.popup_grab.is_some() {
        return None;
    }
    let geometry = session.wayland.space.output_geometry(output)?;
    if !geometry.to_f64().contains(position) {
        return None;
    }
    let local = position - geometry.loc.to_f64();
    // Panels, launchers and notifications are in front of the drawer. A
    // fullscreen window hides the panels.
    let panels = !session.fullscreen.covers_top(
        session.wayland.focused_window.as_ref(),
        output,
        crate::frame_clock::monotonic_now(),
    );
    let map = layer_map_for_output(output);
    let covered = [(Layer::Overlay, true), (Layer::Top, panels)]
        .into_iter()
        .filter(|(_, drawn)| *drawn)
        .any(|(kind, _)| {
            map.layers_on(kind).any(|layer| {
                map.layer_geometry(layer).is_some_and(|geometry| {
                    layer
                        .surface_under(
                            local - geometry.loc.to_f64(),
                            smithay::desktop::WindowSurfaceType::ALL,
                        )
                        .is_some()
                })
            })
        });
    (!covered).then(|| local.to_physical(1.0))
}

fn output_at_pointer<D: SessionDriver>(session: &Session<D>) -> Option<Output> {
    session
        .wayland
        .space
        .output_under(session.pointer.position())
        .next()
        .cloned()
}

/// What of the drawer is under the mouse.
pub(super) fn hit<D: SessionDriver>(session: &Session<D>) -> Option<(Output, Hit)> {
    hit_at(session, session.pointer.position().into())
}

fn hit_at<D: SessionDriver>(
    session: &Session<D>,
    position: Point<f64, Logical>,
) -> Option<(Output, Hit)> {
    let output = session
        .wayland
        .space
        .output_under(position)
        .next()
        .cloned()?;
    let strip = session.shell.carry.strip(&output.name())?;
    let point = usable_point(session, &output, position)?;
    strip
        .hit(
            point,
            &session.settings.carry,
            crate::frame_clock::monotonic_now(),
        )
        .map(|hit| (output, hit))
}

/// A finger on the drawer does what a click does. Returns whether it was on it.
pub(super) fn tap<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
) -> bool {
    let Some((output, hit)) = hit_at(session, position) else {
        return false;
    };
    let shown = is_shown(session, &output.name());
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    click(
        session,
        &output.name(),
        hit,
        crate::input::buttons::BTN_LEFT,
        shown,
    );
    true
}

/// Pick up the focused window of a monitor.
pub(super) fn pick_up_focused<D: SessionDriver>(session: &mut Session<D>, output: Option<&str>) {
    if let Some(record) = super::focused_window_record(session, output) {
        pick_up(session, record.id);
    }
}

pub(super) fn is_empty<D: SessionDriver>(session: &Session<D>) -> bool {
    units(session).is_empty()
}

pub(super) fn is_full<D: SessionDriver>(session: &Session<D>) -> bool {
    units(session).len() >= session.settings.carry.max_windows as usize
}

/// Pick up a window, with its dialogs. A full drawer refuses.
pub(super) fn pick_up<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    if !allowed(session) {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    if !session.windows.record(id).is_some_and(WindowRecord::shown) {
        return false;
    }
    let Some(unit) = travel::unit_at_origin(session, id) else {
        return false;
    };
    if is_full(session) {
        let now = crate::frame_clock::monotonic_now();
        session.shell.carry.shake(now);
        session.request_redraw();
        return false;
    }
    lift(session, unit, true);
    true
}

/// Take a unit off the Field and into the drawer.
fn lift<D: SessionDriver>(session: &mut Session<D>, unit: travel::Unit, fresh: bool) {
    let root = unit.root;
    let from = travel::take_up(session, unit, fresh);
    let output = session
        .windows
        .record(root)
        .map(|record| record.output.clone());
    if let Some((from, output)) = from.zip(output) {
        session.shell.carry.strip_mut(&output).arrive(root, from);
    }
    settle(session);
}

/// Put a carried unit down. It grows into place from its thumbnail.
fn put_down<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    output: &Output,
    outer: Point<i32, Logical>,
) -> Option<WindowRecord> {
    let from = take_thumbnail(session, unit, output);
    let motion = carry_motion(session);
    travel::put_down(session, unit, output, outer, from, motion)
}

/// Take a unit's thumbnail out of the drawer, which may be on another monitor
/// than `output`. Returns where it was, in `output`'s pixels.
pub(super) fn take_thumbnail<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    output: &Output,
) -> Option<LocalRect> {
    let now = crate::frame_clock::monotonic_now();
    let (from, mut rect) = session.shell.carry.take(unit, &output.name(), now)?;
    let from = output_named(session, &from)?;
    let shift = origin_of(session, &from) - origin_of(session, output);
    rect.loc += shift.to_physical(1);
    Some(rect)
}

/// Send a carried window back to where it was picked up.
fn send_back<D: SessionDriver>(session: &mut Session<D>, unit: WindowId) {
    if !allowed(session) {
        return;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let Some((output, showing)) = travel::way_back(session, unit) else {
        return;
    };
    let motion = carry_motion(session);
    let from = if showing {
        take_thumbnail(session, unit, &output)
    } else {
        // Out of sight: it only leaves the drawer.
        let now = crate::frame_clock::monotonic_now();
        session.shell.carry.dismiss(unit, motion, now);
        None
    };
    travel::go_back(session, unit, from, motion);
}

/// Put a carried window down in the middle of what a monitor shows, and use
/// it.
fn drop_in_view<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    output: &Output,
) -> bool {
    if !allowed(session) {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    workspaces::dismiss_popup(session);
    make_room(session, output, unit);
    let (Some(view), Some(record)) = (
        travel::landing_view(session, output),
        session.windows.record(unit),
    ) else {
        return false;
    };
    let size = travel::floating_size(session, record);
    let taken = travel::frames_to_join(session, output)
        .into_iter()
        .map(|(_, frame)| frame)
        .collect::<Vec<_>>();
    let gap = session.settings.carry.scatter_gap;
    let spot = travel::middle(session, record, size, view, &taken, gap);
    let Some(root) = put_down(session, unit, output, spot) else {
        return false;
    };
    travel::arrive(session, output, unit);
    crate::wayland::focus::select_output(&mut session.wayland, output);
    super::focus_window(session, &root.window, SERIAL_COUNTER.next_serial());
    settle(session);
    true
}

/// Put the window picked up last down on a monitor, opening the drawer first.
pub(super) fn drop_last<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    leave(session, output, Called::Last);
}

/// Put everything down on a monitor, opening the drawer first.
pub(super) fn scatter<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    leave(session, output, Called::All);
}

fn drop_last_now<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let Some(output) = output_named(session, output) else {
        return;
    };
    if let Some(unit) = units(session).last() {
        drop_in_view(session, unit.id, &output);
    }
}

/// Put everything down on a monitor, spread out from the middle.
fn scatter_now<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let Some(output) = output_named(session, output) else {
        return;
    };
    let units = units(session);
    let Some(last) = units.last().map(|unit| unit.id) else {
        return;
    };
    if !allowed(session) {
        return;
    }
    session.windows.sync_from_space(&session.wayland.space);
    workspaces::dismiss_popup(session);
    make_room(session, &output, last);
    let Some(view) = travel::landing_view(session, &output) else {
        return;
    };
    let sizes = units
        .iter()
        .filter_map(|unit| {
            let record = session.windows.record(unit.id)?;
            Some((
                travel::floating_size(session, record),
                header(session, record),
            ))
        })
        .collect::<Vec<_>>();
    let gap = session.settings.carry.scatter_gap;
    let places = crate::shell::carry::layout::scatter(&sizes, view, gap);
    session.shell.carry.selecting = None;
    let mut top = None;
    for (unit, place) in units.iter().zip(places) {
        top = put_down(session, unit.id, &output, place).or(top);
        travel::arrive(session, &output, unit.id);
    }
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    if let Some(top) = top {
        super::focus_window(session, &top.window, SERIAL_COUNTER.next_serial());
    }
    settle(session);
}

/// Put a carried window down on the monitor in use, because the user chose it
/// somewhere else, such as in a taskbar. Returns whether it was carried.
pub(super) fn drop_chosen<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let Some(unit) = unit_of(session, id) else {
        return false;
    };
    let Some(output) = crate::wayland::focus::selected_output(&session.wayland).cloned() else {
        return false;
    };
    drop_in_view(session, unit, &output)
}

/// The user launched an app whose window is being carried. Show them where it
/// was, then bring it out.
pub(super) fn call<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let Some(unit) = unit_of(session, id) else {
        return false;
    };
    let Some(name) = crate::wayland::focus::selected_output(&session.wayland).map(Output::name)
    else {
        return false;
    };
    leave(session, &name, Called::Unit(unit));
    true
}

/// Bring windows out of the drawer on a monitor. A hidden one opens for a moment
/// first, so that it shows where they come from. Asking again hurries it along.
fn leave<D: SessionDriver>(session: &mut Session<D>, drawer: &str, what: Called) {
    if !allowed(session) || is_empty(session) {
        return;
    }
    // Nothing opens over a fullscreen window by itself, so there is no wait.
    if output_named(session, drawer)
        .is_some_and(|output| session.fullscreen.presents_immersive_on_output(&output))
    {
        bring_out(session, drawer, what);
        return;
    }
    let now = crate::frame_clock::monotonic_now();
    let config = &session.settings.carry;
    let opening = crate::animation::MotionTimeline::new(config.open_motion, now).duration();
    let pause = Duration::from_millis(u64::from(config.launch_pause_ms));
    let linger = Duration::from_millis(u64::from(config.linger_ms));
    let carry = &mut session.shell.carry;
    let mut waiting = false;
    let mut last = now;
    for call in carry.calls.iter_mut().filter(|call| call.drawer == drawer) {
        // Those already asked for go now, one shortly after the other.
        call.at = call.at.min(if waiting { last + opening / 2 } else { now });
        last = last.max(call.at);
        waiting = true;
    }
    let shown = carry.strip(drawer).is_some_and(|strip| strip.shown());
    let at = if waiting {
        last + opening / 2
    } else if shown {
        if carry.lingering() {
            carry.linger(now + linger);
        }
        bring_out(session, drawer, what);
        return;
    } else {
        // Seen a moment ago, it needs no second look.
        let seen = carry
            .strip(drawer)
            .is_some_and(|strip| strip.sliding_out(now));
        carry.set_open(true);
        let at = now + if seen { opening / 2 } else { opening + pause };
        carry.linger(at + linger);
        at
    };
    if carry.lingering() {
        carry.linger(at + linger);
    }
    carry.calls.push(Call {
        what,
        drawer: drawer.to_string(),
        at,
    });
    session.request_redraw();
}

fn bring_out<D: SessionDriver>(session: &mut Session<D>, drawer: &str, what: Called) {
    match what {
        Called::Last => drop_last_now(session, drawer),
        Called::All => scatter_now(session, drawer),
        Called::Unit(unit) => {
            let output = crate::wayland::focus::selected_output(&session.wayland).cloned();
            if let Some(output) = output
                && unit_of(session, unit).is_some()
            {
                drop_in_view(session, unit, &output);
            }
        }
    }
}

/// Work due without any input: windows leaving a drawer that has opened, and
/// the handle going out again.
pub(super) fn tick<D: SessionDriver>(session: &mut Session<D>, now: Duration) {
    follow(session);
    if session.shell.carry.calls.iter().any(|call| call.at <= now) {
        let (due, waiting) = std::mem::take(&mut session.shell.carry.calls)
            .into_iter()
            .partition::<Vec<_>, _>(|call| call.at <= now);
        session.shell.carry.calls = waiting;
        for call in due {
            bring_out(session, &call.drawer, call.what);
        }
        session.request_redraw();
    }
    // Not from under the mouse.
    if session.shell.carry.lingered(now)
        && session.shell.carry.dragged.is_none()
        && hit(session).is_none_or(|(output, _)| !session.shell.carry.is_on(&output.name()))
    {
        session.shell.carry.set_open(false);
        session.request_redraw();
    }
    if session
        .shell
        .carry
        .attention_ended(&session.settings.carry, now)
    {
        session.request_redraw();
    }
}

/// Keep a new window with the carried one it is a dialog of. Also keeps a
/// carried window that unmapped and came back, like a player closed to the
/// tray, in the drawer. Returns whether it did.
pub(super) fn keep_new_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    first_map: bool,
) -> bool {
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    let (carried, output, location) = if let Some(carried) = record.carried.clone() {
        if first_map {
            return false;
        }
        (carried, record.output.clone(), record.geometry.loc)
    } else {
        let Some(parent) = carried_parent(session, &record.window) else {
            return false;
        };
        let Some(carried) = parent.carried.clone() else {
            return false;
        };
        let place = parent.geometry;
        let size = record.geometry.size;
        let location =
            place.loc + Point::from(((place.size.w - size.w) / 2, (place.size.h - size.h) / 2));
        (carried, parent.output.clone(), location)
    };
    let workspace = session.workspaces.showing(&output);
    session.windows.unpark(id);
    parking::park(session, id, workspace);
    if let Some(output) = output_named(session, &output) {
        crate::wayland::set_window_output(&record.window, &output);
    }
    session.windows.place_offstage(id, &output, location);
    if let Some(record) = session.windows.record_mut(id) {
        record.carried = Some(carried);
        record.urgent = true;
    }
    session.request_redraw();
    true
}

/// The carried window a new one is a dialog of.
pub(super) fn carried_parent<'a, D: SessionDriver>(
    session: &'a Session<D>,
    window: &smithay::desktop::Window,
) -> Option<&'a WindowRecord> {
    let parent = crate::window::stacking::parent_window_from(
        session.windows.records().map(|record| &record.window),
        window,
    )?;
    session
        .windows
        .records()
        .find(|record| record.window == parent && record.carried.is_some())
}

pub(super) fn is_shown<D: SessionDriver>(session: &Session<D>, output: &str) -> bool {
    session
        .shell
        .carry
        .strip(output)
        .is_some_and(crate::shell::carry::Strip::shown)
}

/// Hide the drawer, or show it. Hiding it counts as having seen it.
fn set_shown<D: SessionDriver>(session: &mut Session<D>, output: &str, shown: bool) {
    session.shell.carry.set_open(shown);
    if !shown {
        if session.shell.carry.selected_on(output).is_some() {
            session.shell.carry.selecting = None;
        }
        for record in session.windows.records_mut() {
            if record.carried.is_some() {
                record.urgent = false;
            }
        }
    }
    session.request_redraw();
}

/// Open the drawer and select in it with the keyboard, or hide it when that
/// is already so.
pub(super) fn toggle_drawer<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if session.shell.carry.selected_on(output).is_some() {
        set_shown(session, output, false);
        return;
    }
    let Some(last) = units(session).last().map(|unit| unit.id) else {
        return;
    };
    set_shown(session, output, true);
    session.shell.carry.selecting = Some((output.to_string(), last));
}

/// What the keyboard does while a thumbnail is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SelectKey {
    Move(Direction),
    Drop,
    Scatter,
    SendBack,
    Leave,
}

pub(super) fn select_key<D: SessionDriver>(session: &mut Session<D>, key: SelectKey) {
    let Some((name, id)) = session.shell.carry.selecting.clone() else {
        return;
    };
    match key {
        SelectKey::Move(direction) => {
            let next = session
                .shell
                .carry
                .strip(&name)
                .and_then(|strip| strip.neighbour(id, direction));
            if let Some(next) = next {
                session.shell.carry.selecting = Some((name, next));
            }
        }
        SelectKey::Drop => {
            session.shell.carry.selecting = None;
            if let Some(output) = output_named(session, &name) {
                drop_in_view(session, id, &output);
            }
        }
        SelectKey::Scatter => scatter(session, &name),
        SelectKey::SendBack => {
            let next = session
                .shell
                .carry
                .strip(&name)
                .and_then(|strip| strip.beside(id));
            send_back(session, id);
            session.shell.carry.selecting = next.map(|next| (name, next));
        }
        SelectKey::Leave => session.shell.carry.selecting = None,
    }
    session.request_redraw();
}

/// Ask the app of the thumbnail selected with the keyboard to close it. It stays
/// selected until the window is gone. Returns whether one was selected.
pub(super) fn close_selected<D: SessionDriver>(session: &mut Session<D>) -> bool {
    let Some((_, id)) = session.shell.carry.selecting else {
        return false;
    };
    // Even if it has just gone: the key was never meant for another window.
    super::closing::close(session, id);
    true
}

/// A click on the drawer. `was_shown` is whether it was open there before the
/// click, which brings it to its monitor.
pub(super) fn click<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    hit: Hit,
    button: u32,
    was_shown: bool,
) {
    match hit {
        Hit::Handle => {
            set_shown(session, output, !was_shown);
        }
        Hit::Thumbnail(id) | Hit::Close(id) if button == crate::input::buttons::BTN_RIGHT => {
            send_back(session, id);
        }
        Hit::Close(id) => {
            super::closing::close(session, id);
        }
        Hit::Thumbnail(id) => {
            if let Some(output) = output_named(session, output) {
                drop_in_view(session, id, &output);
            }
        }
    }
}

/// Pull the handle: inwards opens the drawer, towards the edge hides it.
pub(super) fn pull_handle<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    pull: Point<f64, Logical>,
) {
    let Some(strip) = session.shell.carry.strip(output) else {
        return;
    };
    let shown = crate::shell::carry::layout::inwards(strip.side(), pull);
    set_shown(session, output, shown);
}

/// Pull a window out of the drawer by the point where it was grabbed. It stays
/// under the mouse as it grows, and is an ordinary window being moved from then on.
pub(super) fn drag_out<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    drawer: &str,
    button: u32,
    grabbed: Point<f64, Logical>,
) {
    if !allowed(session) {
        return;
    }
    let now = crate::frame_clock::monotonic_now();
    let position = session.pointer.position();
    let Some(record) = session.windows.record(unit).cloned() else {
        return;
    };
    let Some((source, target)) = output_named(session, drawer).zip(output_at_pointer(session))
    else {
        return;
    };
    let strip = session.shell.carry.strip(drawer);
    let Some((thumbnail, slot)) =
        strip.and_then(|strip| strip.rect(unit, now).zip(strip.slot(unit)))
    else {
        return;
    };
    let stored = members(session, unit)
        .into_iter()
        .filter_map(|id| Some((id, session.windows.record(id)?.carried.clone()?)))
        .collect();
    make_room(session, &target, unit);
    let (Some(geometry), Some(camera)) = (
        session.wayland.space.output_geometry(&target),
        session.cameras.get(&target.name()),
    ) else {
        return;
    };
    // Hold the window where the thumbnail was held.
    let local = grabbed - origin_of(session, &source).to_f64();
    let along = |at: f64, start: i32, length: i32| {
        ((at - f64::from(start)) / f64::from(length.max(1))).clamp(0.0, 1.0)
    };
    // Where there are no tiles, one that was a tile is itself again from here on,
    // so that the user places what they will get.
    let place = (target.name(), session.workspaces.showing(&target.name()));
    let floating = (session.tilings.get(&place).is_none())
        .then(|| session.tilings.take_floating(unit))
        .flatten();
    let client = Rectangle::from_size(
        floating
            .as_ref()
            .map_or_else(|| record.window.geometry().size, |floating| floating.size),
    );
    let body = body(session, &record, client);
    let (size, border) = (body.size, body.loc - frame_corner(session, &record));
    let held = Vec2 {
        x: (f64::from(size.w) * along(local.x, thumbnail.loc.x, thumbnail.size.w)) as f32,
        y: (f64::from(size.h) * along(local.y, thumbnail.loc.y, thumbnail.size.h)) as f32,
    };
    let world = crate::input::grab::screen_to_world_on_output(position, camera, geometry);
    let outer = Point::from((
        (world.x - held.x).round() as i32 - border.x,
        (world.y - held.y).round() as i32 - border.y,
    ));
    let Some(root) = put_down(session, unit, &target, outer) else {
        return;
    };
    if floating.is_some()
        && let Some(at) = session.windows.record(unit).map(|it| it.geometry.loc)
    {
        super::resizing::at_once(session, unit, Rectangle::new(at, client.size));
    }
    crate::wayland::focus::select_output(&mut session.wayland, &target);
    super::focus_window(session, &root.window, SERIAL_COUNTER.next_serial());
    let Some(location) = session
        .windows
        .record(unit)
        .map(|record| record.geometry.loc)
    else {
        return;
    };
    session
        .interactions
        .begin_grab(crate::input::grab::Grab::MoveWindow {
            id: Some(unit),
            window: root.window,
            drag_size: None,
            button,
            client_owned: false,
            anchor: crate::input::grab::WindowGrabAnchor(Vec2 {
                x: location.x as f32 - world.x,
                y: location.y as f32 - world.y,
            }),
            edge_pan: None,
            last_world: world,
            last_update: now,
            velocity: Vec2 { x: 0.0, y: 0.0 },
        });
    session.cursor.set_override(
        crate::cursor::OverrideSource::Grab,
        Some(smithay::input::pointer::CursorIcon::Grabbing),
    );
    session.shell.carry.dragged = Some(Dragged {
        id: unit,
        output: source.name(),
        slot,
        members: stored,
        floating,
    });
    settle(session);
}

/// Whether the mouse has the window it pulled out of the drawer over the place
/// it came from, so that letting go puts it back.
pub(super) fn over_its_slot<D: SessionDriver>(session: &Session<D>) -> bool {
    let Some(dragged) = &session.shell.carry.dragged else {
        return false;
    };
    output_at_pointer(session)
        .filter(|output| output.name() == dragged.output)
        .and_then(|output| pointer_on(session, &output))
        .is_some_and(|point| {
            session
                .shell
                .carry
                .strip(&dragged.output)
                .is_some_and(|strip| strip.takes_back(point, dragged.slot))
        })
}

/// The mouse let go of a window. One pulled out of the drawer and let go over
/// it goes back in, as if it had never left.
pub(super) fn drag_finished<D: SessionDriver>(session: &mut Session<D>) {
    let over_its_slot = over_its_slot(session);
    let Some(dragged) = session.shell.carry.dragged.take().filter(|_| over_its_slot) else {
        return;
    };
    session.windows.sync_from_space(&session.wayland.space);
    let Some((root, family)) = family(session, dragged.id).filter(|(root, _)| *root == dragged.id)
    else {
        return;
    };
    let Some(own) = dragged
        .members
        .iter()
        .find(|(id, _)| *id == root)
        .map(|(_, carried)| carried.clone())
    else {
        return;
    };
    let members = family
        .into_iter()
        .map(|id| {
            let stored = dragged.members.iter().find(|(known, _)| *known == id);
            (
                id,
                stored.map_or_else(|| own.clone(), |(_, carried)| carried.clone()),
            )
        })
        .collect();
    if let Some(floating) = dragged.floating {
        session.tilings.remember(root, floating);
    }
    lift(session, travel::Unit { root, members }, false);
}
