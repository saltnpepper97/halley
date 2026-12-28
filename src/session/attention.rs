//! The icons for windows out of sight that ask for attention: which windows get
//! one, and what a click on it does.

use std::time::Duration;

use halley_core::field::WindowId;
use smithay::output::Output;
use smithay::utils::{Logical, Physical, Point};

use super::travel::{family, output_named};
use super::{Session, SessionDriver};
use crate::shell::attention::{Arrangement, Call, Place};
use crate::shell::browse::search;

/// Bring the icons of a monitor up to date. They are on the one in use, and
/// never over a fullscreen window. Returns whether they are still moving.
pub(super) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    let name = output.name();
    if !session.settings.attention.enabled
        || session.fullscreen.presents_immersive_on_output(output)
    {
        session.shell.attention.clear(&name);
        return false;
    }
    let in_use = crate::wayland::focus::selected_output(&session.wayland) == Some(output);
    let calls = if in_use {
        calls(session, now)
    } else {
        Vec::new()
    };
    if calls.is_empty() && session.shell.attention.is_empty(&name) {
        return false;
    }
    let config = &session.settings.attention;
    let signs = [
        super::pins::sign_on(session, output).map(|sign| sign.rect.size.w),
        session.shell.tiling.behind.width(&name),
    ];
    let place = Place::beside(
        signs.iter().flatten().map(|width| width + config.gap).sum(),
        &session.settings.field.pins,
        session.settings.font.size,
        output,
    );
    let pointer = pointer_on(session, output, session.pointer.position().into());
    let animate = session.settings.animations.enabled;
    session.shell.attention.arrange(
        &name,
        Arrangement {
            calls,
            place,
            pointer,
            config,
            animate,
            now,
        },
    )
}

/// Every window that asks for attention and is not in sight on its monitor, by
/// who asked first. Windows in the drawer and hidden pins have signs of their
/// own. A window and its dialogs count as one.
fn calls<D: SessionDriver>(session: &mut Session<D>, now: Duration) -> Vec<Call> {
    let length = session.settings.attention.title_length as usize;
    let mut asking = Vec::new();
    let mut calls = Vec::new();
    for record in session.windows.records() {
        if !record.urgent
            || record.waved
            || record.tucked
            || crate::window::closing::pending(&record.window)
        {
            continue;
        }
        let Some((root, members)) = family(session, record.id) else {
            continue;
        };
        if asking.contains(&root) {
            continue;
        }
        asking.push(root);
        let seen = output_named(session, &record.output).is_some_and(|output| {
            members
                .iter()
                .any(|id| super::browse::in_view(session, *id, &output, now))
        });
        if seen {
            continue;
        }
        let title = record.title.trim();
        calls.push(Call {
            id: root,
            app: record.app_id.clone(),
            title: search::shorten(title, length),
        });
    }
    session.shell.attention.in_order(&mut calls, &asking);
    calls
}

/// The mouse or a finger in a monitor's own pixels, while the icons may use it.
fn pointer_on<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    position: Point<f64, Logical>,
) -> Option<Point<f64, Physical>> {
    if session.fullscreen.presents_immersive_on_output(output) {
        return None;
    }
    super::carry::usable_point(session, output, position)
}

/// The window whose icon is at a place on screen.
pub(super) fn sign_at<D: SessionDriver>(
    session: &Session<D>,
    position: Point<f64, Logical>,
) -> Option<WindowId> {
    let output = session.wayland.space.output_under(position).next()?;
    let name = output.name();
    if session.shell.attention.is_empty(&name) {
        return None;
    }
    let at = pointer_on(session, output, position)?;
    let now = crate::frame_clock::monotonic_now();
    session.shell.attention.hit(&name, at, now)
}

/// The mouse moved. Going onto an icon or off it needs a frame.
pub(super) fn pointer_moved<D: SessionDriver>(session: &mut Session<D>) {
    let position = session.pointer.position().into();
    let before = session
        .wayland
        .space
        .outputs()
        .find_map(|output| session.shell.attention.under(&output.name()));
    if sign_at(session, position) != before {
        session.request_redraw();
    }
}

/// A click or a tap on an icon goes to its window. Returns whether it was on
/// one.
pub(super) fn go<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
) -> bool {
    let Some(root) = sign_at(session, position) else {
        return false;
    };
    // A dialog can be the one that asked.
    let id = asking(session, root).first().copied().unwrap_or(root);
    let center = !session
        .windows
        .record(id)
        .is_some_and(super::pins::is_pinned);
    super::activate_window(session, id, center);
    session.request_redraw();
    true
}

/// A click with the other button takes an icon away, until its window asks
/// again. Returns whether it was on one.
pub(super) fn wave_away<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
) -> bool {
    let Some(root) = sign_at(session, position) else {
        return false;
    };
    for id in asking(session, root) {
        if let Some(record) = session.windows.record_mut(id) {
            record.waved = true;
        }
    }
    session.request_redraw();
    true
}

/// The windows that ask for attention, of one and its dialogs.
fn asking<D: SessionDriver>(session: &Session<D>, root: WindowId) -> Vec<WindowId> {
    let mut members = family(session, root).map_or_else(Vec::new, |(_, members)| members);
    members.retain(|id| {
        let record = session.windows.record(*id);
        record.is_some_and(|record| record.urgent && !record.waved)
    });
    members
}
