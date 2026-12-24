//! Giving several windows new sizes in one go.
//!
//! Apps answer a new size in their own time. The new contents of those that
//! answer first are held back until all have, and then every window shows its
//! new size in the same frame, so tiles never overlap or come apart. An app
//! that does not answer is waited for only briefly.

use std::time::Duration;

use calloop::timer::{TimeoutAction, Timer};
use calloop::{LoopHandle, RegistrationToken};
use halley_core::field::WindowId;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, Resource};
use smithay::utils::{Logical, Rectangle, Serial};
use smithay::wayland::compositor::{Barrier, CompositorHandler, add_blocker, with_states};
use smithay::wayland::shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData};

use super::super::travel::{self, LocalRect};
use super::super::{Session, SessionDriver};
use crate::window::records::WindowRecord;
use crate::window::tilings::Place;

/// How long all windows wait for an app that does not answer.
const PATIENCE: Duration = Duration::from_millis(200);

/// Changes the apps have been asked for and not yet answered.
pub(in crate::session) struct Changes<D: SessionDriver> {
    handle: LoopHandle<'static, Session<D>>,
    changes: Vec<Change>,
}

impl<D: SessionDriver> Changes<D> {
    pub(in crate::session) fn new(handle: LoopHandle<'static, Session<D>>) -> Self {
        Self {
            handle,
            changes: Vec::new(),
        }
    }

    pub(super) fn under_way(&self, place: &Place) -> bool {
        self.changes.iter().any(|change| change.place == *place)
    }

    fn take(&mut self, place: &Place) -> Option<Change> {
        let index = self
            .changes
            .iter()
            .position(|change| change.place == *place)?;
        let change = self.changes.swap_remove(index);
        if let Some(alarm) = change.alarm {
            self.handle.remove(alarm);
        }
        Some(change)
    }
}

/// Where a window's contents go.
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub id: WindowId,
    pub client: Rectangle<i32, Logical>,
}

struct Change {
    place: Place,
    targets: Vec<Target>,
    waiting: Vec<(WlSurface, Serial)>,
    /// New contents held back until everyone is ready.
    held: Vec<(Client, Barrier)>,
    alarm: Option<RegistrationToken>,
    glide: bool,
}

/// Put windows of one place somewhere else. A change still under way there is
/// finished first.
pub(super) fn start<D: SessionDriver>(
    session: &mut Session<D>,
    place: &Place,
    targets: Vec<Target>,
    glide: bool,
) {
    if let Some(change) = session.tile_changes.take(place) {
        finish(session, change);
    }
    let waiting = targets
        .iter()
        .filter_map(|target| ask(session, *target))
        .collect::<Vec<_>>();
    let mut change = Change {
        place: place.clone(),
        targets,
        waiting,
        held: Vec::new(),
        alarm: None,
        glide,
    };
    if change.waiting.is_empty() {
        finish(session, change);
        return;
    }
    let key = place.clone();
    let alarm = session.tile_changes.handle.insert_source(
        Timer::from_duration(PATIENCE),
        move |_, _, session| {
            if let Some(index) = session
                .tile_changes
                .changes
                .iter()
                .position(|change| change.place == key)
            {
                // Not through `take`, since this is its alarm, which ends by
                // itself.
                let change = session.tile_changes.changes.swap_remove(index);
                finish(session, change);
            }
            TimeoutAction::Drop
        },
    );
    match alarm {
        Ok(token) => {
            change.alarm = Some(token);
            session.tile_changes.changes.push(change);
        }
        // Without an alarm an app could hold the others up for good.
        Err(_) => finish(session, change),
    }
}

/// Tell an app whether it is a tile, so that it draws no shadow or rounded
/// corners of its own and fills its size exactly.
pub(in crate::session) fn set_tiled(toplevel: &ToplevelSurface, tiled: bool) {
    toplevel.with_pending_state(|state| {
        for side in [
            State::TiledLeft,
            State::TiledRight,
            State::TiledTop,
            State::TiledBottom,
        ] {
            if tiled {
                state.states.set(side);
            } else {
                state.states.unset(side);
            }
        }
    });
}

/// Ask an app for a size. Returns what to wait for.
fn ask<D: SessionDriver>(session: &Session<D>, target: Target) -> Option<(WlSurface, Serial)> {
    let record = session.windows.record(target.id)?;
    // X11 has no such answer to wait for, so it is only told at the end.
    let toplevel = record.window.toplevel()?;
    set_tiled(toplevel, super::is_tile(session, target.id));
    toplevel.with_pending_state(|state| state.size = Some(target.client.size));
    let serial = toplevel.send_pending_configure()?;
    // A window that is out of sight may not answer until it shows.
    (record.shown() && record.window.geometry().size != target.client.size)
        .then(|| (record.surface.clone(), serial))
}

/// Runs before a surface shows new contents. Holds back an app's answer until
/// the others have answered.
pub(in crate::session) fn before_commit<D: SessionDriver>(
    session: &mut Session<D>,
    surface: &WlSurface,
) {
    let Some(change) = session
        .tile_changes
        .changes
        .iter_mut()
        .find(|change| change.waiting.iter().any(|(waiting, _)| waiting == surface))
    else {
        return;
    };
    let answered = with_states(surface, |states| {
        let data = states.data_map.get::<XdgToplevelSurfaceData>()?;
        data.lock().ok()?.last_acked.as_ref().map(|ack| ack.serial)
    });
    let Some(answered) = answered else {
        return;
    };
    let before = change.waiting.len();
    change
        .waiting
        .retain(|(waiting, serial)| waiting != surface || !answered.is_no_older_than(serial));
    if change.waiting.len() == before {
        return;
    }
    if let Some(client) = surface.client() {
        let barrier = Barrier::new(false);
        add_blocker(surface, barrier.clone());
        change.held.push((client, barrier));
    }
    if change.waiting.is_empty() {
        let place = change.place.clone();
        // Not from inside the commit itself.
        session.tile_changes.handle.insert_idle(move |session| {
            let ready = session
                .tile_changes
                .changes
                .iter()
                .any(|change| change.place == place && change.waiting.is_empty());
            if ready && let Some(change) = session.tile_changes.take(&place) {
                finish(session, change);
            }
        });
    }
}

/// An app that closed no longer answers.
pub(super) fn forget<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let mut ready = Vec::new();
    for change in &mut session.tile_changes.changes {
        let before = change.waiting.len();
        change.waiting.retain(|(waiting, _)| waiting != surface);
        if change.waiting.is_empty() && before > 0 {
            ready.push(change.place.clone());
        }
    }
    for place in ready {
        if let Some(change) = session.tile_changes.take(&place) {
            finish(session, change);
        }
    }
}

fn finish<D: SessionDriver>(session: &mut Session<D>, change: Change) {
    let now = crate::frame_clock::monotonic_now();
    for target in &change.targets {
        // It may have left, or been taken hold of, since it was asked.
        let Some(record) = session
            .windows
            .record(target.id)
            .filter(|record| {
                super::place_of(session, record).as_ref() == Some(&change.place)
                    && super::at_ease(session, record)
            })
            .cloned()
        else {
            continue;
        };
        settle(session, &record, target.client, change.glide, now);
    }
    for (_, barrier) in &change.held {
        barrier.signal();
    }
    let display = session.wayland.display_handle.clone();
    for (client, _) in change.held {
        session
            .client_compositor_state(&client)
            .blocker_cleared(session, &display);
    }
    session.request_redraw();
}

/// Put a window where it belongs, with its dialogs.
fn settle<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    target: Rectangle<i32, Logical>,
    glide: bool,
    now: Duration,
) {
    let middle = |rect: Rectangle<i32, Logical>| rect.loc + rect.size.downscale(2).to_point();
    let own = Rectangle::new(record.geometry.loc, record.window.geometry().size);
    let shift = middle(target) - middle(own);
    let dialogs = travel::family(session, record.id)
        .filter(|(root, _)| *root == record.id)
        .map(|(_, family)| family)
        .unwrap_or_default();
    move_to(session, record, target, glide, now);
    for id in dialogs.into_iter().filter(|id| *id != record.id) {
        let Some(dialog) = session
            .windows
            .record(id)
            .filter(|dialog| super::at_ease(session, dialog))
            .cloned()
        else {
            continue;
        };
        let place = Rectangle::new(dialog.geometry.loc + shift, dialog.window.geometry().size);
        move_to(session, &dialog, place, glide, now);
    }
}

fn move_to<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    target: Rectangle<i32, Logical>,
    glide: bool,
    now: Duration,
) {
    if !record.shown() {
        if crate::xwayland::is_x11(&record.window) {
            crate::xwayland::configure_window(session, &record.window, target);
        }
        session
            .windows
            .place_offstage(record.id, &record.output, target.loc);
        return;
    }
    let same = record.geometry.loc == target.loc && record.window.geometry().size == target.size;
    let from = (glide && !same && !session.window_animations.is_opening(&record.surface, now))
        .then(|| on_screen(session, record, now))
        .flatten();
    if crate::xwayland::is_x11(&record.window) {
        session.xwayland.forget_opening_placement(&record.window);
        crate::xwayland::configure_window(session, &record.window, target);
    }
    session
        .wayland
        .space
        .relocate_element(&record.window, target.loc);
    session.windows.sync_from_space(&session.wayland.space);
    if let Some(from) = from {
        let motion = crate::animation::motion(
            session.settings.tiling.duration_ms,
            session.settings.animations.enabled,
        );
        session
            .window_animations
            .land(record.surface.clone(), now, from, motion);
    }
}

/// Where a window's contents are on its monitor now, at their full size.
fn on_screen<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    now: Duration,
) -> Option<LocalRect> {
    let output = travel::output_named(session, &record.output)?;
    super::super::presented_window_rect(session, &record.window, &output, now)
}
