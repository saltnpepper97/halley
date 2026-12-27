//! Browsing windows out of sight: which ones those are, bringing the chosen ones
//! here or going to one, and sending brought ones back.
//!
//! Like Carry, it moves a window with its dialogs. A brought window is an
//! ordinary window: its record only remembers where it came from, until the
//! user makes it at home where it is.

use std::time::Duration;

use halley_config::{AnimationMotion, Direction};
use halley_core::field::WindowId;
use smithay::desktop::layer_map_for_output;
use smithay::output::Output;
use smithay::utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER};
use smithay::wayland::seat::WaylandFocus;

use super::travel::{
    self, LocalRect, allowed, body, family, make_room, members, origin_of, output_named, settle,
    unit_of,
};
use super::{Session, SessionDriver, workspaces};
use crate::shell::browse::field::Edit;
use crate::shell::browse::{Candidate, InDrawer, layout, search};
use crate::window::records::{Brought, Carried, Landed, WindowRecord};

/// Room around text, on top of its own height.
const LINE_PADDING: i32 = 14;

fn browse_motion<D: SessionDriver>(session: &Session<D>) -> AnimationMotion {
    crate::animation::motion(
        session.settings.browse.motion,
        session.settings.animations.enabled,
    )
}

/// Open the mosaic on a monitor, or put it away.
pub(super) fn toggle<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if session.shell.browse.is_open() {
        cancel(session);
        return;
    }
    let Some(output) = output_named(session, output) else {
        return;
    };
    if !allowed(session)
        || session.shell.focus_cycle.is_open()
        || session.shell.overlays.confirmation_modal_active()
    {
        return;
    }
    let now = crate::frame_clock::monotonic_now();
    workspaces::dismiss_popup(session);
    session.windows.sync_from_space(&session.wayland.space);
    let windows = out_of_sight(session, &output, now);
    let motion = browse_motion(session);
    session.shell.carry.selecting = None;
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    session
        .shell
        .browse
        .open(output.name(), windows, motion, now);
    // A game may hold the pointer and hide it, but here it is needed.
    super::reconcile_pointer_constraints(session);
    super::note_pointer_activity(session);
    session.request_redraw();
}

/// Open or close the mosaic, or whichever it is not.
pub(super) fn show<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    open: Option<bool>,
) -> Result<(), &'static str> {
    let was = session.shell.browse.is_open();
    if open == Some(was) {
        return Ok(());
    }
    toggle(session, output);
    if session.shell.browse.is_open() == was {
        return Err("something else is open on the screen");
    }
    Ok(())
}

/// Put the mosaic away without choosing anything.
pub(crate) fn cancel<D: SessionDriver>(session: &mut Session<D>) {
    if session.shell.browse.is_open() {
        put_away(session, &[]);
        // A game that held the pointer gets it back where it was.
        super::reconcile_pointer_constraints(session);
        settle(session);
    }
}

fn put_away<D: SessionDriver>(session: &mut Session<D>, landing: &[WindowId]) {
    let motion = browse_motion(session);
    let now = crate::frame_clock::monotonic_now();
    session.shell.browse.close(landing, motion, now);
}

/// Every window the user cannot see from here, most recently used first.
fn out_of_sight<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    now: Duration,
) -> Vec<Candidate> {
    let last_used = session.windows.last_focus_ms();
    let mut units = Vec::<(u64, Candidate)>::new();
    for record in session.windows.records() {
        if !record.attached || crate::window::closing::pending(&record.window) {
            continue;
        }
        let (root, mut ids) = match unit_of(session, record.id) {
            Some(root) => (root, members(session, root)),
            None => match family(session, record.id) {
                Some(family) => family,
                None => continue,
            },
        };
        if root != record.id || ids.iter().any(|id| in_view(session, *id, output, now)) {
            continue;
        }
        let used = ids
            .iter()
            .filter_map(|id| last_used.get(id).copied())
            .max()
            .unwrap_or(0);
        front_first(session, &mut ids);
        units.push((used, candidate(session, record, ids, output, now)));
    }
    // Those in the drawer come after the mosaic.
    units.sort_by_key(|(used, window)| {
        std::cmp::Reverse((!window.carried, *used, window.id.as_u64()))
    });
    units.into_iter().map(|(_, window)| window).collect()
}

/// Sort windows from front to back, whether or not they are on screen.
fn front_first<D: SessionDriver>(session: &Session<D>, ids: &mut [WindowId]) {
    let depth = |id: &WindowId| {
        let record = session.windows.record(*id)?;
        record.parked.map(|parked| parked.stack_index).or_else(|| {
            session
                .wayland
                .space
                .elements()
                .position(|window| *window == record.window)
        })
    };
    ids.sort_by_key(|id| std::cmp::Reverse(depth(id)));
}

/// Whether enough of a window shows on a monitor to simply use it there.
pub(super) fn in_view<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
    output: &Output,
    now: Duration,
) -> bool {
    session
        .windows
        .record(id)
        .filter(|record| record.in_sight() && record.output == output.name())
        .is_some_and(|record| {
            share_seen(session, record, output, now)
                >= session.settings.browse.in_view.max(f32::EPSILON)
        })
}

/// How much of a window shows on its monitor, from 0 to 1. Its own dialogs
/// don't count as covering it.
pub(super) fn share_seen<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    now: Duration,
) -> f32 {
    let screen = screen_of(session, output).size;
    // A zoom or pan may still be under way. What counts is where it ends.
    let seen = |record: &WindowRecord| {
        let rect = travel::seen_rect(session, record, output, now)?;
        // Pinned windows do not move with the view.
        Some(if super::pins::is_pinned(record) {
            rect
        } else {
            session.cameras.once_settled(&output.name(), rect)
        })
    };
    let Some(rect) = seen(record) else {
        return 0.0;
    };
    let family = family(session, record.id).map_or_else(Vec::new, |(_, family)| family);
    let over = session
        .wayland
        .space
        .elements()
        .skip_while(|window| **window != record.window)
        .skip(1)
        .filter_map(|window| {
            let surface = window.wl_surface()?;
            let other = session
                .windows
                .record(session.windows.id_for_surface(&surface)?)?;
            (other.output == record.output && other.in_sight() && !family.contains(&other.id))
                .then(|| seen(other))
                .flatten()
        })
        .collect::<Vec<_>>();
    layout::share_in_view(rect, screen, &over)
}

/// Whether a window of the workspace on show is entirely outside the view.
/// Windows behind others do not count: they are still where the user looks.
pub(super) fn out_of_view<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    let screen = screen_of(session, output).size;
    session
        .windows
        .records()
        .filter(|record| record.in_sight() && !super::pins::is_pinned(record))
        .filter(|record| record.output == output.name())
        .filter(|record| !crate::window::closing::pending(&record.window))
        .filter_map(|record| travel::seen_rect(session, record, output, now))
        .map(|rect| session.cameras.once_settled(&output.name(), rect))
        .any(|rect| layout::share_in_view(rect, screen, &[]) <= 0.0)
}

fn screen_of<D: SessionDriver>(session: &Session<D>, output: &Output) -> LocalRect {
    Rectangle::from_size(
        session
            .wayland
            .space
            .output_geometry(output)
            .map(|geometry| geometry.size.to_physical(1))
            .unwrap_or_default(),
    )
}

fn candidate<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    members: Vec<WindowId>,
    output: &Output,
    now: Duration,
) -> Candidate {
    Candidate {
        id: record.id,
        members,
        title: record.title.clone(),
        app: record.app_id.clone(),
        place: place_name(session, record, output),
        pinned: pinned(session, record.id),
        carried: record.carried.is_some(),
        size: picture_size(session, record),
        from: whereabouts(session, record, output, now),
    }
}

fn picture_size<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> smithay::utils::Size<i32, Logical> {
    let client = Rectangle::from_size(record.window.geometry().size);
    if session.fullscreen.suppresses_window_chrome(&record.window) {
        client.size
    } else {
        body(session, record, client).size
    }
}

/// Where a window is, said shortly. Nothing for one that is merely out of view.
fn place_name<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
) -> Option<String> {
    if record.tucked {
        return Some("hidden".into());
    }
    let workspace = session.workspaces.of(record);
    let elsewhere = record.output != output.name();
    let hidden = workspace != session.workspaces.showing(&record.output);
    let label = session.workspaces.on(&record.output).label(workspace);
    match (elsewhere, hidden) {
        (false, false) => None,
        (false, true) => Some(label),
        (true, false) => Some(record.output.clone()),
        (true, true) => Some(format!("{} · {label}", record.output)),
    }
}

/// Where a window is as seen from a monitor, no farther away than its edge.
fn whereabouts<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    now: Duration,
) -> LocalRect {
    let screen = screen_of(session, output);
    let home = output_named(session, &record.output).unwrap_or_else(|| output.clone());
    let shift = (origin_of(session, &home) - origin_of(session, output)).to_physical(1);
    let on_screen = if record.carried.is_some() {
        let unit = unit_of(session, record.id).unwrap_or(record.id);
        session
            .shell
            .carry
            .strip(&record.output)
            .and_then(|strip| strip.rect(unit, now))
    } else if record.shown() {
        travel::seen_rect(session, record, &home, now)
    } else {
        None
    };
    let rect = on_screen
        .map(|mut rect| {
            rect.loc += shift;
            rect
        })
        .unwrap_or_else(|| {
            // Not on any screen. Workspaces lie side by side, as they slide.
            let size = picture_size(session, record).to_physical(1);
            let mut rect = Rectangle::new(
                ((screen.size.w - size.w) / 2, (screen.size.h - size.h) / 2).into(),
                size,
            );
            if home != *output {
                rect.loc += shift;
            } else if session.workspaces.of(record) < session.workspaces.showing(&record.output) {
                rect.loc.x = -size.w;
            } else {
                rect.loc.x = screen.size.w;
            }
            rect
        });
    layout::at_the_edge(rect, screen.size)
}

/// Lay the mosaic out for a monitor's next frame. Returns whether it is still
/// moving.
pub(super) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    let name = output.name();
    if !session.shell.browse.visible(&name) {
        return false;
    }
    let windows = &session.windows;
    session.shell.browse.update(|window| {
        let alive = |id: &WindowId| {
            windows.record(*id).filter(|record| {
                record.attached && !crate::window::closing::pending(&record.window)
            })
        };
        let Some(record) = alive(&window.id) else {
            return false;
        };
        if window.title != record.title {
            window.title.clone_from(&record.title);
        }
        window.members.retain(|id| alive(id).is_some());
        true
    });
    if session.shell.browse.output() == Some(name.as_str()) {
        let drawer = in_drawer(session, output, now);
        let room = room(session, output, &drawer);
        let motion = browse_motion(session);
        let swelled = Duration::from_millis(session.settings.browse.search_grow_ms.into());
        session
            .shell
            .browse
            .arrange(room, &drawer, motion, swelled, now);
    }
    session.shell.browse.tick(&name, now)
}

/// The carried windows, which are chosen in the drawer.
fn in_drawer<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    now: Duration,
) -> Vec<InDrawer> {
    let strip = session.shell.carry.strip(&output.name());
    session
        .windows
        .records()
        .filter(|record| record.carried.is_some())
        .filter_map(|record| {
            Some(InDrawer {
                id: record.id,
                slot: strip?.slot(record.id)?,
                rect: strip?.rect(record.id, now)?,
            })
        })
        .collect()
}

/// The part of a monitor the pictures get beside the drawer, below the line that says what was
/// typed and above the keys.
fn room<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    drawer: &[InDrawer],
) -> layout::Room {
    let config = &session.settings.browse;
    let whole = layer_map_for_output(output)
        .non_exclusive_zone()
        .to_physical(1);
    let taken = drawer.iter().map(|at| at.slot).reduce(Rectangle::merge);
    let usable = match (taken, session.shell.carry.strip(&output.name())) {
        (Some(taken), Some(strip)) => layout::clear_of(whole, taken, strip.side()),
        _ => whole,
    };
    let line = line_height(session);
    let share = |length: i32, share: f32| (length as f32 * share).round() as i32;
    let margin_x = share(usable.size.w, config.margin);
    let usual = session.settings.font.size;
    let field = search::top(config, usual) * 2 + search::height(config, usual);
    let margin_y = share(usable.size.h, config.margin)
        .max(line + config.gap)
        .max(field);
    layout::Room {
        rect: Rectangle::new(
            (usable.loc.x + margin_x, usable.loc.y + margin_y).into(),
            (
                (usable.size.w - 2 * margin_x).max(1),
                (usable.size.h - 2 * margin_y).max(1),
            )
                .into(),
        ),
        area: layout::centred(whole, usable),
        gap: config.gap,
        label: if config.titles { line } else { 0 },
        max_height: share(usable.size.h, config.max_height),
    }
}

/// The height of one line of text and what is around it.
fn line_height<D: SessionDriver>(session: &Session<D>) -> i32 {
    i32::from(session.settings.font.size) * 3 / 2 + LINE_PADDING
}

/// What the keyboard does in the mosaic.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Edit(Edit),
    Move(Direction),
    Next,
    Previous,
    Mark,
    /// Bring what is chosen.
    Take,
    /// Go to the one window chosen instead.
    Visit,
    Leave,
}

impl Key {
    /// Whether holding it down does it again and again.
    pub(super) fn repeats(&self) -> bool {
        match self {
            Self::Edit(edit) => *edit != Edit::SelectAll,
            Self::Move(_) | Self::Next | Self::Previous => true,
            Self::Mark | Self::Take | Self::Visit | Self::Leave => false,
        }
    }
}

pub(super) fn key<D: SessionDriver>(session: &mut Session<D>, key: Key) {
    let browse = &mut session.shell.browse;
    match key {
        Key::Edit(edit) => browse.edit(edit),
        Key::Move(direction) => browse.go(direction),
        Key::Next => browse.cycle(true),
        Key::Previous => browse.cycle(false),
        Key::Mark => browse.mark(),
        Key::Take => {
            let chosen = browse.chosen();
            take(session, chosen);
        }
        Key::Visit => {
            // Nobody can be in two places.
            if let [only] = browse.chosen()[..] {
                visit(session, only);
            }
        }
        Key::Leave => cancel(session),
    }
    session.request_redraw();
}

/// The picture at a place on screen.
fn hit<D: SessionDriver>(session: &Session<D>, position: Point<f64, Logical>) -> Option<WindowId> {
    let output = output_named(session, session.shell.browse.output()?)?;
    let geometry = session.wayland.space.output_geometry(&output)?;
    if !geometry.to_f64().contains(position) {
        return None;
    }
    let local = position - geometry.loc.to_f64();
    session.shell.browse.hit(local.to_physical(1.0))
}

/// The mouse moved to a place on screen.
pub(super) fn hover<D: SessionDriver>(session: &mut Session<D>, position: Point<f64, Logical>) {
    if let Some(id) = hit(session, position) {
        session.shell.browse.select(id);
    }
    session.request_redraw();
}

/// A press at a place on screen. It brings that window along with any marked
/// ones, or marks it. A press beside the pictures puts them away.
pub(super) fn press<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
    mark: bool,
) {
    let Some(id) = hit(session, position) else {
        cancel(session);
        return;
    };
    session.shell.browse.select(id);
    if mark {
        session.shell.browse.mark();
    } else {
        let mut chosen = session.shell.browse.chosen();
        if !chosen.contains(&id) {
            chosen.push(id);
        }
        take(session, chosen);
    }
    session.request_redraw();
}

fn pinned<D: SessionDriver>(session: &Session<D>, id: WindowId) -> bool {
    session
        .windows
        .record(id)
        .is_some_and(super::pins::is_pinned)
}

/// Go to a window where it is. One being carried has nowhere to go to, so it
/// comes here.
fn visit<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    if unit_of(session, id).is_some() {
        take(session, vec![id]);
        return;
    }
    put_away(session, &[]);
    let center = !pinned(session, id);
    super::activate_window(session, id, center);
    settle(session);
}

/// Bring windows to where the user is. Pinned ones cannot be moved, so choosing
/// just one of those goes there instead.
fn take<D: SessionDriver>(session: &mut Session<D>, mut chosen: Vec<WindowId>) {
    if !allowed(session) || chosen.is_empty() {
        return;
    }
    if let [only] = chosen[..]
        && pinned(session, only)
    {
        visit(session, only);
        return;
    }
    chosen.retain(|id| !pinned(session, *id));
    let Some(output) = session
        .shell
        .browse
        .output()
        .and_then(|name| output_named(session, name))
    else {
        return;
    };
    let now = crate::frame_clock::monotonic_now();
    session.windows.sync_from_space(&session.wayland.space);
    let pictures = chosen
        .iter()
        .map(|id| (*id, session.shell.browse.rect(*id, now)))
        .collect::<Vec<_>>();
    put_away(session, &chosen);
    land(session, &output, pictures);
}

/// Bring one window to where the user is on its own monitor, because the view
/// cannot go to it.
pub(super) fn come_here<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let Some((root, _)) = family(session, id) else {
        return false;
    };
    let output = session
        .windows
        .record(root)
        .and_then(|record| output_named(session, &record.output));
    let Some(output) = output.filter(|_| allowed(session) && !pinned(session, root)) else {
        return false;
    };
    session.windows.sync_from_space(&session.wayland.space);
    land(session, &output, vec![(root, None)]);
    true
}

/// Bring one window to a monitor without the mosaic. One
/// that is already in view there only gets focus.
pub(super) fn bring<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    output: &str,
) -> Result<(), &'static str> {
    cancel(session);
    let root = unit_of(session, id).or_else(|| family(session, id).map(|(root, _)| root));
    let Some((root, output)) = root.zip(output_named(session, output)) else {
        return Err("this window is gone");
    };
    if pinned(session, root) {
        return Err("a pinned window belongs to its monitor");
    }
    let now = crate::frame_clock::monotonic_now();
    if in_view(session, root, &output, now) {
        crate::wayland::focus::select_output(&mut session.wayland, &output);
        if let Some(window) = session
            .windows
            .record(root)
            .map(|record| record.window.clone())
        {
            super::focus_window(session, &window, SERIAL_COUNTER.next_serial());
        }
        return Ok(());
    }
    land(session, &output, vec![(root, None)]);
    Ok(())
}

/// Put windows down where the user is, each growing out of its picture.
fn land<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    pictures: Vec<(WindowId, Option<LocalRect>)>,
) {
    // Everything is measured before anything on its way in or out makes way,
    // because apps take a moment to get their old size again.
    let Some(view) = travel::landing_view(session, output) else {
        return;
    };
    let coming = pictures
        .iter()
        .filter_map(|(id, _)| family(session, *id))
        .flat_map(|(_, family)| family)
        .collect::<Vec<_>>();
    let (in_use, others): (Vec<_>, Vec<_>) = travel::frames_to_join(session, output)
        .into_iter()
        .filter(|(id, _)| !coming.contains(id))
        .partition(|(id, _)| Some(*id) == session.windows.focused());
    // The one in use may be somewhere the user is not looking.
    let in_use = in_use
        .first()
        .map(|(_, frame)| *frame)
        .filter(|frame| frame.overlaps(view));
    let others = others
        .into_iter()
        .map(|(_, frame)| frame)
        .collect::<Vec<_>>();
    let mut fresh = Vec::new();
    let mut last = None;
    for (id, picture) in pictures {
        let Some(record) = session.windows.record(id).cloned() else {
            continue;
        };
        make_room(session, output, id);
        let size = travel::floating_size(session, &record);
        let config = &session.settings.browse;
        let gap = config.landing_gap;
        let spot = layout::beside(size, view, in_use, &fresh, &others, gap).unwrap_or_else(|| {
            let taken = in_use
                .iter()
                .chain(&fresh)
                .chain(&others)
                .copied()
                .collect::<Vec<_>>();
            travel::middle(session, &record, size, view, &taken, gap)
        });
        if fetch(session, id, output, spot, picture) {
            fresh.push(Rectangle::new(spot, size));
            last = Some(record.window);
        }
    }
    if let Some(last) = last {
        crate::wayland::focus::select_output(&mut session.wayland, output);
        super::focus_window(session, &last, SERIAL_COUNTER.next_serial());
    }
    settle(session);
}

/// Bring one unit to a place on a monitor, growing out of its picture there.
fn fetch<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    output: &Output,
    spot: Point<i32, Logical>,
    picture: Option<LocalRect>,
) -> bool {
    let floats = super::tiling::floats_again(session, id, output);
    let came_from: Vec<(WindowId, Carried)> = if unit_of(session, id) == Some(id) {
        // Out of the drawer, it can go back to where it was picked up.
        super::carry::take_thumbnail(session, id, output);
        members(session, id)
            .into_iter()
            .filter_map(|id| Some((id, session.windows.record(id)?.carried.clone()?)))
            .collect()
    } else {
        // Only somewhere new replaces the place it remembers.
        let known = remembered(session, id).filter(|brought| {
            brought.landed.output == output.name()
                && brought.landed.workspace == session.workspaces.showing(&output.name())
        });
        let Some(mut unit) = travel::unit_at_origin(session, id) else {
            return false;
        };
        let fresh = known.is_none();
        if let Some(known) = known {
            unit.members = with_origins(&unit.members, &known.members);
        }
        let ids = unit.members.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        travel::take_up(session, unit, fresh);
        ids.into_iter()
            .filter_map(|id| Some((id, session.windows.record(id)?.carried.clone()?)))
            .collect()
    };
    let motion = browse_motion(session);
    if travel::put_down(session, id, output, spot, picture, motion).is_none() {
        return false;
    }
    let landed = Landed {
        output: output.name(),
        workspace: session.workspaces.showing(&output.name()),
        location: session
            .windows
            .record(id)
            .map(|record| record.geometry.loc)
            .unwrap_or_default()
            - origin_of(session, output),
    };
    let order = session
        .windows
        .records()
        .filter_map(|record| record.brought.as_ref())
        .map(|brought| brought.order + 1)
        .max()
        .unwrap_or(0);
    if let Some(record) = session.windows.record_mut(id) {
        record.brought = Some(Brought {
            order,
            members: came_from,
            landed,
        });
    }
    if floats {
        super::tiling::arrive_floating(session, id);
    } else {
        travel::arrive(session, output, id);
    }
    // The picture and the window under it take the same way down.
    let now = crate::frame_clock::monotonic_now();
    let landed = session.windows.record(id).and_then(|record| {
        let duration = crate::animation::MotionTimeline::new(motion, now).duration();
        travel::seen_rect(session, record, output, now + duration)
    });
    if let Some(to) = landed {
        session.shell.browse.land(id, to, motion, now);
    }
    true
}

/// The windows of a unit with the origins already known for them. Dialogs that
/// opened since go wherever the main window goes.
fn with_origins(
    unit: &[(WindowId, Carried)],
    known: &[(WindowId, Carried)],
) -> Vec<(WindowId, Carried)> {
    let find = |id: WindowId| known.iter().find(|(known, _)| *known == id);
    unit.iter()
        .map(|(id, now)| {
            let known = find(*id).or_else(|| find(now.unit));
            (
                *id,
                known.map_or_else(|| now.clone(), |(_, carried)| carried.clone()),
            )
        })
        .collect()
}

/// Where a brought window came from, unless it has made itself at home: moved
/// well away from where it came down, or to another workspace or monitor.
pub(super) fn remembered<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Option<Brought> {
    let record = session.windows.record(id)?;
    let brought = record.brought.as_ref()?;
    let output = output_named(session, &record.output)?;
    let frame = travel::frame_at_rest(session, record);
    let moved = travel::client_at_rest(session, record).loc
        - origin_of(session, &output)
        - brought.landed.location;
    let reach = session.settings.browse.forget_distance;
    let still_there = record.attached
        && record.carried.is_none()
        && record.output == brought.landed.output
        && session.workspaces.of(record) == brought.landed.workspace
        // The tiles decide where a tile is, not the user.
        && (super::tiling::is_tile(session, id) || near(moved, frame.size, reach));
    still_there.then(|| brought.clone())
}

/// Whether something moved no more than `reach` times its own size.
fn near(moved: Point<i32, Logical>, size: smithay::utils::Size<i32, Logical>, reach: f32) -> bool {
    let within = |moved: i32, length: i32| moved.abs() as f32 <= length as f32 * reach;
    within(moved.x, size.w) && within(moved.y, size.h)
}

/// Send the focused window back where it was brought from, or else the one
/// brought last that still knows.
pub(super) fn send_back<D: SessionDriver>(
    session: &mut Session<D>,
    chosen: Option<WindowId>,
) -> bool {
    if !allowed(session) || session.shell.browse.is_open() {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let first = chosen
        .or_else(|| session.windows.focused())
        .and_then(|id| family(session, id))
        .map(|(root, _)| root);
    let last = || {
        session
            .windows
            .records()
            .filter_map(|record| Some((remembered(session, record.id)?.order, record.id)))
            .max_by_key(|(order, _)| *order)
            .map(|(_, id)| id)
    };
    let Some(id) = first
        .filter(|id| remembered(session, *id).is_some())
        .or_else(|| chosen.is_none().then(last).flatten())
    else {
        return false;
    };
    return_unit(session, id);
    true
}

fn return_unit<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    let (Some(brought), Some(mut unit)) =
        (remembered(session, id), travel::unit_at_origin(session, id))
    else {
        return;
    };
    unit.members = with_origins(&unit.members, &brought.members);
    let Some(from_output) = session
        .windows
        .record(id)
        .and_then(|record| output_named(session, &record.output))
    else {
        return;
    };
    let now = crate::frame_clock::monotonic_now();
    let motion = browse_motion(session);
    let from = travel::take_up(session, unit, false);
    let Some((output, showing)) = travel::way_back(session, id) else {
        return;
    };
    if showing {
        let shift = (origin_of(session, &from_output) - origin_of(session, &output)).to_physical(1);
        let from = from.map(|mut rect: Rectangle<i32, Physical>| {
            rect.loc += shift;
            rect
        });
        travel::go_back(session, id, from, motion);
    } else {
        travel::go_back(session, id, None, motion);
        // Its workspace is hidden, so only a picture shows it leaving.
        if let Some((from, record)) = from.zip(session.windows.record(id)) {
            let (_, mut ids) = family(session, id).unwrap_or((id, vec![id]));
            front_first(session, &mut ids);
            let window = candidate(session, record, ids, &from_output, now);
            session
                .shell
                .browse
                .send_off(from_output.name(), window, from, motion, now);
        }
    }
    settle(session);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::records::Origin;
    use halley_core::workspace::WorkspaceNumber;

    #[test]
    fn a_nudge_is_not_a_new_home() {
        let size = (800, 600).into();
        assert!(near((0, 0).into(), size, 0.5));
        assert!(near((-400, 300).into(), size, 0.5));
        assert!(!near((401, 0).into(), size, 0.5));
        assert!(!near((0, -301).into(), size, 0.5));
        assert!(near((900, 0).into(), size, 2.0));
    }

    #[test]
    fn a_dialog_opened_since_goes_back_with_its_window() {
        let carried = |x| Carried {
            unit: WindowId::new(1),
            order: 0,
            origin: Origin {
                output: "one".into(),
                workspace: WorkspaceNumber::FIRST,
                location: (x, 0).into(),
                maximized: false,
                fullscreen: false,
                behind: None,
            },
        };
        let unit = [
            (WindowId::new(1), carried(500)),
            (WindowId::new(2), carried(600)),
        ];
        let known = [(WindowId::new(1), carried(7))];
        assert_eq!(
            with_origins(&unit, &known),
            [
                (WindowId::new(1), carried(7)),
                (WindowId::new(2), carried(7))
            ]
        );
    }
}
