//! Tiling with the mouse: letting go of a window over the tiles, and moving
//! the gaps between them.

use std::time::Duration;

use halley_core::field::{Vec2, WindowId};
use halley_core::tiling::{Layout, Side};
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Physical, Rectangle, Size};
use smithay::wayland::seat::WaylandFocus;

use super::super::resizing::{self, Target};
use super::super::{Session, SessionDriver, carry, travel};
use super::{at_ease, frame, in_sight, may_tile, most, on_monitor, rectangle, room_at, tile_place};
use crate::input::grab::{Grab, ResizeHandle, ResizeState, TileResize};
use crate::shell::tiling::Gap;
use crate::window::tilings::{Change, Place};

fn handle_of(side: Side) -> ResizeHandle {
    match side {
        Side::Left => ResizeHandle::Left,
        Side::Right => ResizeHandle::Right,
        Side::Up => ResizeHandle::Top,
        Side::Down => ResizeHandle::Bottom,
    }
}

fn sides_of(handle: ResizeHandle) -> impl Iterator<Item = Side> {
    [
        (handle.moves_left(), Side::Left),
        (handle.moves_right(), Side::Right),
        (handle.moves_top(), Side::Up),
        (handle.moves_bottom(), Side::Down),
    ]
    .into_iter()
    .filter_map(|(moves, side)| moves.then_some(side))
}

/// The point of the Field under the mouse, and the monitor it is on.
fn pointer<D: SessionDriver>(session: &Session<D>) -> Option<(Output, Vec2)> {
    let at = session.pointer.position();
    let output = session.wayland.space.output_under(at).next().cloned()?;
    let camera = session.cameras.get(&output.name())?;
    let monitor = session.wayland.space.output_geometry(&output)?;
    let world = crate::input::grab::screen_to_world_on_output(at, camera, monitor);
    Some((output, world))
}

/// What letting go of a dragged window here makes of the tiles. Only tiles and
/// windows out of the drawer go between them; dragging a floating window just
/// moves it.
fn landing<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
) -> Option<(Output, Place, Layout)> {
    let from_drawer = session
        .shell
        .carry
        .dragged
        .as_ref()
        .is_some_and(|dragged| dragged.id == id);
    if session.tilings.holding(id).is_none()
        && !(from_drawer
            && !carry::over_its_slot(session)
            && may_tile(session, session.windows.record(id)?))
    {
        return None;
    }
    let (output, at) = pointer(session)?;
    let place = super::showing(session, &output.name());
    let layout = &session.tilings.get(&place)?.layout;
    if !in_sight(session, &place) {
        return None;
    }
    let new = !layout.contains(id);
    if new && layout.len() >= most(session) {
        return None;
    }
    let room = room_at(session, &place, Some(id))?;
    let scale = crate::presentation::camera::scale(session.cameras.get(&output.name())?);
    let next = layout.dropped(
        id,
        (f64::from(at.x), f64::from(at.y)),
        frame(travel::view(session, &output)?),
        f64::from(session.settings.tiling.edge_distance) / f64::from(scale.max(0.05)),
        &room,
    )?;
    let useful = next.frames(&room).iter().all(|(tile, frame)| {
        let shrank = layout
            .frame(*tile, &room)
            .is_none_or(|before| frame.w < before.w || frame.h < before.h);
        !shrank || room.useful(*frame)
    });
    (!new || useful).then_some((output, place, next))
}

/// The mouse let go of a window.
pub(in crate::session) fn finished<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    if session.tilings.is_empty() {
        return;
    }
    session.windows.sync_from_space(&session.wayland.space);
    let from = session.tilings.holding(id);
    let from_drawer = session.shell.carry.dragged.is_some();
    if from.is_none() && (!from_drawer || carry::over_its_slot(session)) {
        return;
    }
    if let Some((_, place, layout)) = landing(session, id) {
        if from.is_none() {
            super::remember(session, id);
        }
        let how = if from.as_ref() == Some(&place) {
            Change::Moved
        } else {
            Change::Windows
        };
        if let Some(from) = from.filter(|from| *from != place) {
            session.tilings.take_out(&from, id);
        }
        super::set_layout(session, &place, layout, how);
        return;
    }
    // Let go where it already was, it goes back into its tile.
    if tile_place(session, id).is_some() {
        session.request_redraw();
        return;
    }
    if let Some(from) = from {
        session.tilings.take_out(&from, id);
    }
    float_under_pointer(session, id);
}

/// A window at its own size again, still held by the same part of it.
fn float_under_pointer<D: SessionDriver>(session: &mut Session<D>, id: WindowId) {
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    let Some(place) = super::place_of(session, &record) else {
        return;
    };
    let Some(Target { mut client, .. }) = super::resting(session, id, false) else {
        return;
    };
    if let Some((_, at)) = pointer(session) {
        let width = record.window.geometry().size.w.max(1) as f32;
        let along = ((at.x - client.loc.x as f32) / width).clamp(0.0, 1.0);
        client.loc.x = (at.x - along * client.size.w as f32).round() as i32;
    }
    let motion = super::glide(session);
    resizing::start(
        session,
        &place,
        vec![Target {
            id,
            client,
            opens_there: false,
        }],
        motion,
    );
}

/// The sides of a tile with a gap to another one, and how wide that is.
pub(crate) fn gaps<D: SessionDriver>(
    session: &Session<D>,
    surface: &WlSurface,
) -> Vec<(ResizeHandle, i32)> {
    if session.tilings.is_empty() {
        return Vec::new();
    }
    let found = session
        .windows
        .id_for_surface(surface)
        .and_then(|id| Some((session.windows.record(id)?, tile_place(session, id)?)))
        .filter(|(record, _)| at_ease(session, record))
        .and_then(|(record, place)| Some((record.id, session.tilings.get(&place)?)));
    let Some((id, tiling)) = found else {
        return Vec::new();
    };
    let gap = super::gap(session);
    Side::ALL
        .into_iter()
        .filter(|side| tiling.layout.has_gap(id, *side))
        .map(|side| (handle_of(side), gap))
        .collect()
}

/// Resizing a tile moves the gaps around it. An edge without one stands for the
/// edge across. `None` for a window that is no tile.
pub(in crate::session) fn resize<D: SessionDriver>(
    session: &Session<D>,
    id: WindowId,
    handle: ResizeHandle,
) -> Option<TileResize> {
    let place = tile_place(session, id)?;
    let layout = session.tilings.get(&place)?.layout.clone();
    let sides = sides_of(handle)
        .filter_map(|side| {
            [side, side.opposite()]
                .into_iter()
                .find(|side| layout.has_gap(id, *side))
        })
        .collect::<Vec<_>>();
    Some(TileResize {
        id,
        place,
        layout,
        sides,
    })
}

/// The edges a resize really moves.
pub(in crate::session) fn handle(resize: &TileResize) -> Option<ResizeHandle> {
    let has = |side| resize.sides.contains(&side);
    let (left, right) = (has(Side::Left), has(Side::Right));
    Some(match (left, right, has(Side::Up), has(Side::Down)) {
        (true, _, true, _) => ResizeHandle::TopLeft,
        (_, true, true, _) => ResizeHandle::TopRight,
        (true, _, _, true) => ResizeHandle::BottomLeft,
        (_, true, _, true) => ResizeHandle::BottomRight,
        (true, ..) => ResizeHandle::Left,
        (_, true, ..) => ResizeHandle::Right,
        (_, _, true, _) => ResizeHandle::Top,
        (_, _, _, true) => ResizeHandle::Bottom,
        _ => return None,
    })
}

/// The mouse pulled a tile to where it would now be `size` on its own.
pub(in crate::session) fn resize_to<D: SessionDriver>(
    session: &mut Session<D>,
    drag: &ResizeState,
    resize: &TileResize,
    size: Size<i32, Logical>,
) {
    let Some(room) = room_at(session, &resize.place, None) else {
        return;
    };
    let Some(tiling) = session.tilings.get(&resize.place) else {
        return;
    };
    // Windows may have come or gone since the drag began.
    if tiling.layout.tiles() != resize.layout.tiles() {
        return;
    }
    // Not as a `Size`, which cannot be negative.
    let grown = size.to_point() - drag.start_rect.size.to_point();
    let mut layout = resize.layout.clone();
    for side in &resize.sides {
        let travel = match side {
            Side::Left => -grown.x,
            Side::Right => grown.x,
            Side::Up => -grown.y,
            Side::Down => grown.y,
        };
        layout = layout.gap_moved(resize.id, *side, travel, &room);
    }
    let how = Change::Dragged(resize.layout.clone());
    super::set_layout(session, &resize.place, layout, how);
}

/// A press on a gap. The second one in a row gives all tiles equal shares.
pub(in crate::session) fn pressed<D: SessionDriver>(
    session: &mut Session<D>,
    window: &smithay::desktop::Window,
    handle: ResizeHandle,
) -> bool {
    let now = crate::frame_clock::monotonic_now();
    let gap = window
        .wl_surface()
        .and_then(|surface| session.windows.id_for_surface(&surface))
        .and_then(|tile| {
            let resize = resize(session, tile, handle)?;
            let side = *resize.sides.first()?;
            Some((Gap { tile, side }, resize.place))
        });
    let Some((gap, place)) = gap else {
        session.shell.tiling.last_press = None;
        return false;
    };
    let patience = Duration::from_millis(u64::from(session.settings.input.double_click_ms));
    let again = session
        .shell
        .tiling
        .last_press
        .is_some_and(|(last, at)| last == gap && now.saturating_sub(at) <= patience);
    session.shell.tiling.last_press = (!again).then_some((gap, now));
    if again {
        super::rearrange(session, &place, Change::Moved, |layout, _| {
            Some(layout.equalized())
        });
    }
    again
}

/// The gap the mouse is on, or moving.
fn hovered<D: SessionDriver>(session: &Session<D>) -> Option<Gap> {
    if session.tilings.is_empty() {
        return None;
    }
    match session.interactions.grab() {
        Grab::ResizeWindow(state) => {
            let resize = state.tile.as_ref()?;
            Some(Gap {
                tile: resize.id,
                side: *resize.sides.first()?,
            })
        }
        Grab::None => {
            let route = super::super::pointer::route_client(session)?;
            let crate::input::pointer::PointerTarget::Decoration {
                window,
                hit: crate::titlebar::Hit::Resize(handle),
            } = route.target
            else {
                return None;
            };
            let surface = window.wl_surface()?;
            let tile = session.windows.id_for_surface(&surface)?;
            let (_, side) = gaps(session, &surface)
                .into_iter()
                .filter_map(|(gap, _)| {
                    let side = sides_of(gap).next()?;
                    (gap == handle).then_some((gap, side))
                })
                .next()?;
            Some(Gap { tile, side })
        }
        _ => None,
    }
}

/// Where the handle of a gap is on a monitor.
fn handle_on<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    hovered: Gap,
) -> Option<Rectangle<i32, Physical>> {
    let place = tile_place(session, hovered.tile)
        .filter(|place| *place == super::showing(session, &output.name()))?;
    let room = room_at(session, &place, None)?;
    let own = session
        .tilings
        .get(&place)?
        .layout
        .frame(hovered.tile, &room)?;
    let tile = rectangle(own);
    // The gap along the whole side of the tile.
    let mut strip = tile;
    match hovered.side {
        Side::Left => (strip.loc.x, strip.size.w) = (tile.loc.x - room.gap, room.gap),
        Side::Right => (strip.loc.x, strip.size.w) = (tile.loc.x + tile.size.w, room.gap),
        Side::Up => (strip.loc.y, strip.size.h) = (tile.loc.y - room.gap, room.gap),
        Side::Down => (strip.loc.y, strip.size.h) = (tile.loc.y + tile.size.h, room.gap),
    }
    let strip = on_monitor(session, output, strip)?;
    let config = &session.settings.tiling;
    let upright = matches!(hovered.side, Side::Left | Side::Right);
    let size: Size<i32, Physical> = if upright {
        (
            config.handle_width,
            config.handle_length.min(strip.size.h / 2),
        )
    } else {
        (
            config.handle_length.min(strip.size.w / 2),
            config.handle_width,
        )
    }
    .into();
    (size.w > 0 && size.h > 0).then(|| {
        let corner = (
            strip.loc.x + (strip.size.w - size.w) / 2,
            strip.loc.y + (strip.size.h - size.h) / 2,
        );
        Rectangle::new(corner.into(), size)
    })
}

/// Work out what the next frame of a monitor shows of a drag.
pub(super) fn refresh<D: SessionDriver>(session: &mut Session<D>, output: &Output, _now: Duration) {
    let name = output.name();
    let outline = super::held(session)
        .filter(|_| !session.tilings.is_empty())
        .and_then(|id| Some((id, landing(session, id)?)))
        .filter(|(_, (on, ..))| on == output)
        .and_then(|(id, (_, place, layout))| {
            let frame = layout.frame(id, &room_at(session, &place, Some(id))?)?;
            on_monitor(session, output, rectangle(frame))
        });
    let handle = hovered(session).and_then(|gap| handle_on(session, output, gap));
    let shown = &mut session.shell.tiling;
    for (kept, new) in [(&mut shown.outline, outline), (&mut shown.handle, handle)] {
        match new {
            Some(rect) => *kept = Some((name.clone(), rect)),
            // Another monitor may be the one that shows it.
            None if kept.as_ref().is_some_and(|(on, _)| *on == name) => *kept = None,
            None => {}
        }
    }
}
