//! Tiling: the windows of a workspace share the monitor without overlapping,
//! for as long as the user wants.
//!
//! `session.tilings` says which windows are tiles and how they share the
//! space. Commands only change that; [`refresh`] then puts the windows where it
//! says, before the next frame. Everything that brings a window to a workspace
//! ends in [`arrive`], which gives it a tile or lets it float.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use halley_core::field::WindowId;
use halley_core::tiling::{Frame, Layout, Room, Side};
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Physical, Point, Rectangle, SERIAL_COUNTER, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::xdg::SurfaceCachedState;

pub(super) mod behind;
pub(super) mod drag;

use super::resizing::{self, Target};
use super::{Session, SessionDriver, browse, travel};
use crate::animation::{StepBack, Way};
use crate::window::Layer;
use crate::window::records::{Behind, Carried, WindowRecord};
use crate::window::tilings::{self, Change, Floating, Kept, Place, Tiling};

/// The workspace a window is on, unless it is carried or closed.
pub(super) fn place_of<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Option<Place> {
    (record.attached && record.carried.is_none())
        .then(|| (record.output.clone(), session.workspaces.of(record)))
}

fn showing<D: SessionDriver>(session: &Session<D>, output: &str) -> Place {
    (output.to_string(), session.workspaces.showing(output))
}

/// Where a window is a tile.
fn tile_place<D: SessionDriver>(session: &Session<D>, id: WindowId) -> Option<Place> {
    let place = place_of(session, session.windows.record(id)?)?;
    session
        .tilings
        .get(&place)?
        .layout
        .contains(id)
        .then_some(place)
}

pub(crate) fn is_tile<D: SessionDriver>(session: &Session<D>, id: WindowId) -> bool {
    tile_place(session, id).is_some()
}

/// Whether the window the keyboard uses on a monitor is a tile.
pub(super) fn focused_is_tile<D: SessionDriver>(session: &Session<D>, output: &str) -> bool {
    !session.tilings.is_empty()
        && super::focused_window_record(session, Some(output))
            .is_some_and(|record| is_tile(session, record.id))
}

/// Whether nothing else decides where a window is right now.
pub(super) fn at_ease<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> bool {
    record.attached
        && record.carried.is_none()
        && !session.fullscreen.is_fullscreen_or_pending(&record.surface)
        && !session.maximize.is_maximized_or_pending(&record.surface)
        && held(session) != Some(record.id)
}

/// The window the mouse is dragging.
fn held<D: SessionDriver>(session: &Session<D>) -> Option<WindowId> {
    match session.interactions.grab() {
        crate::input::grab::Grab::MoveWindow { id, .. } => *id,
        _ => None,
    }
}

/// How windows get to a new place because of tiling.
fn glide<D: SessionDriver>(session: &Session<D>) -> Option<halley_config::AnimationMotion> {
    let motion = session.settings.tiling.motion;
    (session.settings.animations.enabled && !motion.is_immediate()).then_some(motion)
}

fn gap<D: SessionDriver>(session: &Session<D>) -> i32 {
    session
        .settings
        .tiling
        .gap
        .unwrap_or(session.settings.field.gap.round() as i32)
}

fn most<D: SessionDriver>(session: &Session<D>) -> usize {
    session.settings.tiling.max_tiles as usize
}

fn rectangle(frame: Frame) -> Rectangle<i32, Logical> {
    Rectangle::new((frame.x, frame.y).into(), (frame.w, frame.h).into())
}

fn frame(rect: Rectangle<i32, Logical>) -> Frame {
    Frame {
        x: rect.loc.x,
        y: rect.loc.y,
        w: rect.size.w,
        h: rect.size.h,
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

/// The smallest size an app asks for.
fn asked(window: &smithay::desktop::Window) -> Size<i32, Logical> {
    match window.toplevel() {
        Some(toplevel) => with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            cached.current().min_size
        }),
        None => crate::xwayland::constrain_window_size(window, (1, 1).into()),
    }
}

/// The same, with its titlebar and border.
fn least<D: SessionDriver>(session: &Session<D>, window: &smithay::desktop::Window) -> (i32, i32) {
    let min = asked(window);
    let field = &session.settings.field;
    let (left, right, top, bottom) = crate::titlebar::frame_extents(
        window,
        &session.settings.decorations,
        &session.settings.font,
    );
    (
        min.w.max(field.min_window_width) + left + right,
        min.h.max(field.min_window_height) + top + bottom,
    )
}

/// The space tiles share on a monitor whose tiles are around `middle`.
fn room<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    middle: Point<f64, Logical>,
    windows: impl IntoIterator<Item = WindowId>,
) -> Option<Room> {
    let monitor = session.wayland.space.output_geometry(output)?;
    let usable = smithay::desktop::layer_map_for_output(output).non_exclusive_zone();
    let corner = middle - monitor.size.to_f64().downscale(2.0).to_point();
    let gap = gap(session);
    let inner = |length: i32| (length - 2 * gap).max(1);
    let area = Rectangle::new(
        monitor.loc + corner.to_i32_round() + usable.loc + Point::from((gap, gap)),
        Size::from((inner(usable.size.w), inner(usable.size.h))),
    );
    Some(Room {
        area: frame(area),
        gap,
        least: windows
            .into_iter()
            .filter_map(|id| Some((id, least(session, &session.windows.record(id)?.window))))
            .collect(),
        smallest: (
            session.settings.tiling.min_width,
            session.settings.tiling.min_height,
        ),
    })
}

/// The space of a tiled workspace, for its tiles and perhaps one more window.
fn room_at<D: SessionDriver>(
    session: &Session<D>,
    place: &Place,
    also: Option<WindowId>,
) -> Option<Room> {
    let tiling = session.tilings.get(place)?;
    let output = travel::output_named(session, &place.0)?;
    let windows = tiling.layout.tiles().into_iter().chain(also);
    room(session, &output, tiling.middle, windows)
}

/// Whether a workspace is looking at its tiles, rather than somewhere else.
fn in_sight<D: SessionDriver>(session: &Session<D>, place: &Place) -> bool {
    let showing = session.workspaces.showing(&place.0);
    let size = travel::output_named(session, &place.0)
        .and_then(|output| session.wayland.space.output_geometry(&output))
        .map(|monitor| monitor.size);
    let (Some(tiling), Some(size), Some(center)) = (
        session.tilings.get(place),
        size,
        session.cameras.workspace_center(&place.0, place.1, showing),
    ) else {
        return false;
    };
    (f64::from(center.x) - tiling.middle.x).abs() < f64::from(size.w) / 2.0
        && (f64::from(center.y) - tiling.middle.y).abs() < f64::from(size.h) / 2.0
}

/// Dialogs, pinned windows and windows of one fixed size always float.
fn may_tile<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> bool {
    !super::pins::is_pinned(record)
        && travel::family(session, record.id).is_none_or(|(root, _)| root == record.id)
        && suits_a_tile(session, &record.window)
}

/// The same, for what can be known before a window opens.
fn suits_a_tile<D: SessionDriver>(session: &Session<D>, window: &smithay::desktop::Window) -> bool {
    let has_parent = crate::window::stacking::parent_window_from(
        session.windows.records().map(|record| &record.window),
        window,
    )
    .is_some();
    if has_parent || !crate::window::accepts_compositor_grab(window) {
        return false;
    }
    let rule = window
        .wl_surface()
        .and_then(|surface| session.window_rules.applied(surface.as_ref()).tile);
    rule.unwrap_or_else(|| {
        crate::titlebar::control_enabled(window, crate::titlebar::Control::Maximize)
    })
}

/// Remember what a window is like before it becomes a tile.
fn remember<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    let Some(record) = session.windows.record(id) else {
        return;
    };
    // One that opened as a tile was never another size, or anywhere else.
    let opened_as_tile = session.tilings.offered.contains(&record.surface);
    let own = resizing::destination(session, id)
        .unwrap_or_else(|| travel::client_at_rest(session, record));
    let size = if opened_as_tile {
        first_size(session, record).unwrap_or(own.size)
    } else {
        own.size
    };
    let spot = (!opened_as_tile)
        .then(|| {
            let output = travel::output_named(session, &record.output)?;
            let at = own.loc - travel::origin_of(session, &output);
            Some((place_of(session, record)?, at))
        })
        .flatten();
    session.tilings.offered.remove(&record.surface.clone());
    session.tilings.remember(id, Floating { size, spot });
}

/// How big a window that opened as a tile is once it floats.
fn first_size<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
) -> Option<Size<i32, Logical>> {
    let output = travel::output_named(session, &record.output)?;
    let monitor = smithay::desktop::layer_map_for_output(&output)
        .non_exclusive_zone()
        .size;
    let frame = tilings::first_frame(
        monitor,
        session.settings.tiling.float_size,
        least(session, &record.window),
    );
    let share = crate::titlebar::client_rect_for_outer(
        &record.window,
        Rectangle::from_size(frame),
        &session.settings.decorations,
        &session.settings.font,
    )
    .size;
    let (width, height) = session.window_rules.applied(&record.surface).opening_size();
    Some((width.unwrap_or(share.w), height.unwrap_or(share.h)).into())
}

/// Where a window that never floated goes when it stops being a tile.
fn first_spot<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    size: Size<i32, Logical>,
) -> Option<Point<i32, Logical>> {
    let output = travel::output_named(session, &record.output)?;
    let view = travel::view(session, &output)?;
    let middle = view.loc + view.size.downscale(2).to_point();
    let area = rectangle(room(session, &output, middle.to_f64(), [])?.area);
    let frame = |client| {
        crate::titlebar::outer_rect_for_client(
            &record.window,
            client,
            &session.settings.decorations,
            &session.settings.font,
        )
    };
    let tile = Rectangle::new(record.geometry.loc, record.window.geometry().size);
    let place = tilings::in_place_of(frame(tile), frame(Rectangle::from_size(size)).size, area);
    Some(crate::titlebar::client_location_for_outer(
        &record.window,
        place.loc,
        &session.settings.decorations,
        &session.settings.font,
    ))
}

/// What a window that is no longer a tile goes back to.
fn resting<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    to_its_spot: bool,
) -> Option<Target> {
    let floating = session.tilings.take_floating(id)?;
    let record = session.windows.record(id)?;
    let mut client = Rectangle::new(record.geometry.loc, floating.size);
    if to_its_spot {
        let spot = match floating.spot {
            Some((place, spot)) => (Some(place) == place_of(session, record))
                .then(|| travel::output_named(session, &record.output))
                .flatten()
                .map(|output| travel::origin_of(session, &output) + spot),
            None => first_spot(session, record, client.size),
        };
        client.loc = spot.unwrap_or(client.loc);
    }
    Some(Target {
        id,
        client,
        opens_there: false,
    })
}

/// Give a window that just came to its workspace a tile there, or let it float
/// at its own size.
pub(super) fn arrive<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    let Some(root) = travel::family(session, id).map(|(root, _)| root) else {
        return;
    };
    bring_out(session, root);
    if root != id || take_tile(session, id) {
        return;
    }
    settle_floating(session, id, false);
}

/// The same for one that goes back to where it was, which may be behind the
/// tiles.
pub(super) fn arrive_again<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    behind: Option<Behind>,
) {
    let tiled = session
        .windows
        .record(id)
        .and_then(|record| place_of(session, record))
        .is_some_and(|place| session.tilings.get(&place).is_some());
    match behind {
        Some(behind) if tiled => put_behind(session, id, behind.by_hand, behind.tiles),
        _ => arrive(session, id),
    }
}

/// Whether the user dropped a window behind the tiles a monitor is showing
/// while it floated, so that it floats again when it is brought out.
pub(super) fn floats_again<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
    output: &Output,
) -> bool {
    session.windows.record(id).is_some_and(|record| {
        record.behind.is_some_and(|behind| !behind.tiles)
            && place_of(session, record) == Some(showing(session, &output.name()))
    })
}

/// Let a window that just came float at its own size, even if there is room for
/// another tile.
pub(super) fn arrive_floating<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    settle_floating(session, id, false);
}

/// Whether another window hides the tiles of a workspace, so that a new one
/// would not be seen. One that is still on its way to fullscreen or maximized
/// counts, since the tiles are already fading away for it.
fn covered<D: SessionDriver>(
    session: &Session<D>,
    place: &Place,
    newcomer: Option<&WlSurface>,
) -> bool {
    if session.workspaces.showing(&place.0) != place.1 {
        return false;
    }
    let maximized = session
        .maximize
        .surface_on(&place.0, place.1)
        .filter(|surface| session.maximize.contains(surface));
    session
        .fullscreen
        .covering_output(&place.0)
        .chain(maximized)
        .any(|surface| Some(surface) != newcomer)
}

/// Let a window that is not a tile any more be what it was before.
fn settle_floating<D: SessionDriver>(session: &mut Session<D>, id: WindowId, to_its_spot: bool) {
    session.windows.sync_from_space(&session.wayland.space);
    let place = session
        .windows
        .record(id)
        .filter(|record| at_ease(session, record))
        .and_then(|record| place_of(session, record));
    if let Some(place) = place
        && let Some(target) = resting(session, id, to_its_spot)
    {
        resizing::start(session, &place, vec![target], glide(session));
    }
}

/// Make a window a tile where it is, if that is tiled and has room.
fn take_tile<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> bool {
    let Some(record) = session.windows.record(id) else {
        return false;
    };
    let Some(place) = place_of(session, record).filter(|place| in_sight(session, place)) else {
        return false;
    };
    if !may_tile(session, record) {
        return false;
    }
    let Some((tiling, room)) = session
        .tilings
        .get(&place)
        .zip(room_at(session, &place, Some(id)))
    else {
        return false;
    };
    if tiling.layout.contains(id) {
        return true;
    }
    let most = most(session);
    let next = session
        .tilings
        .way_back(&place, id)
        .filter(|layout| layout.fits(&room) && layout.len() <= most)
        .or_else(|| {
            let used = in_use(session, &tiling.layout);
            tiling.layout.with(id, used, &room, most)
        });
    let Some(next) = next else {
        return false;
    };
    remember(session, id);
    set_layout(session, &place, next, Change::Windows);
    true
}

/// The tile the user is in, or was in last if something else has focus.
fn in_use<D: SessionDriver>(session: &Session<D>, layout: &Layout) -> Option<WindowId> {
    let tiles = layout.tiles();
    let focused = session.windows.focused().filter(|id| tiles.contains(id));
    focused.or_else(|| {
        let used = session.windows.last_focus_ms();
        tiles
            .into_iter()
            .filter(|id| used.contains_key(id))
            .max_by_key(|id| used[id])
    })
}

fn set_layout<D: SessionDriver>(
    session: &mut Session<D>,
    place: &Place,
    layout: Layout,
    how: Change,
) {
    if let Some(tiling) = session.tilings.get_mut(place) {
        tiling.change(layout, how);
    }
    session.request_redraw();
}

/// The size a new window gets as a tile, for its app to open with.
pub(super) fn opening_size<D: SessionDriver>(
    session: &Session<D>,
    window: &smithay::desktop::Window,
    rule: &crate::window::rules::ResolvedWindowRule,
    destination: &super::workspaces::Destination,
) -> Option<Size<i32, Logical>> {
    if session.tilings.is_empty() || !suits_a_tile(session, window) {
        return None;
    }
    if rule.open_fullscreen || rule.open_maximized {
        return None;
    }
    let output = match &rule.open_on_output {
        Some(name) => name.clone(),
        None => crate::wayland::focus::selected_output(&session.wayland)?.name(),
    };
    let place = (output.clone(), destination.on(session, &output));
    if !in_sight(session, &place) || covered(session, &place, None) {
        return None;
    }
    let newcomer = WindowId::new(u64::MAX);
    let mut room = room_at(session, &place, None)?;
    room.least.insert(newcomer, least(session, window));
    let layout = &session.tilings.get(&place)?.layout;
    let next = layout.with(newcomer, in_use(session, layout), &room, most(session))?;
    let client = crate::titlebar::client_rect_for_outer(
        window,
        rectangle(next.frame(newcomer, &room)?),
        &session.settings.decorations,
        &session.settings.font,
    );
    Some(client.size)
}

/// A window opened. If it got a tile it is put there at once, so that it opens
/// in its place.
pub(crate) fn opened<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    if session.tilings.is_empty() {
        return;
    }
    let hidden = session
        .windows
        .record(id)
        .and_then(|record| Some((place_of(session, record)?, &record.surface)))
        .is_some_and(|(place, surface)| covered(session, &place, Some(surface)));
    if !hidden {
        arrive(session, id);
    }
    let Some(place) = tile_place(session, id) else {
        if let Some(surface) = session.windows.record(id).map(|record| &record.surface) {
            session.tilings.offered.remove(&surface.clone());
        }
        return;
    };
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    let target = session
        .tilings
        .get(&place)
        .zip(room_at(session, &place, None))
        .and_then(|(tiling, room)| tiling.layout.frame(id, &room))
        .map(|frame| client_rect(session, &record, frame));
    if let Some(target) = target.filter(|_| record.shown() && at_ease(session, &record)) {
        session.xwayland.forget_opening_placement(&record.window);
        session
            .wayland
            .space
            .relocate_element(&record.window, target.loc);
        session.windows.sync_from_space(&session.wayland.space);
    }
}

/// A window closed for good.
pub(super) fn closed<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    surface: &WlSurface,
) {
    if let Some(place) = tile_place(session, id) {
        session.tilings.take_out(&place, id);
    }
    session.tilings.forget(id);
    session.tilings.offered.remove(surface);
    if let Some(record) = session.windows.record_mut(id) {
        record.behind = None;
        record.tucked = false;
        crate::wayland::set_window_hidden(&record.window, false);
    }
    resizing::forget(session, surface);
}

/// Keep a monitor's view on its tiles, or let go of it.
fn hold_view<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let hold = session.settings.tiling.lock_view
        && session.tilings.get(&showing(session, output)).is_some();
    session.cameras.hold(output, hold);
}

/// Whether a window is somewhere the view cannot go, because it stays on the
/// tiles.
pub(super) fn out_of_reach<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> bool {
    session.cameras.is_held(&record.output)
        && record.shown()
        && travel::output_named(session, &record.output)
            .and_then(|output| travel::view(session, &output))
            .is_some_and(|view| !travel::frame_at_rest(session, record).overlaps(view))
}

/// Turn tiling on for the workspace a monitor shows, or off again.
pub(super) fn toggle<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if !travel::allowed(session) {
        return;
    }
    let Some(output) = travel::output_named(session, output) else {
        return;
    };
    session.windows.sync_from_space(&session.wayland.space);
    let place = showing(session, &output.name());
    if session.tilings.get(&place).is_some() {
        turn_off(session, &place);
    } else {
        turn_on(session, &output, place);
    }
}

fn turn_on<D: SessionDriver>(session: &mut Session<D>, output: &Output, place: Place) {
    let name = output.name();
    if session.fullscreen.presents_immersive_on_output(output) {
        return;
    }
    let now = crate::frame_clock::monotonic_now();
    super::zoom_fit::leave_output(session, &name);
    let focused = session.windows.focused();
    let used = session.windows.last_focus_ms().clone();
    let recency = |id: WindowId| used.get(&id).copied().unwrap_or(0);

    let on_show = session
        .windows
        .records()
        .filter(|record| record.shown() && place_of(session, record).as_ref() == Some(&place))
        .map(|record| record.id)
        .collect::<Vec<_>>();
    let visible = session.settings.tiling.visible;
    let seen = |record: &WindowRecord| {
        Some(record.id) == focused
            || browse::share_seen(session, record, output, now) > visible.min(0.999)
    };
    let mut tiles = Vec::new();
    let mut buried = Vec::new();
    for record in on_show.iter().filter_map(|id| session.windows.record(*id)) {
        let tileable = may_tile(session, record);
        let seen = seen(record);
        if tileable && seen {
            tiles.push(record.id);
        } else if !seen
            && !super::pins::is_pinned(record)
            && travel::family(session, record.id).is_some_and(|(root, _)| root == record.id)
        {
            buried.push(record.id);
        }
    }
    tiles.sort_by_key(|id| std::cmp::Reverse((Some(*id) == focused, recency(*id))));

    let center = match session.cameras.get_mut_for_pan(&name) {
        Some(camera) => Some(camera.target_center),
        // A maximized window has the camera for now.
        None => session.cameras.workspace_center(&name, place.1, place.1),
    };
    let Some(center) = center else {
        return;
    };
    let middle = Point::from((f64::from(center.x), f64::from(center.y)));
    let Some(room) = room(session, output, middle, tiles.iter().copied()) else {
        return;
    };
    let kept = session.tilings.take_kept(&place);
    if let Some(kept) = kept.filter(|kept| can_resume(session, &place, output, middle, kept)) {
        resume(session, output, place, middle, kept, now);
        return;
    }
    let middle_of = |id: &WindowId| {
        let rect = travel::frame_at_rest(session, session.windows.record(*id)?);
        let at = rect.loc + rect.size.downscale(2).to_point();
        Some((*id, (at.x, at.y)))
    };
    let mut layout = Layout::default();
    for count in (1..=tiles.len().min(most(session))).rev() {
        // The one used last counts as the newest.
        let chosen = tiles[..count]
            .iter()
            .rev()
            .filter_map(middle_of)
            .collect::<Vec<_>>();
        layout = Layout::around(chosen, &room);
        let useful = |(_, frame): &(WindowId, Frame)| room.useful(*frame);
        if count == 1 || (layout.fits(&room) && layout.frames(&room).iter().all(useful)) {
            break;
        }
    }
    let zoom = session.cameras.zoom(&name).unwrap_or(1.0);
    session.cameras.zoom_to(&name, 1.0);
    // What did not fit goes under the tiles, along with what nobody could see.
    buried.extend(tiles.iter().filter(|id| !layout.contains(**id)));
    let area = rectangle(room.area);
    buried.retain(|id| {
        session
            .windows
            .record(*id)
            .is_some_and(|record| travel::frame_at_rest(session, record).overlaps(area))
    });
    buried.sort_by_key(|id| recency(*id));
    for id in layout.tiles() {
        remember(session, id);
    }
    let maximized = session.maximize.surface_on(&name, place.1).cloned();
    session.tilings.start(place, middle, zoom, layout);
    for id in buried {
        put_behind(session, id, false, true);
    }
    begun(session, output, maximized, now);
}

/// The last of turning tiling on.
fn begun<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    maximized: Option<WlSurface>,
    now: Duration,
) {
    hold_view(session, &output.name());
    // Last, because until now it counted as covering the others.
    if let Some(surface) = maximized
        && !straight_to_its_tile(session, output, &surface, now)
    {
        super::set_surface_field_maximized(session, &surface, false);
    }
    travel::settle(session);
}

/// The windows of a workspace, without their dialogs and pinned ones.
fn residents<D: SessionDriver>(session: &Session<D>, place: &Place) -> HashSet<WindowId> {
    session
        .windows
        .records()
        .filter(|record| place_of(session, record).as_ref() == Some(place))
        .filter(|record| !super::pins::is_pinned(record))
        .filter(|record| {
            travel::family(session, record.id).is_some_and(|(root, _)| root == record.id)
        })
        .map(|record| record.id)
        .collect()
}

/// Whether the tiles from before can come back: nothing there changed, and the
/// user looks at the same part of the Field.
fn can_resume<D: SessionDriver>(
    session: &Session<D>,
    place: &Place,
    output: &Output,
    middle: Point<f64, Logical>,
    kept: &Kept,
) -> bool {
    let spot = |id| {
        resizing::destination(session, id)
            .or_else(|| Some(travel::client_at_rest(session, session.windows.record(id)?)))
            .map(|client| client.loc)
    };
    let layout = &kept.tiling.layout;
    let Some(monitor) = session.wayland.space.output_geometry(output) else {
        return false;
    };
    let away = middle - kept.tiling.middle;
    let same_view = away.x.abs() < f64::from(monitor.size.w) / 2.0
        && away.y.abs() < f64::from(monitor.size.h) / 2.0;
    same_view
        && kept.still_holds(&residents(session, place), spot)
        && layout.len() <= most(session)
        && layout.tiles().into_iter().all(|id| {
            session
                .windows
                .record(id)
                .is_some_and(|record| may_tile(session, record))
        })
        && room(session, output, middle, layout.tiles()).is_some_and(|room| layout.fits(&room))
}

/// Turn tiling on with everything as it was when it was turned off.
fn resume<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    place: Place,
    middle: Point<f64, Logical>,
    kept: Kept,
    now: Duration,
) {
    let name = output.name();
    let zoom = session.cameras.zoom(&name).unwrap_or(1.0);
    session.cameras.zoom_to(&name, 1.0);
    for id in kept.tiling.layout.tiles() {
        remember(session, id);
    }
    let maximized = session.maximize.surface_on(&name, place.1).cloned();
    session
        .tilings
        .resume(place.clone(), middle, zoom, kept.tiling);
    let focused = session.windows.focused();
    let mut hides_focused = false;
    for (id, behind) in kept.behind {
        hides_focused |= travel::family(session, id)
            .is_some_and(|(_, family)| focused.is_some_and(|focused| family.contains(&focused)));
        put_behind(session, id, behind.by_hand, behind.tiles);
    }
    if hides_focused {
        focus_last_tile(session, &place);
    }
    begun(session, output, maximized, now);
}

/// Let a maximized window that is a tile now go there from where it is, without
/// becoming its floating size first. Returns whether it does.
fn straight_to_its_tile<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    surface: &WlSurface,
    now: Duration,
) -> bool {
    let record = session
        .windows
        .id_for_surface(surface)
        .filter(|id| is_tile(session, *id))
        .and_then(|id| session.windows.record(id))
        .cloned();
    let Some(record) = record else {
        return false;
    };
    let Some(shown) = super::end_maximized_in_place(session, &record, output, now) else {
        return false;
    };
    let motion = glide(session);
    resizing::go_on_from(session, record.id, shown, motion, now);
    true
}

fn turn_off<D: SessionDriver>(session: &mut Session<D>, place: &Place) {
    let windows = residents(session, place);
    let Some(tiling) = session.tilings.stop(place) else {
        return;
    };
    hold_view(session, &place.0);
    // Without `lock-view` the user may have zoomed since, and that stays.
    session
        .cameras
        .zoom_from_rest(&place.0, place.1, tiling.zoom);
    let mut behind = windows
        .iter()
        .filter_map(|id| Some((*id, session.windows.record(*id)?.behind?)))
        .collect::<Vec<_>>();
    behind.sort_by_key(|(_, behind)| behind.order);
    for (id, _) in &behind {
        bring_out(session, *id);
    }
    let targets = tiling
        .layout
        .tiles()
        .into_iter()
        .filter(|id| {
            session
                .windows
                .record(*id)
                .filter(|record| at_ease(session, record))
                .is_some_and(|record| place_of(session, record).as_ref() == Some(place))
        })
        .collect::<Vec<_>>();
    // The others follow once nothing else decides where they are.
    let targets = targets
        .into_iter()
        .filter_map(|id| resting(session, id, true))
        .collect::<Vec<_>>();
    if !tiling.layout.is_empty() {
        let spots = targets.iter().map(|go| (go.id, go.client.loc)).collect();
        let kept = Kept {
            tiling,
            windows,
            behind,
            spots,
        };
        session.tilings.keep(place.clone(), kept);
    }
    resizing::start(session, place, targets, glide(session));
    travel::settle(session);
}

/// Turn tiling on or off for the workspace a monitor shows, or to the other one.
pub(super) fn set<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    on: Option<bool>,
) -> Result<(), &'static str> {
    let place = showing(session, output);
    let was = session.tilings.get(&place).is_some();
    if on == Some(was) {
        return Ok(());
    }
    toggle(session, output);
    if session.tilings.get(&place).is_some() == was {
        return Err("a fullscreen window covers the monitor");
    }
    Ok(())
}

/// Let the focused tile float, or give the focused window a tile.
pub(super) fn toggle_tile<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if !travel::allowed(session) {
        return;
    }
    let Some(record) = super::focused_window_record(session, Some(output)) else {
        return;
    };
    let tiled = tile_place(session, record.id).is_none();
    if let Err(why) = set_tile(session, record.id, tiled) {
        session.show_message(why);
    }
}

/// Give a window a tile, or let it float.
pub(super) fn set_tile<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    tiled: bool,
) -> Result<(), &'static str> {
    let Some(record) = session.windows.record(id).cloned() else {
        return Err("This window is gone");
    };
    if !record.shown() {
        return Err("This window is not on show");
    }
    // One hidden behind the tiles comes out first.
    let was_behind = bring_out(session, id).is_some();
    let tile = tile_place(session, id);
    if tile.is_some() == tiled {
        if was_behind {
            super::focus_window(session, &record.window, SERIAL_COUNTER.next_serial());
        }
        return Ok(());
    }
    if let Some(place) = tile {
        let_float(session, &place, id);
        super::focus_window(session, &record.window, SERIAL_COUNTER.next_serial());
        return Ok(());
    }
    let Some(place) =
        place_of(session, &record).filter(|place| session.tilings.get(place).is_some())
    else {
        return Err("Tiling is off on this workspace");
    };
    if !may_tile(session, &record) {
        Err("This window can only float")
    } else if !in_sight(session, &place) {
        Err("The tiles are out of view")
    } else if !take_tile(session, id) {
        Err("There is no room for another tile")
    } else {
        Ok(())
    }
}

fn let_float<D: SessionDriver>(session: &mut Session<D>, place: &Place, id: WindowId) {
    session.tilings.take_out(place, id);
    settle_floating(session, id, true);
    session.request_redraw();
}

/// Take a window that is about to be pinned out of the tiles, or from behind
/// them. The caller puts it somewhere.
pub(super) fn release<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    if let Some(place) = tile_place(session, id) {
        session.tilings.take_out(&place, id);
    }
    bring_out(session, id);
}

fn next_behind<D: SessionDriver>(session: &Session<D>) -> u64 {
    session
        .windows
        .records()
        .filter_map(|record| record.behind)
        .map(|behind| behind.order + 1)
        .max()
        .unwrap_or(0)
}

/// Hide a window and its dialogs behind the tiles. `tiles` says whether it gets
/// a tile when it comes back.
fn put_behind<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    by_hand: bool,
    tiles: bool,
) {
    let Some((_, family)) = travel::family(session, id) else {
        return;
    };
    let behind = Behind {
        order: next_behind(session),
        by_hand,
        tiles,
    };
    for id in family {
        fade(session, id, true);
        if let Some(record) = session.windows.record_mut(id) {
            record.behind = Some(behind);
            crate::wayland::set_window_hidden(&record.window, true);
        }
    }
    session.request_redraw();
}

/// Let a window shrink and fade away on the spot as it goes behind the tiles,
/// or come back the same way.
fn fade<D: SessionDriver>(session: &mut Session<D>, id: WindowId, leaves: bool) {
    let Some(surface) = session
        .windows
        .record(id)
        .filter(|record| record.shown())
        .map(|record| record.surface.clone())
    else {
        return;
    };
    let way = Way {
        motion: session.settings.tiling.motion,
        away: Point::default(),
        scale: f64::from(session.settings.tiling.covered_scale),
        counts: false,
    };
    let now = crate::frame_clock::monotonic_now();
    session.window_animations.fade(surface, now, leaves, way);
}

/// Show a window that was behind the tiles. Returns what it was like there.
fn bring_out<D: SessionDriver>(session: &mut Session<D>, id: WindowId) -> Option<Behind> {
    let behind = session.windows.record(id)?.behind?;
    let family = travel::family(session, id).map_or_else(|| vec![id], |(_, family)| family);
    for id in family {
        fade(session, id, false);
        if let Some(record) = session.windows.record_mut(id) {
            record.behind = None;
            crate::wayland::set_window_hidden(&record.window, false);
        }
    }
    session.request_redraw();
    Some(behind)
}

/// Runs when a window gets focus: one behind the tiles comes out. It floats
/// again if it floated when the user dropped it. Others get a tile if there is
/// room.
pub(super) fn before_focus<D: SessionDriver>(
    session: &mut Session<D>,
    window: &smithay::desktop::Window,
) {
    let id = window
        .wl_surface()
        .and_then(|surface| session.windows.id_for_surface(surface.as_ref()));
    if let Some(id) = id
        && bring_out(session, id).is_some_and(|behind| behind.tiles)
    {
        arrive(session, id);
    }
}

/// Put the focused window behind the tiles. The space of a tile goes to the
/// others. Returns whether there was one that could.
pub(super) fn drop_behind<D: SessionDriver>(session: &mut Session<D>, output: &str) -> bool {
    if !travel::allowed(session) {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let place = showing(session, output);
    let tiled = session.tilings.get(&place).is_some();
    let focused = super::focused_window_record(session, Some(output))
        .filter(|record| record.shown() && record.behind.is_none());
    let Some(record) = focused else {
        return false;
    };
    if tiled {
        // Dialogs go with their window.
        let Some(root) = travel::family(session, record.id)
            .and_then(|(root, _)| session.windows.record(root))
            .cloned()
        else {
            return false;
        };
        if super::pins::is_pinned(&root) || !at_ease(session, &root) {
            return false;
        }
        let tile = is_tile(session, root.id);
        if tile {
            session.tilings.take_out(&place, root.id);
        }
        put_behind(session, root.id, true, tile);
        focus_last_tile(session, &place);
    } else {
        send_to_back(session, &record);
    }
    travel::settle(session);
    true
}

/// The windows behind the tiles of the workspace a monitor shows, without their
/// dialogs. The last one is the next to come back.
fn behind<'a, D: SessionDriver>(session: &'a Session<D>, output: &str) -> Vec<&'a WindowRecord> {
    let place = showing(session, output);
    let mut waiting = session
        .windows
        .records()
        .filter_map(|record| Some((record.behind?, record)))
        .filter(|(_, record)| place_of(session, record).as_ref() == Some(&place))
        .filter(|(_, record)| {
            travel::family(session, record.id).is_some_and(|(root, _)| root == record.id)
        })
        .collect::<Vec<_>>();
    waiting.sort_by_key(|(behind, _)| (behind.by_hand, behind.order));
    waiting.into_iter().map(|(_, record)| record).collect()
}

/// Get the window back that went behind the tiles last, if there is one.
pub(super) fn fetch_behind<D: SessionDriver>(session: &mut Session<D>, output: &str) -> bool {
    if !travel::allowed(session) {
        return false;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let last = behind(session, output)
        .pop()
        .map(|record| record.window.clone());
    let Some(window) = last else {
        return false;
    };
    super::focus_window(session, &window, SERIAL_COUNTER.next_serial());
    travel::settle(session);
    true
}

fn focus_last_tile<D: SessionDriver>(session: &mut Session<D>, place: &Place) {
    let used = session.windows.last_focus_ms();
    let last = session
        .tilings
        .get(place)
        .into_iter()
        .flat_map(|tiling| tiling.layout.tiles())
        .max_by_key(|id| used.get(id).copied().unwrap_or(0))
        .and_then(|id| session.windows.record(id))
        .map(|record| record.window.clone());
    match (last, travel::output_named(session, &place.0)) {
        (Some(window), _) => {
            super::focus_window(session, &window, SERIAL_COUNTER.next_serial());
        }
        (None, Some(output)) => super::focus_last_on_output(session, &output),
        (None, None) => {}
    }
}

/// Without tiles, a window goes behind the other windows and stays visible.
fn send_to_back<D: SessionDriver>(session: &mut Session<D>, record: &WindowRecord) {
    let Some((_, family)) = travel::family(session, record.id) else {
        return;
    };
    let surfaces = family
        .iter()
        .filter_map(|id| Some(session.windows.record(*id)?.surface.clone()))
        .collect::<Vec<_>>();
    crate::window::lower(&mut session.wayland, &surfaces);
    let used = session.windows.last_focus_ms();
    let next = session
        .windows
        .records()
        .filter(|other| {
            other.shown() && other.output == record.output && !family.contains(&other.id)
        })
        .max_by_key(|other| used.get(&other.id).copied().unwrap_or(0))
        .map(|other| other.window.clone());
    if let Some(next) = next {
        super::focus_window(session, &next, SERIAL_COUNTER.next_serial());
    }
}

/// The focused tile of a monitor, while its layout can change.
fn focused_tile<D: SessionDriver>(session: &Session<D>, output: &str) -> Option<(Place, WindowId)> {
    let record = super::focused_window_record(session, Some(output))?;
    let place = tile_place(session, record.id)?;
    (travel::allowed(session) && at_ease(session, &record)).then_some((place, record.id))
}

/// Change a layout to what `change` makes of it, if every app fits in that.
fn rearrange<D: SessionDriver>(
    session: &mut Session<D>,
    place: &Place,
    how: Change,
    change: impl FnOnce(&Layout, &Room) -> Option<Layout>,
) -> bool {
    let Some((tiling, room)) = session
        .tilings
        .get(place)
        .zip(room_at(session, place, None))
    else {
        return false;
    };
    let Some(next) = change(&tiling.layout, &room).filter(|next| *next != tiling.layout) else {
        return false;
    };
    if !next.fits(&room) {
        session.show_message("These windows can't fit that way");
        return false;
    }
    set_layout(session, place, next, how);
    true
}

/// Stack the focused tile and its neighbour, or put them side by side. Returns
/// whether a tile is focused.
pub(super) fn flip<D: SessionDriver>(session: &mut Session<D>, output: &str) -> bool {
    let Some((place, id)) = focused_tile(session, output) else {
        return false;
    };
    rearrange(session, &place, Change::Moved, |layout, room| {
        Some(layout.flipped(id, room))
    });
    true
}

/// Undo the last change to the tiles a monitor shows. Returns whether there was
/// one.
pub(super) fn undo<D: SessionDriver>(session: &mut Session<D>, output: &str) -> bool {
    let place = showing(session, output);
    if !travel::allowed(session) || covered(session, &place, None) {
        return false;
    }
    let undone = session.tilings.get_mut(&place).is_some_and(Tiling::undo);
    if undone {
        session.request_redraw();
    }
    undone
}

/// Give all tiles equal shares. Returns whether one is focused.
pub(super) fn even_out<D: SessionDriver>(session: &mut Session<D>, output: &str) -> bool {
    let Some((place, _)) = focused_tile(session, output) else {
        return false;
    };
    rearrange(session, &place, Change::Moved, |layout, _| {
        Some(layout.equalized())
    });
    true
}

pub(super) fn side(direction: halley_config::Direction) -> Side {
    match direction {
        halley_config::Direction::Left => Side::Left,
        halley_config::Direction::Right => Side::Right,
        halley_config::Direction::Up => Side::Up,
        halley_config::Direction::Down => Side::Down,
    }
}

/// Move a tile to a side (see [`Layout::moved`]).
pub(super) fn move_tile<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    side: Side,
) -> bool {
    rearrange_around(session, id, |layout, room| layout.moved(id, side, room))
}

/// Trade places with the tile on a side, whatever its size.
pub(super) fn trade_tile<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    side: Side,
) -> bool {
    rearrange_around(session, id, |layout, room| {
        Some(layout.swapped(id, layout.neighbour(id, side, room)?))
    })
}

/// Rearrange the tiles of the workspace a tile is on.
fn rearrange_around<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    change: impl FnOnce(&Layout, &Room) -> Option<Layout>,
) -> bool {
    let ready = session
        .windows
        .record(id)
        .is_some_and(|record| at_ease(session, record));
    let Some(place) = tile_place(session, id).filter(|_| ready) else {
        return false;
    };
    rearrange(session, &place, Change::Moved, change)
}

pub(super) fn move_focused<D: SessionDriver>(session: &mut Session<D>, output: &str, side: Side) {
    if let Some((_, id)) = focused_tile(session, output) {
        move_tile(session, id, side);
    }
}

pub(super) fn trade_focused<D: SessionDriver>(session: &mut Session<D>, output: &str, side: Side) {
    if let Some((_, id)) = focused_tile(session, output) {
        trade_tile(session, id, side);
    }
}

/// Move the gap beside a tile a step in a direction. Between two others, it is
/// the one on the right or below.
pub(super) fn resize_by_step<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    direction: halley_config::Direction,
) -> bool {
    let toward = side(direction);
    let ready = session
        .windows
        .record(id)
        .is_some_and(|record| at_ease(session, record));
    let Some(place) = tile_place(session, id).filter(|_| ready) else {
        return false;
    };
    let step = session.settings.field.resize_step;
    let (after, before) = if toward.after() {
        (toward, toward.opposite())
    } else {
        (toward.opposite(), toward)
    };
    let travel = if toward.after() { step } else { -step };
    rearrange(session, &place, Change::Resized(id), |layout, room| {
        if layout.has_gap(id, after) {
            Some(layout.gap_moved(id, after, travel, room))
        } else {
            layout
                .has_gap(id, before)
                .then(|| layout.gap_moved(id, before, travel, room))
        }
    })
}

/// Put every window of a monitor where its tiling says, before a frame shows
/// them.
pub(super) fn refresh<D: SessionDriver>(session: &mut Session<D>, output: &Output, now: Duration) {
    let name = output.name();
    hold_view(session, &name);
    if !session.tilings.at_rest() {
        session.windows.sync_from_space(&session.wayland.space);
        for workspace in session.workspaces.on(&name).numbers() {
            let place = (name.clone(), workspace);
            leave_out_the_departed(session, &place);
            end_once_empty(session, &place);
        }
        settle_departed(session, &name);
        let place = showing(session, &name);
        if session.tilings.get(&place).is_some() {
            float_what_no_longer_fits(session, &place);
            put_in_place(session, &place);
        }
    }
    clip_to_tiles(session);
    stack(session);
    step_back(session, output, now);
    drag::refresh(session, output, now);
}

/// An app that got a smaller tile than it asks for may go on drawing at its own
/// size, and one that just opened may start with a size of its own. Only what is
/// inside the tile shows, so that it never covers another.
fn clip_to_tiles<D: SessionDriver>(session: &mut Session<D>) {
    let mut caught_up = Vec::new();
    for record in session.windows.records() {
        let too_big = session.tilings.too_big.contains(&record.id);
        let tile = session
            .tilings
            .holding(record.id)
            .and_then(|place| session.tilings.get(&place)?.placed.get(&record.id))
            .map(|client| client.size)
            .filter(|size| {
                let asked = asked(&record.window);
                too_big || size.w < asked.w || size.h < asked.h
            });
        crate::window::clip::set(&record.window, tile);
        let own = record.window.geometry().size;
        if too_big && tile.is_none_or(|tile| own.w <= tile.w && own.h <= tile.h) {
            caught_up.push(record.id);
        }
    }
    for id in caught_up {
        session.tilings.too_big.remove(&id);
    }
}

/// Tiles make way for a window that covers the monitor by shrinking and fading
/// away, and come back the same way.
#[allow(clippy::mutable_key_type)]
fn step_back<D: SessionDriver>(session: &mut Session<D>, output: &Output, now: Duration) {
    let place = showing(session, &output.name());
    let mut windows = HashMap::new();
    if let Some(tiling) = session.tilings.get(&place)
        && session.settings.tiling.hide_covered
        && let Some(cover) = covering(session, output, place.1, now)
    {
        let scale = f64::from(session.settings.tiling.covered_scale);
        for id in tiling.layout.tiles() {
            let family = travel::family(session, id).map_or_else(|| vec![id], |(_, all)| all);
            // A window opened by the one that covers the monitor stays with it.
            let surfaces = family
                .into_iter()
                .filter_map(|id| Some(session.windows.record(id)?.surface.clone()))
                .collect::<Vec<_>>();
            if !surfaces.contains(&cover) {
                let cover = cover.clone();
                windows.extend(surfaces.into_iter().map(|surface| {
                    let cover = cover.clone();
                    (surface, StepBack { cover, scale })
                }));
            }
        }
    }
    session.window_animations.step_back(&output.name(), windows);
}

/// The window that covers a monitor, or is on its way to or from there.
fn covering<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    workspace: halley_core::workspace::WorkspaceNumber,
    now: Duration,
) -> Option<WlSurface> {
    let fullscreen = session
        .windows
        .records()
        .filter(|record| record.shown() && record.output == output.name())
        .map(|record| &record.surface)
        .find(|surface| {
            session
                .fullscreen
                .presentation(surface, output, now)
                .is_some()
        });
    fullscreen
        .or_else(|| session.maximize.surface_on(&output.name(), workspace))
        .cloned()
}

/// Tiles that closed or went somewhere else give their space back.
fn leave_out_the_departed<D: SessionDriver>(session: &mut Session<D>, place: &Place) {
    let Some(tiling) = session.tilings.get(place) else {
        return;
    };
    let held = held(session);
    let gone = tiling
        .layout
        .tiles()
        .into_iter()
        .filter(|id| Some(*id) != held)
        .filter(|id| {
            session
                .windows
                .record(*id)
                .and_then(|record| place_of(session, record))
                .as_ref()
                != Some(place)
        })
        .collect::<Vec<_>>();
    for id in gone {
        session.tilings.take_out(place, id);
    }
}

/// Turn tiling off when the last window of a workspace is gone, since an empty
/// one does not show that it is tiled. One that had no window yet stays tiled.
fn end_once_empty<D: SessionDriver>(session: &mut Session<D>, place: &Place) {
    let Some(tiling) = session.tilings.get(place) else {
        return;
    };
    let (used, tiles) = (tiling.used, !tiling.layout.is_empty());
    let occupied = tiles
        || session
            .windows
            .records()
            .any(|record| belongs(session, record, place));
    if occupied {
        if let Some(tiling) = session.tilings.get_mut(place) {
            tiling.used = true;
        }
    } else if used {
        turn_off(session, place);
    }
}

/// Whether a window is on a workspace, or may still go back there because the
/// user carries it or brought it somewhere else for a while.
fn belongs<D: SessionDriver>(session: &Session<D>, record: &WindowRecord, place: &Place) -> bool {
    let from =
        |carried: &Carried| carried.origin.output == place.0 && carried.origin.workspace == place.1;
    if !record.attached || super::pins::is_pinned(record) {
        return false;
    }
    place_of(session, record).as_ref() == Some(place)
        || record.carried.as_ref().is_some_and(from)
        || browse::remembered(session, record.id)
            .is_some_and(|brought| brought.members.iter().any(|(_, carried)| from(carried)))
}

/// Windows that are no longer tiles, however that came about, get their own
/// size back.
fn settle_departed<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    let departed = session
        .windows
        .records()
        .filter(|record| record.output == output && record.shown() && at_ease(session, record))
        // One behind the tiles keeps its size until it comes back.
        .filter(|record| record.behind.is_none())
        .map(|record| record.id)
        .filter(|id| session.tilings.floating(*id).is_some() && !is_tile(session, *id))
        .collect::<Vec<_>>();
    for id in departed {
        // One that was busy when tiling ended goes back like the others did.
        let ended = session
            .windows
            .record(id)
            .and_then(|record| place_of(session, record))
            .is_some_and(|place| session.tilings.get(&place).is_none());
        settle_floating(session, id, ended);
    }
}

/// A smaller monitor or a lower limit leaves room for fewer tiles. The ones
/// used longest ago float.
fn float_what_no_longer_fits<D: SessionDriver>(session: &mut Session<D>, place: &Place) {
    loop {
        let (Some(tiling), Some(room)) =
            (session.tilings.get(place), room_at(session, place, None))
        else {
            return;
        };
        let layout = &tiling.layout;
        if layout.len() <= 1 || (layout.fits(&room) && layout.len() <= most(session)) {
            return;
        }
        let used = session.windows.last_focus_ms();
        let Some(oldest) = layout
            .tiles()
            .into_iter()
            .min_by_key(|id| used.get(id).copied().unwrap_or(0))
        else {
            return;
        };
        session.tilings.take_out(place, oldest);
        settle_floating(session, oldest, true);
    }
}

fn put_in_place<D: SessionDriver>(session: &mut Session<D>, place: &Place) {
    let resizing = matches!(
        session.interactions.grab(),
        crate::input::grab::Grab::ResizeWindow(_)
    );
    let under_way = session.resizes.under_way(place);
    if under_way && resizing {
        return;
    }
    let (Some(tiling), Some(room)) = (session.tilings.get(place), room_at(session, place, None))
    else {
        return;
    };
    let mut placed = HashMap::new();
    let mut targets = Vec::new();
    let mut changed = false;
    for (id, frame) in tiling.layout.frames(&room) {
        // One that is busy elsewhere is put in place when it comes back.
        let Some(record) = session
            .windows
            .record(id)
            .filter(|record| at_ease(session, record))
        else {
            continue;
        };
        let client = client_rect(session, record, frame);
        let new = tiling.placed.get(&id) != Some(&client);
        changed |= new;
        if new || record.geometry.loc != client.loc {
            targets.push(Target {
                id,
                client,
                opens_there: !tiling.placed.contains_key(&id) && record.geometry.loc == client.loc,
            });
        }
        placed.insert(id, client);
    }
    // They are on their way there already.
    if under_way && !changed {
        return;
    }
    if let Some(tiling) = session.tilings.get_mut(place) {
        tiling.placed = placed;
    }
    let opening = targets.iter().filter(|go| go.opens_there).map(|go| go.id);
    session.tilings.too_big.extend(opening);
    if !targets.is_empty() {
        let motion = glide(session).filter(|_| !resizing);
        resizing::start(session, place, targets, motion);
    }
}

/// Keep tiles below everything that floats.
#[allow(clippy::mutable_key_type)]
fn stack<D: SessionDriver>(session: &mut Session<D>) {
    if session.tilings.is_empty()
        && session.wayland.managed_windows.layers().is_empty()
        && !session.windows.records().any(super::pins::is_pinned)
    {
        return;
    }
    let mut layers = HashMap::new();
    let mut raised = Vec::new();
    for record in session.windows.records().filter(|record| record.shown()) {
        let layer = if let Some(behind) = record.behind {
            // One the user drops is on top until it is gone.
            if behind.by_hand && session.window_animations.is_leaving(&record.surface) {
                continue;
            }
            Layer::Behind
        } else if super::pins::stays(session, record) {
            Layer::Pinned
        } else if is_tile(session, record.id) {
            if at_ease(session, record) {
                Layer::Tile
            } else {
                // Something that covers the monitor, or is being dragged.
                raised.push(record.surface.clone());
                continue;
            }
        } else {
            continue;
        };
        layers.insert(record.surface.clone(), layer);
    }
    let focused = session.wayland.focused_window.clone();
    let before = session.wayland.managed_windows.layers().clone();
    if !crate::window::set_layers(&mut session.wayland, layers.clone()) {
        return;
    }
    for surface in before
        .keys()
        .filter(|surface| !layers.contains_key(*surface))
    {
        if !raised.contains(surface) && focused.as_ref() != Some(surface) {
            continue;
        }
        let window = session
            .windows
            .id_for_surface(surface)
            .and_then(|id| session.windows.record(id))
            .filter(|record| record.shown())
            .map(|record| record.window.clone());
        if let Some(window) = window {
            crate::window::raise_managed(&mut session.wayland, &window);
        }
    }
    session.xwayland.sync_stacking_order(&session.wayland.space);
    session.request_redraw();
}

/// A place in the Field in a monitor's own pixels.
fn on_monitor<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    rect: Rectangle<i32, Logical>,
) -> Option<Rectangle<i32, Physical>> {
    let camera = session.cameras.get(&output.name())?;
    let monitor = session.wayland.space.output_geometry(output)?;
    let scale = f64::from(crate::presentation::camera::scale(camera));
    let middle = monitor.loc.to_f64()
        + Point::from((f64::from(camera.center.x), f64::from(camera.center.y)));
    let half = monitor.size.to_f64().downscale(2.0);
    let at = |x: i32, y: i32| {
        (
            (half.w + (f64::from(x) - middle.x) * scale).round() as i32,
            (half.h + (f64::from(y) - middle.y) * scale).round() as i32,
        )
    };
    let (left, top) = at(rect.loc.x, rect.loc.y);
    let (right, bottom) = at(rect.loc.x + rect.size.w, rect.loc.y + rect.size.h);
    Some(Rectangle::new(
        (left, top).into(),
        (right - left, bottom - top).into(),
    ))
}

/// Whether two or more windows are on show on a monitor, none of them tiles.
pub(super) fn worth_a_hint<D: SessionDriver>(session: &Session<D>, output: &Output) -> bool {
    let place = showing(session, &output.name());
    let suitable = session
        .windows
        .records()
        .filter(|record| record.shown() && record.output == output.name())
        .filter(|record| may_tile(session, record))
        .count();
    session.tilings.get(&place).is_none() && suitable >= 2
}
