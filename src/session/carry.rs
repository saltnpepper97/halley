//! Carrying windows: picking them up into a monitor's drawer, travelling, and
//! putting them down again.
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
use smithay::utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER, Size};
use smithay::wayland::shell::wlr_layer::Layer;

use super::{Session, SessionDriver, parking, workspaces};
use crate::shell::carry::{Arrangement, Call, Called, Cover, Dragged, Hit, Place, Unit, motion};
use crate::window::records::{Carried, Origin, WindowRecord};

/// What stands in for a titlebar on windows that draw their own.
const HEADER: i32 = 32;

type LocalRect = Rectangle<i32, Physical>;

fn output_named<D: SessionDriver>(session: &Session<D>, name: &str) -> Option<Output> {
    session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == name)
        .cloned()
}

fn origin_of<D: SessionDriver>(session: &Session<D>, output: &Output) -> Point<i32, Logical> {
    session
        .wayland
        .space
        .output_geometry(output)
        .map(|geometry| geometry.loc)
        .unwrap_or_default()
}

/// Windows stay put behind the lock screen, during a drag and while a
/// screenshot is being chosen.
fn allowed<D: SessionDriver>(session: &Session<D>) -> bool {
    !session.session_lock.active()
        && !session.interactions.has_grab()
        && !session.capture.is_active()
}

fn carry_motion<D: SessionDriver>(session: &Session<D>) -> halley_config::AnimationMotion {
    motion(
        session.settings.carry.duration_ms,
        session.settings.animations.enabled,
    )
}

fn outer_size<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> Size<i32, Logical> {
    crate::titlebar::outer_size_for_client(
        &record.window,
        record.window.geometry().size,
        &session.settings.decorations,
        &session.settings.font,
    )
}

/// A window as its thumbnail shows it: with its titlebar, without its border.
fn body<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    client: Rectangle<i32, Logical>,
) -> Rectangle<i32, Logical> {
    crate::titlebar::body_rect_for_client(
        &record.window,
        client,
        &session.settings.decorations,
        &session.settings.font,
    )
}

/// The part of a window that must show for it to be recognised and dragged.
fn header<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> i32 {
    crate::titlebar::WindowChrome::for_window(
        &record.window,
        &session.settings.decorations,
        &session.settings.font,
    )
    .titlebar_height
    .unwrap_or(HEADER)
}

/// The windows of one unit, its main window included.
fn members<D: SessionDriver>(session: &Session<D>, unit: WindowId) -> Vec<WindowId> {
    session
        .windows
        .records()
        .filter(|record| {
            record.attached
                && record
                    .carried
                    .as_ref()
                    .is_some_and(|carried| carried.unit == unit)
        })
        .map(|record| record.id)
        .collect()
}

/// The unit a carried window belongs to.
fn unit_of<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Option<WindowId> {
    let record = session.windows.record(id)?;
    record.carried.as_ref().map(|carried| carried.unit)
}

/// What one monitor carries, in the order it was picked up.
fn units_on<D: SessionDriver>(session: &Session<D>, output: &str) -> Vec<Unit> {
    let mut units = BTreeMap::<u64, (Option<&WindowRecord>, bool)>::new();
    for record in session.windows.records() {
        let Some(carried) = record
            .carried
            .as_ref()
            .filter(|_| record.attached && record.output == output)
        else {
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

/// Lay a monitor's drawer out for the next frame. Returns whether it is still
/// moving.
pub(super) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    adopt_orphans(session);
    let name = output.name();
    let units = units_on(session, &name);
    if units.is_empty() && session.shell.carry.strip(&name).is_none() {
        return false;
    }
    let Some(screen) = session.wayland.space.output_geometry(output) else {
        return false;
    };
    let cover = if session.fullscreen.presents_immersive_on_output(output) {
        Cover::Fullscreen
    } else if session
        .maximize
        .surface_on(&name, session.workspaces.showing(&name))
        .is_some()
    {
        Cover::Maximized
    } else {
        Cover::None
    };
    let screen_rect = Rectangle::from_size(screen.size.to_physical(1));
    let place = Place {
        side: session.settings.carry.side_on(&name),
        usable: if cover == Cover::Fullscreen {
            screen_rect
        } else {
            layer_map_for_output(output)
                .non_exclusive_zone()
                .to_physical(1)
        },
        screen: screen_rect.size,
    };
    let pointer = pointer_on(session, output);
    if session
        .shell
        .carry
        .selected_on(&name)
        .is_some_and(|id| !units.iter().any(|unit| unit.id == id))
    {
        session.shell.carry.selecting = None;
    }
    let selected = session.shell.carry.selected_on(&name);
    let strip = session.shell.carry.strip_mut(&name);
    strip.arrange(Arrangement {
        units: &units,
        place,
        cover,
        pointer,
        selected,
        config: &session.settings.carry,
        animate: session.settings.animations.enabled,
        now,
    });
    let (shown, animating) = (strip.shown(), strip.animating(now));
    if selected.is_some() && !shown {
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
fn usable_point<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    position: Point<f64, Logical>,
) -> Option<Point<f64, Physical>> {
    if !allowed(session) || session.shell.focus_cycle.is_open() || session.popup_grab.is_some() {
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
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    click(
        session,
        &output.name(),
        hit,
        crate::input::buttons::BTN_LEFT,
    );
    true
}

/// A window with its dialogs, from the window at the bottom of them all.
fn family<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
) -> Option<(WindowId, Vec<WindowId>)> {
    let mut root = session.windows.record(id).filter(|record| record.shown())?;
    while let Some(parent) = crate::window::stacking::parent_window_from(
        session.windows.records().map(|record| &record.window),
        &root.window,
    )
    .and_then(|parent| {
        session.windows.records().find(|record| {
            record.window == parent && record.shown() && record.output == root.output
        })
    }) {
        // A window cannot really be its own ancestor, but an app can say so.
        if parent.id == id || parent.id == root.id {
            break;
        }
        root = parent;
    }
    Some((root.id, workspaces::with_dialogs(session, root)))
}

/// Where a window is on screen now, with its titlebar, in its monitor's pixels.
fn seen_rect<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    now: Duration,
) -> Option<LocalRect> {
    let visual = crate::presentation::window::window_visual_state(
        crate::presentation::window::WindowVisualContext {
            space: &session.wayland.space,
            cameras: &session.cameras,
            output,
            window_animations: &session.window_animations,
            fullscreen: &session.fullscreen,
            maximize: &session.maximize,
            now,
        },
        &record.window,
    )?;
    if session.fullscreen.suppresses_window_chrome(&record.window) {
        return Some(visual.animated_rect);
    }
    let client = Rectangle::from_size(record.window.geometry().size);
    Some(crate::animation::map_rect(
        body(session, record, client).to_physical(1),
        client.to_physical(1),
        visual.animated_rect,
    ))
}

/// Pick up the focused window of a monitor.
pub(super) fn pick_up_focused<D: SessionDriver>(session: &mut Session<D>, output: Option<&str>) {
    if let Some(record) = super::focused_window_record(session, output) {
        pick_up(session, record.id);
    }
}

/// Pick up a window, with its dialogs. A full drawer refuses.
pub(super) fn pick_up<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    if !allowed(session) {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let Some((root, family)) = family(session, id) else {
        return false;
    };
    // A pinned window cannot be moved.
    if family
        .iter()
        .any(|id| super::window_user_pinned(session, *id))
    {
        return false;
    }
    let Some(output) = session
        .windows
        .record(root)
        .and_then(|record| output_named(session, &record.output))
    else {
        return false;
    };
    let name = output.name();
    if units_on(session, &name).len() >= session.settings.carry.max_windows as usize {
        let now = crate::frame_clock::monotonic_now();
        session.shell.carry.strip_mut(&name).shake(now);
        session.request_redraw();
        return false;
    }
    let order = next_order(session);
    let workspace = session.workspaces.showing(&name);
    let members = family
        .into_iter()
        .filter_map(|id| {
            let record = session.windows.record(id)?;
            let origin = Origin {
                output: name.clone(),
                workspace,
                location: record.geometry.loc,
                maximized: session.maximize.contains(&record.surface),
                fullscreen: session.fullscreen.is_fullscreen_or_pending(&record.surface),
            };
            Some((
                id,
                Carried {
                    unit: root,
                    order,
                    origin,
                },
            ))
        })
        .collect();
    lift(session, &output, root, members, true);
    true
}

fn next_order<D: SessionDriver>(session: &Session<D>) -> u64 {
    session
        .windows
        .records()
        .filter_map(|record| record.carried.as_ref())
        .map(|carried| carried.order + 1)
        .max()
        .unwrap_or(0)
}

/// Take windows off the Field and into a monitor's drawer. `fresh` ones have
/// just been picked up, so where they are now is where they came from.
fn lift<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    root: WindowId,
    members: Vec<(WindowId, Carried)>,
    fresh: bool,
) {
    let now = crate::frame_clock::monotonic_now();
    let name = output.name();
    let had_focus = session
        .windows
        .focused()
        .is_some_and(|focused| members.iter().any(|(id, _)| *id == focused));
    let from = session
        .windows
        .record(root)
        .and_then(|record| seen_rect(session, record, output, now));
    workspaces::dismiss_popup(session);
    let workspace = session.workspaces.showing(&name);
    for (id, mut carried) in members {
        let Some(record) = session.windows.record(id).cloned() else {
            continue;
        };
        super::end_presentation_now(session, &record);
        parking::park(session, id, workspace);
        crate::wayland::set_window_output(&record.window, output);
        let origin = origin_of(session, output);
        if let Some(record) = session.windows.record_mut(id) {
            if fresh {
                carried.origin.location = record.geometry.loc - origin;
            }
            record.carried = Some(carried);
            // Wherever it goes back to is up to the user now.
            record.home = None;
        }
    }
    if let Some(from) = from {
        session.shell.carry.strip_mut(&name).arrive(root, from);
    }
    session.sync_fullscreen_camera(output, now);
    session.wayland.space.refresh();
    if had_focus {
        super::focus_last_on_output(session, output);
    } else {
        super::sync_keyboard_focus(session, SERIAL_COUNTER.next_serial());
    }
    settle(session);
}

fn settle<D: SessionDriver>(session: &mut Session<D>) {
    let time = session.start_time.elapsed().as_millis() as u32;
    super::pointer::update_client_state(session, time);
    session.request_redraw();
}

/// Put a unit on a monitor with its main window's frame at `outer` in the
/// Field. It grows into place from its thumbnail.
fn put_down<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    output: &Output,
    outer: Point<i32, Logical>,
) -> Option<WindowRecord> {
    let now = crate::frame_clock::monotonic_now();
    let root = session.windows.record(unit)?.clone();
    let location = crate::titlebar::client_location_for_outer(
        &root.window,
        outer,
        &session.settings.decorations,
        &session.settings.font,
    );
    let delta = location - root.geometry.loc;
    let origin = origin_of(session, output);
    // The thumbnail may be on another monitor. The window comes from there.
    let thumbnail = output_named(session, &root.output).and_then(|from| {
        let shift = origin_of(session, &from) - origin;
        let strip = session.shell.carry.strip_mut(&root.output);
        strip.take(unit, now).map(|mut rect| {
            rect.loc += shift.to_physical(1);
            rect
        })
    });
    let members = members(session, unit);
    for id in &members {
        let Some(record) = session.windows.record(*id).cloned() else {
            continue;
        };
        crate::wayland::set_window_output(&record.window, output);
        session
            .windows
            .place_offstage(*id, &output.name(), record.geometry.loc + delta);
    }
    let wanted = parking::unpark(session, members.clone());
    let motion = carry_motion(session);
    let frame = body(
        session,
        &root,
        Rectangle::new(location, root.window.geometry().size),
    )
    .to_physical(1);
    for id in members {
        let (Some(thumbnail), Some(record)) = (thumbnail, session.windows.record(id)) else {
            continue;
        };
        let client = Rectangle::new(record.geometry.loc, record.window.geometry().size);
        let from = crate::animation::map_rect(client.to_physical(1), frame, thumbnail);
        let surface = record.surface.clone();
        session.window_animations.land(surface, now, from, motion);
    }
    parking::apply_wants(session, wanted);
    session.wayland.space.refresh();
    session.request_redraw();
    Some(root)
}

/// The part of the Field a monitor shows, or will once nothing covers it.
fn view<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<Rectangle<i32, Logical>> {
    let name = output.name();
    let view = session
        .cameras
        .field_restore_view(&name)
        .or_else(|| session.cameras.view(&name))?;
    let geometry = session.wayland.space.output_geometry(output)?;
    Some(crate::presentation::camera::world_viewport(view, geometry))
}

/// Make sure something put down on a monitor can be seen: a game pauses,
/// other fullscreen and maximized windows step back.
fn make_room<D: SessionDriver>(session: &mut Session<D>, output: &Output, unit: WindowId) {
    let Some(surface) = session
        .windows
        .record(unit)
        .map(|record| record.surface.clone())
    else {
        return;
    };
    let name = output.name();
    super::reveal::yield_fullscreen(session, &name, &surface);
    super::reveal::yield_maximized(session, &name, &surface);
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
    let (Some(view), Some(record)) = (view(session, output), session.windows.record(unit)) else {
        return false;
    };
    let size = outer_size(session, record);
    let step = header(session, record) + session.settings.carry.scatter_gap;
    let taken = session
        .windows
        .records()
        .filter(|record| record.shown() && record.output == output.name())
        .map(|record| {
            crate::titlebar::outer_rect_for_client(
                &record.window,
                record.geometry,
                &session.settings.decorations,
                &session.settings.font,
            )
            .loc
        })
        .collect::<Vec<_>>();
    let middle = Point::from((
        view.loc.x + (view.size.w - size.w) / 2,
        // A window taller than the view keeps its titlebar in it.
        view.loc.y + ((view.size.h - size.h) / 2).max(0),
    ));
    let Some(root) = put_down(session, unit, output, clear_spot(middle, &taken, step)) else {
        return false;
    };
    crate::wayland::focus::select_output(&mut session.wayland, output);
    super::focus_window(session, &root.window, SERIAL_COUNTER.next_serial());
    settle(session);
    true
}

/// A place at or near `wanted` where the window does not exactly cover
/// another one.
fn clear_spot(
    wanted: Point<i32, Logical>,
    taken: &[Point<i32, Logical>],
    step: i32,
) -> Point<i32, Logical> {
    let mut spot = wanted;
    for _ in 0..taken.len() {
        let covers = |other: &Point<i32, Logical>| {
            (other.x - spot.x).abs() < step / 2 && (other.y - spot.y).abs() < step / 2
        };
        if !taken.iter().any(covers) {
            break;
        }
        spot += Point::from((step, step));
    }
    spot
}

/// Put down the window picked up last on a monitor, opening its drawer first.
pub(super) fn drop_last<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    leave(session, output, Called::Last);
}

/// Put down everything a monitor carries, opening its drawer first.
pub(super) fn scatter<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    leave(session, output, Called::All);
}

fn drop_last_now<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let Some(output) = output_named(session, output) else {
        return;
    };
    if let Some(unit) = units_on(session, &output.name()).last() {
        drop_in_view(session, unit.id, &output);
    }
}

/// Put down everything a monitor carries, spread out from the middle.
fn scatter_now<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let Some(output) = output_named(session, output) else {
        return;
    };
    let units = units_on(session, &output.name());
    let Some(last) = units.last().map(|unit| unit.id) else {
        return;
    };
    if !allowed(session) {
        return;
    }
    session.windows.sync_from_space(&session.wayland.space);
    workspaces::dismiss_popup(session);
    make_room(session, &output, last);
    let Some(view) = view(session, &output) else {
        return;
    };
    let sizes = units
        .iter()
        .filter_map(|unit| {
            let record = session.windows.record(unit.id)?;
            Some((outer_size(session, record), header(session, record)))
        })
        .collect::<Vec<_>>();
    let gap = session.settings.carry.scatter_gap;
    let places = crate::shell::carry::layout::scatter(&sizes, view, gap);
    session.shell.carry.selecting = None;
    let mut top = None;
    for (unit, place) in units.iter().zip(places) {
        top = put_down(session, unit.id, &output, place).or(top);
    }
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    if let Some(top) = top {
        super::focus_window(session, &top.window, SERIAL_COUNTER.next_serial());
    }
    settle(session);
}

/// Send a carried window back to where it was picked up. Focus stays where it
/// is, unless the window covers the monitor again.
fn send_back<D: SessionDriver>(session: &mut Session<D>, unit: WindowId) {
    if !allowed(session) {
        return;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let Some(record) = session.windows.record(unit).cloned() else {
        return;
    };
    let Some(origin) = record
        .carried
        .as_ref()
        .map(|carried| carried.origin.clone())
    else {
        return;
    };
    // Its monitor may be gone.
    let Some(output) =
        output_named(session, &origin.output).or_else(|| output_named(session, &record.output))
    else {
        return;
    };
    let name = output.name();
    let workspace = session.workspaces.model().clamp(origin.workspace);
    let location = origin.location + origin_of(session, &output);
    if session.workspaces.showing(&name) == workspace {
        let (left, _, top, _) = crate::titlebar::frame_extents(
            &record.window,
            &session.settings.decorations,
            &session.settings.font,
        );
        put_down(session, unit, &output, location - Point::from((left, top)));
        if origin.fullscreen {
            if let Some(record) = session.windows.record(unit).cloned() {
                super::set_record_fullscreen(session, record, true);
            }
        } else if origin.maximized {
            super::set_surface_field_maximized(session, &record.surface, true);
        }
        if origin.fullscreen || origin.maximized {
            crate::wayland::focus::select_output(&mut session.wayland, &output);
            super::focus_window(session, &record.window, SERIAL_COUNTER.next_serial());
        }
        settle(session);
        return;
    }
    // Out of sight: it only leaves the drawer, and waits there as parked.
    let now = crate::frame_clock::monotonic_now();
    let motion = carry_motion(session);
    session
        .shell
        .carry
        .strip_mut(&record.output)
        .dismiss(unit, motion, now);
    let delta = location - record.geometry.loc;
    for id in members(session, unit) {
        let Some(member) = session.windows.record(id).cloned() else {
            continue;
        };
        crate::wayland::set_window_output(&member.window, &output);
        session
            .windows
            .place_offstage(id, &name, member.geometry.loc + delta);
        let Some(record) = session.windows.record_mut(id) else {
            continue;
        };
        record.carried = None;
        if let Some(parked) = record.parked.as_mut() {
            parked.workspace = workspace;
            if id == unit {
                parked.wants.maximized =
                    origin.maximized.then_some(true).or(parked.wants.maximized);
                if origin.fullscreen {
                    parked.wants.fullscreen = Some(crate::window::records::FullscreenWant {
                        entering: true,
                        by_client: false,
                    });
                }
            }
        }
    }
    session.request_redraw();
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
    let Some(name) = session
        .windows
        .record(unit)
        .map(|record| record.output.clone())
    else {
        return false;
    };
    leave(session, &name, Called::Unit(unit));
    true
}

/// Bring windows out of a drawer. A hidden one opens for a moment first, so
/// that it shows where they come from. Asking again hurries it along.
fn leave<D: SessionDriver>(session: &mut Session<D>, drawer: &str, what: Called) {
    if !allowed(session) || units_on(session, drawer).is_empty() {
        return;
    }
    let now = crate::frame_clock::monotonic_now();
    let config = &session.settings.carry;
    let opening = Duration::from_millis(u64::from(config.open_duration_ms));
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
    let strip = carry.strip_mut(drawer);
    let at = if waiting {
        last + opening / 2
    } else if strip.shown() {
        if strip.lingering() {
            strip.linger(now + linger);
        }
        bring_out(session, drawer, what);
        return;
    } else {
        // Seen a moment ago, it needs no second look.
        let seen = strip.sliding_out(now);
        strip.show();
        let at = now + if seen { opening / 2 } else { opening + pause };
        strip.linger(at + linger);
        at
    };
    if strip.lingering() {
        strip.linger(at + linger);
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
    for drawer in session.shell.carry.lingered(now) {
        // Not from under the mouse.
        if session.shell.carry.dragged.is_some()
            || hit(session).is_some_and(|(output, _)| output.name() == drawer)
        {
            continue;
        }
        session.shell.carry.strip_mut(&drawer).hide();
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

/// Hide the drawer, or show it. Hiding it counts as having seen it.
fn set_shown<D: SessionDriver>(session: &mut Session<D>, output: &str, shown: bool) {
    let strip = session.shell.carry.strip_mut(output);
    if shown {
        strip.show();
    } else {
        strip.hide();
        if session.shell.carry.selected_on(output).is_some() {
            session.shell.carry.selecting = None;
        }
        for record in session.windows.records_mut() {
            if record.carried.is_some() && record.output == output {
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
    let Some(last) = units_on(session, output).last().map(|unit| unit.id) else {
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

/// A click on the drawer.
pub(super) fn click<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    hit: Hit,
    button: u32,
) {
    match hit {
        Hit::Handle => {
            let shown = session
                .shell
                .carry
                .strip(output)
                .is_some_and(crate::shell::carry::Strip::shown);
            set_shown(session, output, !shown);
        }
        Hit::Thumbnail(id) if button == crate::input::buttons::BTN_RIGHT => send_back(session, id),
        Hit::Thumbnail(id) => {
            if let Some(output) = output_named(session, output) {
                drop_in_view(session, id, &output);
            }
        }
    }
}

/// Pull the handle: inwards opens the drawer, towards the edge hides it.
pub(super) fn pull_handle<D: SessionDriver>(session: &mut Session<D>, output: &str, distance: f64) {
    let Some(strip) = session.shell.carry.strip(output) else {
        return;
    };
    let inwards = match strip.side() {
        halley_config::CarrySide::Left => distance > 0.0,
        halley_config::CarrySide::Right => distance < 0.0,
    };
    set_shown(session, output, inwards);
}

/// The corner of a window's frame when its client is at the origin.
fn frame_corner<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Point<i32, Logical> {
    crate::titlebar::outer_rect_for_client(
        &record.window,
        Rectangle::from_size(record.window.geometry().size),
        &session.settings.decorations,
        &session.settings.font,
    )
    .loc
}

/// Pull a window out of the drawer by the point where it was grabbed. It stays
/// under the mouse as it grows, and is an ordinary window being moved from then on.
pub(super) fn drag_out<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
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
    let Some((source, target)) =
        output_named(session, &record.output).zip(output_at_pointer(session))
    else {
        return;
    };
    let strip = session.shell.carry.strip(&record.output);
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
    let client = Rectangle::from_size(record.window.geometry().size);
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
    });
    settle(session);
}

/// The mouse let go of a window. One pulled out of the drawer and let go over
/// it goes back in, as if it had never left.
pub(super) fn drag_finished<D: SessionDriver>(session: &mut Session<D>) {
    let Some(dragged) = session.shell.carry.dragged.take() else {
        return;
    };
    let Some(output) = output_at_pointer(session).filter(|output| output.name() == dragged.output)
    else {
        return;
    };
    let over_drawer = pointer_on(session, &output).is_some_and(|point| {
        session
            .shell
            .carry
            .strip(&dragged.output)
            .is_some_and(|strip| strip.takes_back(point, dragged.slot))
    });
    if !over_drawer {
        return;
    }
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
    lift(session, &output, root, members, false);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_put_down_one_after_another_do_not_cover_each_other() {
        let middle = Point::from((400, 300));
        let mut taken = Vec::new();
        for index in 0..5 {
            let spot = clear_spot(middle, &taken, 42);
            assert_eq!(spot, Point::from((400 + 42 * index, 300 + 42 * index)));
            taken.push(spot);
        }
        assert_eq!(clear_spot((900, 300).into(), &taken, 42), (900, 300).into());
    }
}
