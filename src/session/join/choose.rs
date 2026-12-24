//! Choosing the window to join: which ones can be, and where they show.

use std::time::Duration;

use halley_core::field::WindowId;
use halley_core::join::{Join, Side};
use smithay::output::Output;
use smithay::utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER};
use smithay::wayland::seat::WaylandFocus;

use super::super::travel::{self, LocalRect, allowed, origin_of, output_named, with_own_dialogs};
use super::super::{Session, SessionDriver, decay, settle_window_movement, workspaces};
use super::{Arrival, frame_of, limits_of, place};
use crate::shell::join::{Choosing, Key, Step, View, spot};

const MAXIMIZED: &str = "Can't break a join while it's maximized";
const NOTHING_TO_JOIN: &str = "No window here to join with";
const NO_FIT: &str = "These windows can't fit together";
const PINNED: &str = "A pinned window can't be joined";
const FILLING: &str = "Can't join a maximized or fullscreen window";

/// Join the focused window to another one, or separate it from its partner.
pub(crate) fn toggle<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if session.shell.join.is_open() {
        cancel(session);
        return;
    }
    if !allowed(session)
        || session.shell.choosing_window()
        || session.shell.overlays.confirmation_modal_active()
    {
        return;
    }
    let Some(focused) = super::super::focused_window_record(session, Some(output)) else {
        return;
    };
    // A dialog stands for the window it belongs to.
    let anchor = with_own_dialogs(session, focused.id).map_or(focused.id, |(root, _)| root);
    let Some(record) = session.windows.record(anchor).cloned() else {
        return;
    };
    let maximized = session.maximize.is_maximized_or_pending(&record.surface);
    if let Some(partner) = session.joins.partner(anchor) {
        let partner_maximized = session
            .windows
            .record(partner)
            .is_some_and(|partner| session.maximize.is_maximized_or_pending(&partner.surface));
        if maximized || partner_maximized {
            session.show_message(MAXIMIZED);
        } else {
            super::part(session, anchor);
        }
        return;
    }
    if !record.shown() {
        return;
    }
    if maximized || session.fullscreen.is_fullscreen_or_pending(&record.surface) {
        session.show_message(FILLING);
        return;
    }
    if super::super::window_user_pinned(session, anchor) {
        session.show_message(PINNED);
        return;
    }
    let Some(output) = output_named(session, &record.output) else {
        return;
    };
    let now = crate::frame_clock::monotonic_now();
    workspaces::dismiss_popup(session);
    decay::wake(session);
    session.windows.sync_from_space(&session.wayland.space);
    let view = view(session, &output, anchor, now);
    let mut windows = view
        .windows
        .iter()
        .filter(|window| window.light && window.id != anchor)
        .filter_map(|window| Some((window.id, view.spot(window.id)?)))
        .collect::<Vec<_>>();
    windows.dedup_by_key(|(id, _)| *id);
    if windows.is_empty() {
        session.show_message(NOTHING_TO_JOIN);
        return;
    }
    windows.sort_by_key(|(_, spot)| (spot.x, spot.y));
    let config = &session.settings.join;
    let sides: &[char] = if config.vim_keys {
        &['h', 'j', 'k', 'l']
    } else {
        &[]
    };
    let pointer = local_pointer(session, &output);
    session.shell.join.open(Choosing::new(
        output.name(),
        anchor,
        windows,
        &config.hint_letters,
        sides,
        pointer,
        view,
    ));
    session.request_redraw();
}

pub(crate) fn cancel<D: SessionDriver>(session: &mut Session<D>) {
    if session.shell.join.close().is_some() {
        travel::settle(session);
    }
}

fn local_pointer<D: SessionDriver>(session: &Session<D>, output: &Output) -> Point<f64, Physical> {
    local(session, output, session.pointer.position().into())
}

fn local<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    position: Point<f64, Logical>,
) -> Point<f64, Physical> {
    (position - origin_of(session, output).to_f64()).to_physical(1.0)
}

/// Every window on a monitor from front to back, and whether it can be joined
/// to the anchor. The anchor is light too.
fn view<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    anchor: WindowId,
    now: Duration,
) -> View {
    let screen = session
        .wayland
        .space
        .output_geometry(output)
        .map(|geometry| Rectangle::from_size(geometry.size.to_physical(1)))
        .unwrap_or_default();
    let windows = session
        .wayland
        .space
        .elements()
        .rev()
        .filter_map(|window| {
            let surface = window.wl_surface()?;
            let record = session
                .windows
                .record(session.windows.id_for_surface(&surface)?)
                .filter(|record| record.shown() && record.output == output.name())?;
            let rect = travel::seen_rect(session, record, output, now)?;
            let root = with_own_dialogs(session, record.id).map_or(record.id, |(root, _)| root);
            Some(crate::shell::join::Window {
                id: root,
                rect,
                light: root == anchor || can_join(session, root),
                main: root == record.id,
            })
        })
        .collect();
    let usable = smithay::desktop::layer_map_for_output(output)
        .non_exclusive_zone()
        .to_physical(1);
    let size = i32::from(
        session
            .settings
            .join
            .hint_size
            .unwrap_or(session.settings.font.size),
    );
    View {
        screen,
        usable,
        windows,
        room: (size * 3, size * 2),
    }
}

fn can_join<D: SessionDriver>(session: &Session<D>, id: WindowId) -> bool {
    session.windows.record(id).is_some_and(|record| {
        record.shown()
            && crate::window::accepts_compositor_grab(&record.window)
            && session.joins.of(id).is_none()
            && !super::super::window_user_pinned(session, id)
            && !session.fullscreen.is_fullscreen_or_pending(&record.surface)
            && !session.maximize.is_maximized_or_pending(&record.surface)
    })
}

/// Follow windows that move, change or close while choosing.
pub(super) fn refresh<D: SessionDriver>(session: &mut Session<D>, output: &Output, now: Duration) {
    let Some(anchor) = session
        .shell
        .join
        .choosing()
        .filter(|choosing| choosing.output == output.name())
        .map(|choosing| choosing.anchor)
    else {
        return;
    };
    let view = view(session, output, anchor, now);
    let goes_on = session.shell.join.choosing_mut().is_some_and(|choosing| {
        let goes_on = choosing.retain(|id| view.windows.iter().any(|window| window.id == id));
        choosing.look(view);
        goes_on
    });
    if !goes_on {
        cancel(session);
    }
}

pub(crate) fn key<D: SessionDriver>(session: &mut Session<D>, key: Key) {
    let step = session
        .shell
        .join
        .choosing_mut()
        .map(|choosing| choosing.key(key));
    take(session, step);
}

/// The mouse or a finger moved to a place on screen.
pub(crate) fn point<D: SessionDriver>(session: &mut Session<D>, position: Point<f64, Logical>) {
    let distance = f64::from(session.settings.join.drag_distance);
    let Some(at) = in_view(session, position) else {
        return;
    };
    if session
        .shell
        .join
        .choosing_mut()
        .is_some_and(|choosing| choosing.point(at, distance))
    {
        session.request_redraw();
    }
}

pub(crate) fn press<D: SessionDriver>(session: &mut Session<D>, position: Point<f64, Logical>) {
    let Some(at) = in_view(session, position) else {
        return;
    };
    if let Some(choosing) = session.shell.join.choosing_mut() {
        choosing.press(at);
        session.request_redraw();
    }
}

pub(crate) fn release<D: SessionDriver>(session: &mut Session<D>) {
    let step = session.shell.join.choosing_mut().map(Choosing::release);
    take(session, step);
}

fn in_view<D: SessionDriver>(
    session: &Session<D>,
    position: Point<f64, Logical>,
) -> Option<Point<f64, Physical>> {
    let choosing = session.shell.join.choosing()?;
    let output = output_named(session, &choosing.output)?;
    Some(local(session, &output, position))
}

fn take<D: SessionDriver>(session: &mut Session<D>, step: Option<Step>) {
    match step {
        None => {}
        Some(Step::Stay) => session.request_redraw(),
        Some(Step::Cancel) => cancel(session),
        Some(Step::Join { partner, side }) => {
            let anchor = session.shell.join.close().map(|choosing| choosing.anchor);
            travel::settle(session);
            if let Some(anchor) = anchor {
                join(session, anchor, partner, side);
            }
        }
    }
}

/// Join `partner` to a side of `anchor`, which stays where it is.
fn join<D: SessionDriver>(
    session: &mut Session<D>,
    anchor: WindowId,
    partner: WindowId,
    side: Side,
) {
    if !can_join(session, anchor) || !can_join(session, partner) {
        return;
    }
    let now = crate::frame_clock::monotonic_now();
    let Some(from) = client_on_screen(session, partner, now) else {
        return;
    };
    for id in [anchor, partner] {
        if let Some(window) = session
            .windows
            .record(id)
            .map(|record| record.window.clone())
        {
            settle_window_movement(session, &window);
        }
    }
    session.windows.sync_from_space(&session.wayland.space);
    let (Some(anchor_record), Some(partner_record)) = (
        session.windows.record(anchor).cloned(),
        session.windows.record(partner).cloned(),
    ) else {
        return;
    };
    let gap = super::gap(session);
    let joined = Join::attach(
        (anchor, frame_of(session, &anchor_record)),
        (partner, frame_of(session, &partner_record)),
        side,
        gap,
        [limits_of(session, anchor), limits_of(session, partner)],
    );
    let Ok(joined) = joined else {
        session.show_message(NO_FIT);
        return;
    };
    let before = [&anchor_record, &partner_record]
        .map(|record| (record.id, record.window.geometry().size))
        .to_vec();
    session.joins.add(joined, before);
    for id in [anchor, partner] {
        // It has a place here now, so there is no way back to offer.
        if let Some(record) = session.windows.record_mut(id) {
            record.brought = None;
        }
    }
    session.wayland.managed_windows.pair(
        partner_record.surface.clone(),
        anchor_record.surface.clone(),
    );
    crate::window::raise_managed(&mut session.wayland, &anchor_record.window);
    session.xwayland.raise_window(&partner_record.window);
    session.xwayland.raise_window(&anchor_record.window);
    place(
        session,
        joined,
        super::Motion::Arrive(Arrival {
            window: partner,
            from,
        }),
    );
    super::super::sync_keyboard_focus(session, SERIAL_COUNTER.next_serial());
}

/// Where a window's own contents are on screen now, in its monitor's pixels.
fn client_on_screen<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
    now: Duration,
) -> Option<LocalRect> {
    let record = session.windows.record(id)?;
    let output = output_named(session, &record.output)?;
    travel::visual_on(session, record, &output, now).map(|visual| visual.animated_rect)
}

impl View {
    fn spot(&self, id: WindowId) -> Option<Point<i32, Physical>> {
        let index = self
            .windows
            .iter()
            .position(|window| window.id == id && window.main)?;
        let over = self.windows[..index]
            .iter()
            .map(|window| window.rect)
            .collect::<Vec<_>>();
        spot::visible_spot(self.windows[index].rect, self.usable, &over, self.room)
    }
}
