//! Moving and resizing windows on the Field, from the keyboard, scripts and
//! drags.

use halley_core::field::{Vec2, WindowId};
use smithay::output::Output;
use smithay::utils::{Logical, Point, Rectangle};
use smithay::wayland::seat::WaylandFocus;

use super::{Session, SessionDriver, resolve_window};

pub(crate) fn set_output<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    output: &Output,
) {
    let changed = session
        .windows
        .record(id)
        .is_some_and(|record| record.output != output.name());
    if !changed {
        return;
    }
    let window = session
        .windows
        .record(id)
        .map(|record| record.window.clone());
    if let Some(record) = session.windows.record_mut(id) {
        record.output = output.name();
    }
    if let Some(window) = window {
        crate::wayland::set_window_output(&window, output);
        // Pointer hover is suspended during a drag. Keep keyboard actions on
        // the moved focus owner instead of the previous monitor's MRU window.
        let owns_client_focus = window.wl_surface().is_some_and(|surface| {
            session.wayland.focused_window.as_ref() == Some(surface.as_ref())
        });
        if owns_client_focus
            || (session.wayland.focused_window.is_none() && session.windows.focused() == Some(id))
        {
            crate::wayland::focus::select_output(&mut session.wayland, output);
        }
    }
    // Stops there: this window is on the monitor now.
    if let Some(partner) = session.joins.partner(id) {
        set_output(session, partner, output);
    }
}

/// Moves a window so its centre is at `center` in the Field, without changing
/// its size or stacking.
pub(crate) fn move_window_center<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    center: Vec2,
) -> bool {
    session.windows.sync_from_space(&session.wayland.space);
    let Some(record) = session.windows.record(id) else {
        return false;
    };
    if !record.shown()
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.is_maximized_or_pending(&record.surface)
    {
        return false;
    }
    let window = record.window.clone();
    let record_location = record.geometry.loc;
    let geometry = centered_rect(center, record.geometry.size);
    if geometry == record.geometry {
        return false;
    }
    if let Some(field_window) = session.windows.field_mut().window_mut(id) {
        field_window.pos = center;
    }
    // `Space::map_element` would also raise the window.
    session
        .wayland
        .space
        .relocate_element(&window, geometry.loc);
    let delta = geometry.loc - record_location;
    super::join::moved(session, id, delta);
    if let Some(record) = session.windows.record_mut(id) {
        record.geometry = geometry;
    }
    if crate::xwayland::is_x11(&window) {
        crate::xwayland::configure_window(session, &window, geometry);
    }
    session.request_redraw();
    true
}

fn centered_rect(
    position: Vec2,
    size: smithay::utils::Size<i32, Logical>,
) -> Rectangle<i32, Logical> {
    Rectangle::new(
        (
            (position.x - size.w as f32 * 0.5).round() as i32,
            (position.y - size.h as f32 * 0.5).round() as i32,
        )
            .into(),
        size,
    )
}

pub(crate) fn transfer_window<D: SessionDriver>(
    session: &mut Session<D>,
    direction: halley_config::Direction,
) -> Result<(), String> {
    if !super::pointer::transfer_pointer_available(session) {
        return Err("finish the pointer drag or unlock the pointer before transferring".into());
    }
    let source = crate::wayland::focus::selected_output(&session.wayland)
        .cloned()
        .ok_or("no selected monitor")?;
    session.windows.sync_from_space(&session.wayland.space);
    let id = session
        .windows
        .focused_on_output(&source.name())
        .ok_or("no selected Field window")?;
    let record = session
        .windows
        .record(id)
        .cloned()
        .ok_or("selected object is not a window")?;
    if record.output != source.name() {
        return Err("selected window is not in this Field".into());
    }
    let surface = record
        .window
        .wl_surface()
        .ok_or("window surface unavailable")?;
    if session
        .fullscreen
        .is_fullscreen_or_pending(surface.as_ref())
        || session.maximize.contains(surface.as_ref())
    {
        return Err("restore fullscreen or maximized window before transferring".into());
    }
    let target = crate::wayland::focus::adjacent_output(&session.wayland.space, &source, direction)
        .ok_or("no monitor in that direction")?;
    let center = session
        .cameras
        .get_mut(&target.name())
        .ok_or("destination camera unavailable")?
        .center;
    let geometry = session
        .wayland
        .space
        .output_geometry(&target)
        .ok_or("destination geometry unavailable")?;
    let mut center = transfer_center(center, (geometry.loc.x, geometry.loc.y));
    if let Some(join) = session.joins.of(id) {
        // The middle of both windows goes to the middle of the view.
        let (own, outer) = (super::travel::frame_at_rest(session, &record), join.outer());
        center.x += (own.loc.x + own.size.w / 2 - outer.x - outer.w / 2) as f32;
        center.y += (own.loc.y + own.size.h / 2 - outer.y - outer.h / 2) as f32;
    }
    set_output(session, id, &target);
    move_window_center(session, id, center);
    crate::wayland::focus::select_output(&mut session.wayland, &target);
    let serial = smithay::utils::SERIAL_COUNTER.next_serial();
    super::reveal::focus_or_reveal_window(session, id, serial, true);
    super::pointer::warp_after_transfer(
        session,
        (
            geometry.loc.x as f64 + geometry.size.w as f64 * 0.5,
            geometry.loc.y as f64 + geometry.size.h as f64 * 0.5,
        ),
    );
    session.request_redraw();
    Ok(())
}

fn transfer_center(camera: Vec2, origin: (i32, i32)) -> Vec2 {
    Vec2 {
        x: camera.x + origin.0 as f32,
        y: camera.y + origin.1 as f32,
    }
}

pub(crate) fn move_selected_direction<D: SessionDriver>(
    session: &mut Session<D>,
    direction: halley_config::Direction,
    output: Option<&str>,
) -> bool {
    move_selected(session, direction, None, output)
}

pub(crate) fn move_selected_by<D: SessionDriver>(
    session: &mut Session<D>,
    direction: halley_config::Direction,
    distance: u32,
    output: Option<&str>,
) -> bool {
    move_selected(session, direction, Some(distance), output)
}

fn move_selected<D: SessionDriver>(
    session: &mut Session<D>,
    direction: halley_config::Direction,
    distance: Option<u32>,
    output: Option<&str>,
) -> bool {
    session.windows.sync_from_space(&session.wayland.space);
    let Ok(id) = resolve_window(session, None, output) else {
        return false;
    };
    let direction = match direction {
        halley_config::Direction::Left => halley_ipc::WindowMoveDirection::Left,
        halley_config::Direction::Right => halley_ipc::WindowMoveDirection::Right,
        halley_config::Direction::Up => halley_ipc::WindowMoveDirection::Up,
        halley_config::Direction::Down => halley_ipc::WindowMoveDirection::Down,
    };
    move_window(session, id, direction, distance)
}

pub(crate) fn resize_selected_direction<D: SessionDriver>(
    session: &mut Session<D>,
    direction: halley_config::Direction,
    output: Option<&str>,
) -> bool {
    session.windows.sync_from_space(&session.wayland.space);
    let Ok(id) = resolve_window(session, None, output) else {
        return false;
    };
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    if session.joins.of(id).is_some() {
        return super::join::resize_by_step(session, id, direction);
    }
    if super::window_user_pinned(session, id)
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.contains(&record.surface)
    {
        return false;
    }
    let Some(current) = session.wayland.space.element_geometry(&record.window) else {
        return false;
    };
    let requested = keyboard_resize_dimensions(current.size, direction, &session.settings.field);
    let size = if crate::xwayland::is_x11(&record.window) {
        crate::xwayland::constrain_window_size(&record.window, requested)
    } else {
        requested
    };
    if size == current.size {
        return false;
    }
    // Resize from the visible position, just as a pointer resize does. Changing
    // size would otherwise invalidate the move animation and expose its endpoint.
    super::settle_window_movement(session, &record.window);
    let Some(current) = session.wayland.space.element_geometry(&record.window) else {
        return false;
    };
    if let Some(toplevel) = record.window.toplevel() {
        toplevel.with_pending_state(|pending| pending.size = Some(size));
        toplevel.send_pending_configure();
    } else {
        crate::xwayland::configure_window(
            session,
            &record.window,
            Rectangle::new(current.loc, size),
        );
    }
    session.request_redraw();
    true
}

fn keyboard_resize_dimensions(
    size: smithay::utils::Size<i32, Logical>,
    direction: halley_config::Direction,
    field: &halley_config::Field,
) -> smithay::utils::Size<i32, Logical> {
    let step = field.resize_step;
    // A window that is already smaller than the minimum never grows from
    // being asked to shrink.
    let shrink = |length: i32, min: i32| length.saturating_sub(step).max(min.min(length));
    let (width, height) = match direction {
        halley_config::Direction::Left => (shrink(size.w, field.min_window_width), size.h),
        halley_config::Direction::Right => (size.w.saturating_add(step), size.h),
        halley_config::Direction::Up => (size.w, shrink(size.h, field.min_window_height)),
        halley_config::Direction::Down => (size.w, size.h.saturating_add(step)),
    };
    (width, height).into()
}

pub(super) fn move_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    direction: halley_ipc::WindowMoveDirection,
    distance: Option<u32>,
) -> bool {
    if distance.is_some_and(|distance| distance == 0 || distance > i32::MAX as u32) {
        return false;
    }
    let step = distance.map_or(session.settings.field.move_step, |distance| distance as i32);
    let delta = match direction {
        halley_ipc::WindowMoveDirection::Left => (-step, 0),
        halley_ipc::WindowMoveDirection::Right => (step, 0),
        halley_ipc::WindowMoveDirection::Up => (0, -step),
        halley_ipc::WindowMoveDirection::Down => (0, step),
    };
    place_window(session, id, Destination::Offset(delta))
}

pub(super) enum Destination {
    /// Relative to where the window is.
    Offset((i32, i32)),
    /// Top-left corner of the client area.
    At(Point<i32, Logical>),
}

pub(super) fn place_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    destination: Destination,
) -> bool {
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    if super::window_user_pinned(session, id)
        || !record.shown()
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.contains(&record.surface)
        || crate::input::grab::belongs_to_surface(session.interactions.grab(), &record.surface)
    {
        return false;
    }
    let Some(current) = session.wayland.space.element_geometry(&record.window) else {
        return false;
    };
    let next: Point<i32, Logical> = match destination {
        Destination::Offset((dx, dy)) => (
            current.loc.x.saturating_add(dx),
            current.loc.y.saturating_add(dy),
        )
            .into(),
        Destination::At(point) => point,
    };
    if !frame_fits_coordinates(session, &record.window, Rectangle::new(next, current.size)) {
        return false;
    }
    glide_partner(session, id, next - current.loc);
    if next != current.loc {
        session.window_animations.move_window(
            record.surface.clone(),
            crate::frame_clock::monotonic_now(),
            current,
            Rectangle::new(next, current.size),
        );
    }
    session.wayland.space.relocate_element(&record.window, next);
    if crate::xwayland::is_x11(&record.window) {
        crate::xwayland::configure_window(
            session,
            &record.window,
            Rectangle::new(next, current.size),
        );
    }
    session.request_redraw();
    true
}

/// Move the window joined to `id` along with it.
fn glide_partner<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    delta: Point<i32, Logical>,
) {
    let partner = session
        .joins
        .partner(id)
        .and_then(|partner| session.windows.record(partner))
        .cloned();
    if let Some(partner) = partner
        && let Some(current) = session.wayland.space.element_geometry(&partner.window)
    {
        session.window_animations.move_window(
            partner.surface.clone(),
            crate::frame_clock::monotonic_now(),
            current,
            Rectangle::new(current.loc + delta, current.size),
        );
        super::join::moved(session, id, delta);
    }
}

/// Whether a window and its frame stay inside the coordinates the compositor
/// can represent.
fn frame_fits_coordinates<D: SessionDriver>(
    session: &Session<D>,
    window: &smithay::desktop::Window,
    client: Rectangle<i32, Logical>,
) -> bool {
    let (left, right, top, bottom) = crate::titlebar::frame_extents(
        window,
        &session.settings.decorations,
        &session.settings.font,
    );
    client.loc.x.checked_sub(left).is_some()
        && client.loc.y.checked_sub(top).is_some()
        && client
            .loc
            .x
            .checked_add(client.size.w)
            .and_then(|x| x.checked_add(right))
            .is_some()
        && client
            .loc
            .y
            .checked_add(client.size.h)
            .and_then(|y| y.checked_add(bottom))
            .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_uses_destination_monitor_origin_and_current_pan() {
        let camera = Vec2 {
            x: 300.0,
            y: -150.0,
        };
        assert_eq!(
            transfer_center(camera, (1920, 100)),
            Vec2 {
                x: 2220.0,
                y: -50.0
            }
        );
        assert_eq!(
            transfer_center(camera, (-2560, -1080)),
            Vec2 {
                x: -2260.0,
                y: -1230.0
            }
        );
    }

    #[test]
    fn keyboard_resize_uses_directional_axes_and_the_smallest_size() {
        use halley_config::Direction::{Down, Left, Right, Up};
        let field = halley_config::Field {
            resize_step: 50,
            min_window_width: 90,
            min_window_height: 70,
            ..Default::default()
        };
        let resized = |size: (i32, i32), direction| {
            let size = keyboard_resize_dimensions(size.into(), direction, &field);
            (size.w, size.h)
        };
        assert_eq!(resized((800, 600), Left), (750, 600));
        assert_eq!(resized((800, 600), Right), (850, 600));
        assert_eq!(resized((800, 600), Up), (800, 550));
        assert_eq!(resized((800, 600), Down), (800, 650));
        assert_eq!(resized((100, 80), Left), (90, 80));
        assert_eq!(resized((100, 80), Up), (100, 70));
        assert_eq!(resized((60, 80), Left), (60, 80));
    }
}
