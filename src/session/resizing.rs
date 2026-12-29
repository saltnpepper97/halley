//! Giving windows new sizes, one or several in one go.
//!
//! Apps answer a new size in their own time. The new contents of those that
//! answer first are held back until all have, and then every window shows its
//! new size in the same frame, so that tiles never overlap or come
//! apart. An app that does not answer is waited for only briefly.
//!
//! What the user sees does not wait: the windows set off at once with the
//! contents they have, and get their new ones on the way.

use std::time::Duration;

use calloop::timer::{TimeoutAction, Timer};
use calloop::{LoopHandle, RegistrationToken};
use halley_config::AnimationMotion;
use halley_core::field::WindowId;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, Resource};
use smithay::utils::{Logical, Rectangle, Serial};
use smithay::wayland::compositor::{Barrier, CompositorHandler, add_blocker, with_states};
use smithay::wayland::shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData};

use super::tiling::{at_ease, is_tile, place_of};
use super::travel::{self, LocalRect};
use super::{Session, SessionDriver};
use crate::window::records::WindowRecord;
use crate::window::tilings::Place;

/// How long all windows wait for an app that does not answer.
const PATIENCE: Duration = Duration::from_millis(200);

/// Resizes the apps have been asked for and not yet answered.
pub(super) struct Resizes<D: SessionDriver> {
    handle: LoopHandle<'static, Session<D>>,
    changes: Vec<Change>,
}

impl<D: SessionDriver> Resizes<D> {
    pub(super) fn new(handle: LoopHandle<'static, Session<D>>) -> Self {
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
    /// It opens in this very place, so its opening is all there is to see.
    pub opens_there: bool,
}

struct Change {
    place: Place,
    moves: Vec<Target>,
    waiting: Vec<(WlSurface, Serial)>,
    /// New contents held back until everyone is ready.
    held: Vec<(Client, Barrier)>,
    alarm: Option<RegistrationToken>,
    motion: Option<AnimationMotion>,
}

/// Put windows of one place somewhere else. A change still under way there is
/// finished first. `motion` is how they get there; without one they are there at
/// once.
pub(super) fn start<D: SessionDriver>(
    session: &mut Session<D>,
    place: &Place,
    targets: Vec<Target>,
    motion: Option<AnimationMotion>,
) {
    let now = crate::frame_clock::monotonic_now();
    let moves = with_dialogs(session, &targets);
    let from = moves
        .iter()
        .filter(|_| motion.is_some())
        .filter_map(|go| Some((*go, on_screen(session, go.id, now)?)))
        .collect::<Vec<_>>();
    if let Some(change) = session.resizes.take(place) {
        finish(session, change);
    }
    if let Some(motion) = motion {
        set_off(session, from, motion, now);
    }
    let waiting = targets
        .iter()
        .filter_map(|target| ask(session, *target))
        .collect::<Vec<_>>();
    let mut change = Change {
        place: place.clone(),
        moves,
        waiting,
        held: Vec::new(),
        alarm: None,
        motion,
    };
    if change.waiting.is_empty() {
        finish(session, change);
        return;
    }
    let key = place.clone();
    let alarm = session.resizes.handle.insert_source(
        Timer::from_duration(PATIENCE),
        move |_, _, session| {
            if let Some(index) = session
                .resizes
                .changes
                .iter()
                .position(|change| change.place == key)
            {
                // Not through `take`, since this is its alarm, which ends by
                // itself.
                let change = session.resizes.changes.swap_remove(index);
                finish(session, change);
            }
            TimeoutAction::Drop
        },
    );
    match alarm {
        Ok(token) => {
            change.alarm = Some(token);
            session.resizes.changes.push(change);
        }
        // Without an alarm an app could hold the others up for good.
        Err(_) => finish(session, change),
    }
}

/// Give a window its size and place at once, without waiting for its app or
/// showing how it gets there. Its dialogs keep their place over it.
pub(super) fn at_once<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    client: Rectangle<i32, Logical>,
) {
    let target = Target {
        id,
        client,
        opens_there: false,
    };
    let moves = with_dialogs(session, &[target]);
    let _ = ask(session, target);
    for go in moves {
        if let Some(record) = session.windows.record(go.id).cloned() {
            put(session, &record, go.client);
        }
    }
}

/// Tell an app whether it is a tile, so that it draws no shadow or rounded
/// corners of its own and fills its size exactly.
pub(super) fn set_tiled(toplevel: &ToplevelSurface, tiled: bool) {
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
    set_tiled(toplevel, is_tile(session, target.id));
    toplevel.with_pending_state(|state| state.size = Some(target.client.size));
    let serial = toplevel.send_pending_configure()?;
    // A window that is out of sight may not answer until it shows.
    (record.shown() && record.window.geometry().size != target.client.size)
        .then(|| (record.surface.clone(), serial))
}

/// Runs before a surface shows new contents. Holds back an app's answer until
/// the others have answered.
pub(super) fn before_commit<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let Some(change) = session
        .resizes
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
        session.resizes.handle.insert_idle(move |session| {
            let ready = session
                .resizes
                .changes
                .iter()
                .any(|change| change.place == place && change.waiting.is_empty());
            if ready && let Some(change) = session.resizes.take(&place) {
                finish(session, change);
            }
        });
    }
}

/// Where a window is being put, until its app has answered.
pub(super) fn destination<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
) -> Option<Rectangle<i32, Logical>> {
    let mut moves = session.resizes.changes.iter().flat_map(|it| &it.moves);
    moves.find(|go| go.id == id).map(|go| go.client)
}

/// Something else decides where a window is from now on.
pub(super) fn let_go<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let Some(id) = session.windows.id_for_surface(surface) else {
        return;
    };
    let mut going = false;
    for change in &mut session.resizes.changes {
        let before = change.moves.len();
        change.moves.retain(|go| go.id != id);
        going |= change.moves.len() != before;
    }
    if going {
        session.window_animations.arrived(surface, true);
    }
}

/// An app that closed no longer answers.
pub(super) fn forget<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let mut ready = Vec::new();
    for change in &mut session.resizes.changes {
        let before = change.waiting.len();
        change.waiting.retain(|(waiting, _)| waiting != surface);
        if change.waiting.is_empty() && before > 0 {
            ready.push(change.place.clone());
        }
    }
    for place in ready {
        if let Some(change) = session.resizes.take(&place) {
            finish(session, change);
        }
    }
}

/// The windows that go somewhere, with their dialogs, which keep their place
/// over them.
fn with_dialogs<D: SessionDriver>(session: &Session<D>, targets: &[Target]) -> Vec<Target> {
    let middle = |rect: Rectangle<i32, Logical>| rect.loc + rect.size.downscale(2).to_point();
    let own =
        |record: &WindowRecord| Rectangle::new(record.geometry.loc, record.window.geometry().size);
    let mut moves = Vec::new();
    for target in targets {
        let Some(record) = session.windows.record(target.id) else {
            continue;
        };
        moves.push(*target);
        let shift = middle(target.client) - middle(own(record));
        let dialogs = travel::family(session, target.id)
            .filter(|(root, _)| *root == target.id)
            .map(|(_, family)| family)
            .unwrap_or_default();
        for id in dialogs.into_iter().filter(|id| *id != target.id) {
            if let Some(dialog) = session.windows.record(id) {
                let mut client = own(dialog);
                client.loc += shift;
                moves.push(Target {
                    id,
                    client,
                    opens_there: false,
                });
            }
        }
    }
    moves
}

/// A window that something else was moving goes on from where it was on screen.
pub(super) fn go_on_from<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    shown: LocalRect,
    motion: Option<AnimationMotion>,
    now: Duration,
) {
    let Some(motion) = motion.filter(|_| on_screen(session, id, now) != Some(shown)) else {
        return;
    };
    if let Some(record) = session.windows.record(id) {
        let place = Rectangle::new(record.geometry.loc, record.window.geometry().size);
        let surface = record.surface.clone();
        session
            .window_animations
            .land_ahead(surface.clone(), now, shown, place, motion);
        session.window_animations.arrived(&surface, true);
    }
}

/// Show windows on their way from where they are on screen.
fn set_off<D: SessionDriver>(
    session: &mut Session<D>,
    from: Vec<(Target, LocalRect)>,
    motion: AnimationMotion,
    now: Duration,
) {
    for (go, from) in from {
        let Some(record) = session.windows.record(go.id) else {
            continue;
        };
        let same =
            record.geometry.loc == go.client.loc && record.window.geometry().size == go.client.size;
        let opens = go.opens_there && session.window_animations.is_opening(&record.surface, now);
        if !same && !opens {
            let surface = record.surface.clone();
            session
                .window_animations
                .land_ahead(surface, now, from, go.client, motion);
        }
    }
}

fn finish<D: SessionDriver>(session: &mut Session<D>, change: Change) {
    for go in &change.moves {
        let Some(record) = session.windows.record(go.id).cloned() else {
            continue;
        };
        // It may have left, or been taken hold of, since it was asked.
        if place_of(session, &record).as_ref() == Some(&change.place) && at_ease(session, &record) {
            // Of one that opened too big only a part showed, which its new
            // contents replace.
            if let Some(motion) = change.motion
                && record.shown()
                && !session.tilings.too_big.contains(&record.id)
                && record.window.geometry().size != go.client.size
            {
                keep_contents(session, &record, motion);
            }
            put(session, &record, go.client);
            let late = crate::xwayland::is_x11(&record.window)
                || change
                    .waiting
                    .iter()
                    .any(|(surface, _)| *surface == record.surface);
            session.window_animations.arrived(&record.surface, !late);
        } else {
            session.window_animations.arrived(&record.surface, true);
        }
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

/// Keep what an app shows at its old size, to fade out over its new contents.
fn keep_contents<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    motion: AnimationMotion,
) {
    let now = crate::frame_clock::monotonic_now();
    let fades = &mut session.render.content_fades;
    let kept = session
        .driver
        .with_renderer(|renderer| fades.capture(renderer, &record.window, motion, now));
    if let Err(err) = kept {
        tracing::warn!("resize: failed to keep the old contents: {err}");
    }
}

/// Put a window where it belongs.
fn put<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    target: Rectangle<i32, Logical>,
) {
    if crate::xwayland::is_x11(&record.window) {
        session.xwayland.forget_opening_placement(&record.window);
        crate::xwayland::configure_window(session, &record.window, target);
    }
    if !record.shown() {
        session
            .windows
            .place_offstage(record.id, &record.output, target.loc);
        return;
    }
    session
        .wayland
        .space
        .relocate_element(&record.window, target.loc);
    session.windows.sync_from_space(&session.wayland.space);
}

/// Where a window's contents are on its monitor now, at their full size.
fn on_screen<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
    now: Duration,
) -> Option<LocalRect> {
    let record = session.windows.record(id).filter(|record| record.shown())?;
    let output = travel::output_named(session, &record.output)?;
    super::presented_window_rect(session, &record.window, &output, now)
}
