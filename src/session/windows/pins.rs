//! Pinned windows: they belong to the monitor instead of the Field.
//!
//! A pinned window is in the `Space` where it is on screen, as if the view of
//! its monitor were at rest, and [`OutputCameras::view_of`] shows it through
//! that view. It is on whichever workspace shows and in a layer of its own above
//! every other window. A window and its dialogs are pinned as one.
//!
//! A fullscreen or maximized window covers one workspace, pinned or not. It is
//! back in its place on the monitor once it is an ordinary window again.
//!
//! [`OutputCameras::view_of`]: crate::presentation::camera::OutputCameras::view_of

use std::time::Duration;

use halley_core::field::WindowId;
use smithay::output::Output;
use smithay::utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Size};

use super::resizing::{self, Target};
use super::{Session, SessionDriver, travel};
use crate::window::records::WindowRecord;

pub(crate) fn is_pinned(record: &WindowRecord) -> bool {
    crate::wayland::window_pinned(&record.window)
}

/// Whether a window stays on screen when its monitor shows another workspace.
pub(super) fn stays<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> bool {
    is_pinned(record)
        && record.attached
        && record.shown()
        && !session.fullscreen.is_fullscreen_or_pending(&record.surface)
        && !session.maximize.is_maximized_or_pending(&record.surface)
}

/// Pin the focused window of a monitor with its dialogs, or let it go.
pub(super) fn toggle_focused<D: SessionDriver>(session: &mut Session<D>, output: Option<&str>) {
    let focused = super::focused_window_record(session, output);
    if let Some(record) = focused.filter(WindowRecord::shown) {
        let pinned = !is_pinned(&record);
        set_pinned(session, record.id, pinned);
    }
}

/// Pin a window with its dialogs, or let it go. It stays where it is seen.
pub(super) fn set_pinned<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    pinned: bool,
) -> bool {
    if !travel::allowed(session) {
        return false;
    }
    let now = crate::frame_clock::monotonic_now();
    session.windows.sync_from_space(&session.wayland.space);
    let Some((root, family)) = travel::family(session, id) else {
        return false;
    };
    let Some(record) = session
        .windows
        .record(root)
        .filter(|it| it.shown())
        .cloned()
    else {
        return false;
    };
    let Some(output) = travel::output_named(session, &record.output) else {
        return false;
    };
    // Where each is seen, before anything changes.
    let seen = family
        .iter()
        .filter_map(|id| {
            let record = session.windows.record(*id)?.clone();
            let rect = super::presented_window_rect(session, &record.window, &output, now)?;
            Some((record, rect))
        })
        .collect::<Vec<_>>();
    if pinned {
        // One that is pinned out of sight would seem to vanish.
        show(session, &output.name());
    }
    let floating = session
        .tilings
        .floating(root)
        .and_then(|floating| floating.size);
    super::tiling::release(session, root);
    for (record, _) in &seen {
        super::end_presentation_now(session, record);
        resizing::let_go(session, &record.surface);
        session.window_animations.cancel_move(&record.surface);
        if let Some(record) = session.windows.record_mut(record.id) {
            record.brought = None;
        }
        crate::wayland::set_window_pinned(&record.window, pinned);
    }
    session.sync_fullscreen_camera(&output, now);
    session.windows.sync_from_space(&session.wayland.space);

    let motion = crate::animation::motion(
        session.settings.animations.window_move.motion,
        session.settings.animations.enabled && session.settings.animations.window_move.enabled,
    );
    for (record, from) in seen {
        let size = record.window.geometry().size;
        let wanted = floating.filter(|_| record.id == root).unwrap_or(size);
        let middle = from.loc + from.size.downscale(2).to_point();
        let Some(middle) = place_seen_at(session, &record, &output, middle.to_logical(1)) else {
            continue;
        };
        let around = |size: Size<i32, Logical>| {
            let client = Rectangle::new(middle - size.downscale(2).to_point(), size);
            if pinned {
                on_monitor(session, &record, &output, client)
            } else {
                client
            }
        };
        let (place, target) = (around(size), around(wanted));
        relocate(session, &record, place);
        session
            .window_animations
            .land(record.surface.clone(), now, from, motion);
        if size != wanted
            && let Some(workspace) = super::tiling::place_of(session, &record)
        {
            let target = Target {
                id: record.id,
                client: target,
                opens_there: false,
            };
            resizing::start(session, &workspace, vec![target], Some(motion));
        }
    }
    session.windows.sync_from_space(&session.wayland.space);
    travel::settle(session);
    true
}

fn relocate<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    client: Rectangle<i32, Logical>,
) {
    session
        .wayland
        .space
        .relocate_element(&record.window, client.loc);
    if crate::xwayland::is_x11(&record.window) {
        crate::xwayland::configure_window(session, &record.window, client);
    }
}

/// The place in the `Space` that shows at `point` on a monitor for a window.
fn place_seen_at<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    point: Point<i32, Logical>,
) -> Option<Point<i32, Logical>> {
    let geometry = session.wayland.space.output_geometry(output)?;
    let camera = session.cameras.camera_of(&output.name(), &record.window)?;
    let at = (geometry.loc + point).to_f64();
    let world = crate::input::grab::screen_to_world_on_output((at.x, at.y), &camera, geometry);
    Some((world.x.round() as i32, world.y.round() as i32).into())
}

/// Move a window's client area so that its frame is on the free part of a
/// monitor, the titlebar first if it does not fit.
fn on_monitor<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    client: Rectangle<i32, Logical>,
) -> Rectangle<i32, Logical> {
    let mut free = smithay::desktop::layer_map_for_output(output).non_exclusive_zone();
    free.loc += travel::origin_of(session, output);
    let frame = crate::titlebar::outer_rect_for_client(
        &record.window,
        client,
        &session.settings.decorations,
        &session.settings.font,
    );
    Rectangle::new(client.loc + shift_into(frame, free), client.size)
}

fn shift_into(
    frame: Rectangle<i32, Logical>,
    free: Rectangle<i32, Logical>,
) -> Point<i32, Logical> {
    let axis =
        |at: i32, length: i32, from: i32, room: i32| at.min(from + room - length).max(from) - at;
    (
        axis(frame.loc.x, frame.size.w, free.loc.x, free.size.w),
        axis(frame.loc.y, frame.size.h, free.loc.y, free.size.h),
    )
        .into()
}

/// Keep a pinned window on a monitor it has just come to, which may be smaller
/// than the one before.
pub(super) fn arrived_on<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    output: &Output,
) {
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    if !stays(session, &record) {
        return;
    }
    let Some(client) = session.wayland.space.element_geometry(&record.window) else {
        return;
    };
    let place = on_monitor(session, &record, output, client);
    if place.loc != client.loc {
        relocate(session, &record, place);
        session.windows.sync_from_space(&session.wayland.space);
    }
}

/// A dialog that opens for a pinned window is pinned over the middle of it.
/// Returns whether it is hidden with it.
pub(super) fn adopt_dialog<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    let parent = crate::window::stacking::parent_window_from(
        session.windows.records().map(|record| &record.window),
        &record.window,
    )
    .and_then(|parent| {
        session
            .windows
            .records()
            .find(|record| record.window == parent && is_pinned(record))
    })
    .cloned();
    let Some(parent) = parent.filter(|_| !is_pinned(&record)) else {
        return false;
    };
    let Some(output) = travel::output_named(session, &parent.output) else {
        return false;
    };
    crate::wayland::set_window_pinned(&record.window, true);
    super::placement::set_output(session, id, &output);
    let size = record.window.geometry().size;
    let middle = parent.geometry.loc + parent.geometry.size.downscale(2).to_point();
    let client = Rectangle::new(middle - size.downscale(2).to_point(), size);
    let client = on_monitor(session, &record, &output, client);
    relocate(session, &record, client);
    session.windows.sync_from_space(&session.wayland.space);
    if parent.tucked
        && let Some(member) = session.windows.record_mut(id)
    {
        // It waits with its window, and the count in the corner says so.
        member.tucked = true;
        member.urgent = true;
        crate::wayland::set_window_hidden(&record.window, true);
    }
    parent.tucked
}

/// Where a window is in the Field as it is seen now. That is where it is,
/// except for a pinned one.
pub(super) fn in_field<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    rect: Rectangle<i32, Logical>,
) -> Rectangle<i32, Logical> {
    let seen_at = || {
        let output = travel::output_named(session, &record.output)?;
        let geometry = session.wayland.space.output_geometry(&output)?;
        let camera = session.cameras.get(&record.output)?;
        let at = |point: Point<i32, Logical>| {
            let point = point.to_f64();
            let world =
                crate::input::grab::screen_to_world_on_output((point.x, point.y), camera, geometry);
            Point::<i32, Logical>::from((world.x.round() as i32, world.y.round() as i32))
        };
        Some(Rectangle::from_extremities(
            at(rect.loc),
            at(rect.loc + rect.size.to_point()),
        ))
    };
    if is_pinned(record) {
        seen_at().unwrap_or(rect)
    } else {
        rect
    }
}

/// Bring the pinned windows of a monitor up to date with whether they are
/// hidden, which a fullscreen window decides too. Returns whether any is still
/// fading.
pub(super) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    update(session, output, now);
    session.window_animations.end_fades(now)
}

fn update<D: SessionDriver>(session: &mut Session<D>, output: &Output, now: Duration) {
    let name = output.name();
    let fullscreen = session.fullscreen.presents_immersive_on_output(output);
    let chosen = !session.shell.pins.set_fullscreen(&name, fullscreen) && !fullscreen;
    if !session
        .windows
        .records()
        .any(|record| record.output == name && is_pinned(record))
    {
        // The next one pinned here is there to be seen.
        session.shell.pins.forget_output(&name);
        return;
    }
    let hidden = session.shell.pins.hidden(&name);
    let changed = session
        .windows
        .records()
        .filter(|record| record.output == name && record.attached)
        // One that covers the monitor itself is no pin to hide.
        // Nor is one that is on its way back from that.
        .map(|record| {
            let hides = hidden
                && stays(session, record)
                && !session.fullscreen.has_presentation(&record.surface, now);
            (record.id, record.tucked, hides)
        })
        .filter(|(_, before, after)| before != after)
        .map(|(id, _, after)| (id, after))
        .collect::<Vec<_>>();
    if changed.is_empty() {
        return;
    }
    for (id, tucked) in &changed {
        fade(session, *id, output, *tucked, chosen, now);
        if let Some(record) = session.windows.record_mut(*id) {
            record.tucked = *tucked;
            crate::wayland::set_window_hidden(&record.window, *tucked);
        }
    }
    let lost_focus = session
        .windows
        .focused()
        .is_some_and(|id| changed.contains(&(id, true)));
    if lost_focus {
        // What covers the monitor is what the user looks at now.
        let covering = travel::covering_on(session, output)
            .and_then(|id| session.windows.record(id))
            .map(|record| record.window.clone());
        match covering {
            Some(window) => {
                super::focus_window(session, &window, SERIAL_COUNTER.next_serial());
            }
            None => super::focus_last_on_output(session, output),
        }
    }
    travel::settle(session);
}

fn set_hidden<D: SessionDriver>(session: &mut Session<D>, output: &str, hidden: bool) {
    let Some(output) = travel::output_named(session, output) else {
        return;
    };
    let now = crate::frame_clock::monotonic_now();
    update(session, &output, now);
    session.shell.pins.set_hidden(&output.name(), hidden);
    update(session, &output, now);
}

/// Start a pin on its way out, or back. Its dialogs go the same way.
fn fade<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    output: &Output,
    leaves: bool,
    chosen: bool,
    now: Duration,
) {
    let Some(surface) = session.windows.record(id).map(|it| it.surface.clone()) else {
        return;
    };
    let root = travel::family(session, id).map_or(id, |(root, _)| root);
    let rect = session
        .windows
        .record(root)
        .and_then(|root| super::presented_window_rect(session, &root.window, output, now));
    let Some(rect) = rect else {
        return;
    };
    let away = crate::animation::way_out(
        rect,
        crate::render::output_physical_size(output),
        session.settings.animations.pins.distance,
    );
    let config = session.settings.animations.pins;
    let motion = if config.enabled {
        config.motion
    } else {
        halley_config::AnimationMotion::IMMEDIATE
    };
    let way = crate::animation::Way {
        motion,
        away,
        scale: 1.0,
        counts: chosen,
    };
    session.window_animations.fade(surface, now, leaves, way);
}

/// Hide the pinned windows of a monitor, or show them again. Over a fullscreen
/// window that lasts until it is gone.
pub(super) fn toggle_hidden<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if travel::allowed(session) {
        let hidden = session.shell.pins.hidden(output);
        set_hidden(session, output, !hidden);
    }
}

/// Show or hide the pinned windows of a monitor, or whichever they are not.
pub(super) fn set_shown<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    shown: Option<bool>,
) {
    let hidden = session.shell.pins.hidden(output);
    if shown != Some(!hidden) {
        toggle_hidden(session, output);
    }
}

/// Show the pinned windows of a monitor if they are hidden.
fn show<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if session.shell.pins.hidden(output) {
        set_hidden(session, output, false);
    }
}

/// A hidden pin that gets focus shows itself, and the others with it.
pub(super) fn before_focus<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    let hidden_on = session
        .windows
        .record(id)
        .filter(|record| record.tucked)
        .map(|record| record.output.clone());
    if let Some(output) = hidden_on {
        show(session, &output);
    }
}

/// A click or a tap on the sign shows the pins again. Returns whether it was
/// on it.
pub(super) fn press<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
) -> bool {
    let Some(output) = sign_at(session, position) else {
        return false;
    };
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    show(session, &output.name());
    true
}

/// The monitor whose sign that pins are hidden is under a point on screen.
pub(super) fn sign_at<D: SessionDriver>(
    session: &Session<D>,
    position: Point<f64, Logical>,
) -> Option<Output> {
    let output = session
        .wayland
        .space
        .output_under(position)
        .next()
        .cloned()?;
    let local = super::carry::usable_point(session, &output, position)?;
    if session.fullscreen.presents_immersive_on_output(&output) {
        return None;
    }
    let sign = sign_on(session, &output)?;
    sign.rect.to_f64().contains(local).then_some(output)
}

/// The sign that pins are hidden on a monitor, once it has faded in.
pub(super) fn sign_on<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
) -> Option<crate::shell::pins::Sign> {
    crate::shell::pins::sign(
        &session.windows,
        &session.settings.field.pins,
        session.settings.font.size,
        output,
        |record| if record.tucked { 1.0 } else { 0.0 },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pinned_window_is_moved_onto_the_monitor() {
        let rect = |x, y, w, h| Rectangle::<i32, Logical>::new((x, y).into(), (w, h).into());
        let free = rect(1000, 40, 1920, 1040);
        let shift = |frame| shift_into(frame, free);
        assert_eq!(shift(rect(1200, 100, 800, 600)), Point::from((0, 0)));
        assert_eq!(shift(rect(900, 0, 800, 600)), Point::from((100, 40)));
        assert_eq!(shift(rect(2500, 900, 800, 600)), Point::from((-380, -420)));
        // Too large: the titlebar counts.
        assert_eq!(
            shift(rect(1100, -500, 2000, 2000)),
            Point::from((-100, 540))
        );
    }
}
