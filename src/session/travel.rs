//! Moving windows between places: workspaces, monitors and the drawer.
//!
//! A window and its dialogs travel as one unit. Taking a unit up parks it, like
//! windows on a workspace that is not showing, and its record says where it
//! came from. It then goes down somewhere else or back to that origin. Carry
//! keeps units in between; Browse does both at once.

use std::time::Duration;

use halley_config::AnimationMotion;
use halley_core::field::WindowId;
use smithay::output::Output;
use smithay::utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER, Size};

use super::{Session, SessionDriver, parking, workspaces};
use crate::window::records::{Carried, Origin, WindowRecord};

/// What stands in for a titlebar on windows that draw their own.
const HEADER: i32 = 32;

/// A rectangle in a monitor's own pixels.
pub(super) type LocalRect = Rectangle<i32, Physical>;

pub(super) fn output_named<D: SessionDriver>(session: &Session<D>, name: &str) -> Option<Output> {
    session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == name)
        .cloned()
}

pub(super) fn origin_of<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Point<i32, Logical> {
    session
        .wayland
        .space
        .output_geometry(output)
        .map(|geometry| geometry.loc)
        .unwrap_or_default()
}

/// Windows stay put behind the lock screen, during a drag and while a
/// screenshot is being chosen.
pub(super) fn allowed<D: SessionDriver>(session: &Session<D>) -> bool {
    !session.session_lock.active()
        && !session.interactions.has_grab()
        && !session.capture.is_active()
}

/// A window as its thumbnail shows it: with its titlebar, without its border.
pub(super) fn body<D: SessionDriver>(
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
pub(super) fn header<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> i32 {
    crate::titlebar::WindowChrome::for_window(
        &record.window,
        &session.settings.decorations,
        &session.settings.font,
    )
    .titlebar_height
    .unwrap_or(HEADER)
}

/// The corner of a window's frame when its client is at the origin.
pub(super) fn frame_corner<D: SessionDriver>(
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

/// The windows of one unit, its main window included.
pub(super) fn members<D: SessionDriver>(session: &Session<D>, unit: WindowId) -> Vec<WindowId> {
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
pub(super) fn unit_of<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Option<WindowId> {
    let record = session.windows.record(id)?;
    record.carried.as_ref().map(|carried| carried.unit)
}

/// A window with its dialogs, from the window at the bottom of them all. They
/// share a workspace, which need not be showing.
pub(super) fn family<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
) -> Option<(WindowId, Vec<WindowId>)> {
    let free = |record: &&WindowRecord| record.attached && record.carried.is_none();
    let mut root = session.windows.record(id).filter(free)?;
    let workspace = session.workspaces.of(root);
    while let Some(parent) = crate::window::stacking::parent_window_from(
        session.windows.records().map(|record| &record.window),
        &root.window,
    )
    .and_then(|parent| {
        session.windows.records().filter(free).find(|record| {
            record.window == parent
                && record.output == root.output
                && session.workspaces.of(record) == workspace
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

fn next_order<D: SessionDriver>(session: &Session<D>) -> u64 {
    session
        .windows
        .records()
        .filter_map(|record| record.carried.as_ref())
        .map(|carried| carried.order + 1)
        .max()
        .unwrap_or(0)
}

/// A unit ready to be taken up from where it is now.
pub(super) struct Unit {
    pub root: WindowId,
    pub members: Vec<(WindowId, Carried)>,
}

/// The unit a window belongs to, remembering where it is. A pinned window
/// cannot be moved.
pub(super) fn unit_at_origin<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Option<Unit> {
    let (root, family) = family(session, id)?;
    if family
        .iter()
        .filter_map(|id| session.windows.record(*id))
        .any(super::pins::is_pinned)
    {
        return None;
    }
    let order = next_order(session);
    let members = family
        .into_iter()
        .filter_map(|id| {
            let record = session.windows.record(id)?;
            let origin = Origin {
                output: record.output.clone(),
                workspace: session.workspaces.of(record),
                location: record.geometry.loc,
                maximized: session.maximize.contains(&record.surface),
                fullscreen: session.fullscreen.is_fullscreen_or_pending(&record.surface),
                behind: record.behind,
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
    Some(Unit { root, members })
}

/// Where a window is on screen now, with its titlebar, in its monitor's pixels.
pub(super) fn seen_rect<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    now: Duration,
) -> Option<LocalRect> {
    with_frame(session, record, output, now, |visual| visual.animated_rect)
}

/// The same without what is only a picture: decay, and tiles making way for a
/// window that covers them.
pub(super) fn place_on_screen<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    now: Duration,
) -> Option<LocalRect> {
    with_frame(session, record, output, now, |visual| visual.resting_rect)
}

fn with_frame<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    now: Duration,
    contents: impl Fn(&crate::presentation::window::WindowVisualState) -> LocalRect,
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
        return Some(contents(&visual));
    }
    let client = Rectangle::from_size(crate::window::clip::shown_size(&record.window));
    Some(crate::animation::map_rect(
        body(session, record, client).to_physical(1),
        client.to_physical(1),
        contents(&visual),
    ))
}

/// Take a unit off its workspace. `fresh` ones remember exactly where they are
/// now; others keep what they remember. Returns where it was on screen.
pub(super) fn take_up<D: SessionDriver>(
    session: &mut Session<D>,
    unit: Unit,
    fresh: bool,
) -> Option<LocalRect> {
    let now = crate::frame_clock::monotonic_now();
    let root = session.windows.record(unit.root)?.clone();
    let output = output_named(session, &root.output)?;
    let had_focus = session
        .windows
        .focused()
        .is_some_and(|focused| unit.members.iter().any(|(id, _)| *id == focused));
    let from = root
        .shown()
        .then(|| seen_rect(session, &root, &output, now))
        .flatten();
    workspaces::dismiss_popup(session);
    let workspace = session.workspaces.of(&root);
    for (id, mut carried) in unit.members {
        let Some(record) = session.windows.record(id).cloned() else {
            continue;
        };
        super::end_presentation_now(session, &record);
        parking::park(session, id, workspace);
        crate::wayland::set_window_output(&record.window, &output);
        let origin = origin_of(session, &output);
        if let Some(record) = session.windows.record_mut(id) {
            if fresh {
                carried.origin.location = record.geometry.loc - origin;
            }
            record.carried = Some(carried);
            record.brought = None;
            record.behind = None;
            crate::wayland::set_window_hidden(&record.window, false);
            // Wherever it goes back to is up to the user now.
            record.home = None;
        }
    }
    session.sync_fullscreen_camera(&output, now);
    session.wayland.space.refresh();
    if had_focus {
        super::focus_last_on_output(session, &output);
    } else {
        super::sync_keyboard_focus(session, SERIAL_COUNTER.next_serial());
    }
    from
}

/// Put a unit that was taken up on a monitor, with its main window's frame at
/// `outer` in the Field. It grows into place from `from`, a picture of it on
/// that monitor.
pub(super) fn put_down<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    output: &Output,
    outer: Point<i32, Logical>,
    from: Option<LocalRect>,
    motion: AnimationMotion,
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
    let frame = body(
        session,
        &root,
        Rectangle::new(location, root.window.geometry().size),
    )
    .to_physical(1);
    for id in members {
        let (Some(from), Some(record)) = (from, session.windows.record(id)) else {
            continue;
        };
        let client = Rectangle::new(record.geometry.loc, record.window.geometry().size);
        let from = crate::animation::map_rect(client.to_physical(1), frame, from);
        let surface = record.surface.clone();
        session.window_animations.land(surface, now, from, motion);
    }
    parking::apply_wants(session, wanted);
    session.wayland.space.refresh();
    session.request_redraw();
    Some(root)
}

/// The monitor a unit that was taken up goes back to, and whether its workspace
/// there is showing. Its own monitor may be gone.
pub(super) fn way_back<D: SessionDriver>(
    session: &Session<D>,
    unit: WindowId,
) -> Option<(Output, bool)> {
    let record = session.windows.record(unit)?;
    let origin = &record.carried.as_ref()?.origin;
    let output =
        output_named(session, &origin.output).or_else(|| output_named(session, &record.output))?;
    let showing = session.workspaces.showing(&output.name())
        == session
            .workspaces
            .on(&output.name())
            .clamp(origin.workspace);
    Some((output, showing))
}

/// Put a unit back where it was taken up. Focus stays where it is, unless the
/// window covers the monitor again. On a workspace out of sight it just waits
/// there, and nothing is animated.
pub(super) fn go_back<D: SessionDriver>(
    session: &mut Session<D>,
    unit: WindowId,
    from: Option<LocalRect>,
    motion: AnimationMotion,
) {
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
    let Some((output, showing)) = way_back(session, unit) else {
        return;
    };
    let name = output.name();
    let workspace = session.workspaces.on(&name).clamp(origin.workspace);
    let location = origin.location + origin_of(session, &output);
    if showing {
        let covered =
            !origin.fullscreen && !origin.maximized && covering_on(session, &output).is_some();
        let (left, _, top, _) = crate::titlebar::frame_extents(
            &record.window,
            &session.settings.decorations,
            &session.settings.font,
        );
        put_down(
            session,
            unit,
            &output,
            location - Point::from((left, top)),
            from,
            motion,
        );
        super::tiling::arrive_again(session, unit, origin.behind);
        if covered {
            // It was under the window that covers the monitor, or belongs there
            // now.
            let under = members(session, unit)
                .into_iter()
                .filter_map(|id| Some(session.windows.record(id)?.surface.clone()))
                .collect::<Vec<_>>();
            crate::window::lower(&mut session.wayland, &under);
            session.xwayland.sync_stacking_order(&session.wayland.space);
        }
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
    super::tiling::arrive_again(session, unit, origin.behind);
    session.request_redraw();
}

pub(super) fn settle<D: SessionDriver>(session: &mut Session<D>) {
    let time = session.start_time.elapsed().as_millis() as u32;
    super::pointer::update_client_state(session, time);
    session.request_redraw();
}

/// The part of the Field a monitor shows, or will once nothing covers it.
pub(super) fn view<D: SessionDriver>(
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

/// The part of the Field a monitor shows now, also while something covers it.
pub(super) fn live_view<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<Rectangle<i32, Logical>> {
    let view = session.cameras.view(&output.name())?;
    let geometry = session.wayland.space.output_geometry(output)?;
    Some(crate::presentation::camera::world_viewport(view, geometry))
}

/// The fullscreen window a monitor is showing. One that is paused, or on its way
/// in or out, does not count.
pub(super) fn fullscreen_on<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<WindowId> {
    let now = crate::frame_clock::monotonic_now();
    let surface = session
        .fullscreen
        .stable_fullscreen_surface_on_output(output, now)?;
    session.windows.id_for_surface(surface)
}

/// The fullscreen or maximized window that covers a monitor. Windows come down
/// on top of it, and it stays as it is.
pub(super) fn covering_on<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<WindowId> {
    fullscreen_on(session, output).or_else(|| {
        let name = output.name();
        let surface = session
            .maximize
            .surface_on(&name, session.workspaces.showing(&name))
            .filter(|surface| session.maximize.contains(surface))?;
        session.windows.id_for_surface(surface)
    })
}

/// The part of the Field on which something put down on a monitor is seen.
pub(super) fn landing_view<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<Rectangle<i32, Logical>> {
    if covering_on(session, output).is_some() {
        live_view(session, output)
    } else {
        view(session, output)
    }
}

/// The frames a window put down on a monitor has to share it with, from back to
/// front.
pub(super) fn frames_to_join<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Vec<(WindowId, Rectangle<i32, Logical>)> {
    let covering = covering_on(session, output);
    let mut frames = frames_on(session, &output.name());
    if let Some(under) = frames.iter().position(|(id, _)| Some(*id) == covering) {
        frames.drain(..=under);
    }
    frames
}

/// Take a unit that was put down into the tiles, unless they cannot be seen.
pub(super) fn arrive<D: SessionDriver>(session: &mut Session<D>, output: &Output, unit: WindowId) {
    if covering_on(session, output).is_some() {
        super::tiling::arrive_floating(session, unit);
    } else {
        super::tiling::arrive(session, unit);
    }
}

/// Make sure something put down on a monitor can be seen. A window that covers
/// it stays, but one on its way in or out makes way.
pub(super) fn make_room<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    unit: WindowId,
) {
    if covering_on(session, output).is_some() {
        return;
    }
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

/// Where a window goes when it may go anywhere: the middle of the view, off
/// other windows' corners so that each titlebar shows.
pub(super) fn middle<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    size: Size<i32, Logical>,
    view: Rectangle<i32, Logical>,
    taken: &[Rectangle<i32, Logical>],
    gap: i32,
) -> Point<i32, Logical> {
    let middle = Point::from((
        view.loc.x + (view.size.w - size.w) / 2,
        // A window taller than the view keeps its titlebar in it.
        view.loc.y + ((view.size.h - size.h) / 2).max(0),
    ));
    let taken = taken.iter().map(|rect| rect.loc).collect::<Vec<_>>();
    clear_spot(middle, &taken, header(session, record) + gap)
}

/// The frames of the windows on show on a monitor, from back to front.
pub(super) fn frames_on<D: SessionDriver>(
    session: &Session<D>,
    output: &str,
) -> Vec<(WindowId, Rectangle<i32, Logical>)> {
    session
        .wayland
        .space
        .elements()
        .filter_map(|window| {
            let surface = smithay::wayland::seat::WaylandFocus::wl_surface(window)?;
            let id = session.windows.id_for_surface(&surface)?;
            let record = session.windows.record(id)?;
            (record.in_sight() && record.output == output).then(|| {
                let frame = frame_at_rest(session, record);
                (id, super::pins::in_field(session, record, frame))
            })
        })
        .collect()
}

/// A window's frame, as it is or will be once it is no longer fullscreen or
/// maximized.
pub(super) fn frame_at_rest<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Rectangle<i32, Logical> {
    crate::titlebar::outer_rect_for_client(
        &record.window,
        client_at_rest(session, record),
        &session.settings.decorations,
        &session.settings.font,
    )
}

/// How big a window's frame is when it is not a tile.
pub(super) fn floating_size<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Size<i32, Logical> {
    let size = session.tilings.floating(record.id).map_or_else(
        || client_at_rest(session, record).size,
        |floating| floating.size,
    );
    crate::titlebar::outer_size_for_client(
        &record.window,
        size,
        &session.settings.decorations,
        &session.settings.font,
    )
}

/// The same for the client's part of the window.
pub(super) fn client_at_rest<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Rectangle<i32, Logical> {
    if let Some(restore) = session.maximize.restore(&record.surface) {
        return restore.geometry;
    }
    let location = session
        .fullscreen
        .restore_location(&record.surface)
        .map_or(record.geometry.loc, |(location, _)| location);
    Rectangle::new(location, crate::window::clip::shown_size(&record.window))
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
