use halley_core::field::Vec2;
use halley_core::focus::Direction;
use smithay::utils::{IsAlive, SERIAL_COUNTER};

use super::{Session, SessionDriver};

fn focus_direction(direction: halley_config::Direction) -> Direction {
    match direction {
        halley_config::Direction::Left => Direction::Left,
        halley_config::Direction::Right => Direction::Right,
        halley_config::Direction::Up => Direction::Up,
        halley_config::Direction::Down => Direction::Down,
    }
}

fn output_local_center(world: Vec2, output_origin: (i32, i32)) -> Vec2 {
    Vec2 {
        x: world.x - output_origin.0 as f32,
        y: world.y - output_origin.1 as f32,
    }
}

fn output_geometry_center(
    geometry: smithay::utils::Rectangle<i32, smithay::utils::Logical>,
) -> (f64, f64) {
    (
        f64::from(geometry.loc.x) + f64::from(geometry.size.w) * 0.5,
        f64::from(geometry.loc.y) + f64::from(geometry.size.h) * 0.5,
    )
}

/// Moves the compositor pointer to the center of a named output. Presentation
/// navigation uses this after activation so a cross-output jump never leaves
/// the pointer behind on a different monitor.
pub(crate) fn center_pointer_on_output<D: SessionDriver>(
    session: &mut Session<D>,
    output_name: &str,
) -> bool {
    let Some(output) = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == output_name)
        .cloned()
    else {
        return false;
    };
    let Some(geometry) = session.wayland.space.output_geometry(&output) else {
        return false;
    };
    super::pointer::release_for_compositor_warp(session);
    session
        .pointer
        .set_position(output_geometry_center(geometry));
    session.cursor_policy.pointer_activity();
    super::pointer::update_client_state(session, session.start_time.elapsed().as_millis() as u32);
    session.request_output_redraw(&output);
    true
}

/// Select the window's output, then use normal restore/focus. Explicit search
/// retrieval centers the target; taskbar activation retains minimal reveal
/// behavior.
pub(crate) fn activate_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: halley_core::field::WindowId,
    center: bool,
) -> bool {
    let Some(record) = session
        .windows
        .record(id)
        .filter(|record| {
            record.attached
                && record.window.alive()
                && !crate::window::closing::pending(&record.window)
        })
        .cloned()
    else {
        return false;
    };
    if !super::workspaces::reveal(session, id) {
        return false;
    }
    let output_name =
        crate::wayland::window_output_name(&record.window).unwrap_or_else(|| record.output.clone());
    let Some(output) = session
        .wayland
        .space
        .outputs()
        .find(|o| o.name() == output_name)
        .cloned()
    else {
        return false;
    };
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    if center {
        crate::session::reveal::focus_and_center_window(session, id, SERIAL_COUNTER.next_serial())
    } else {
        crate::session::reveal::focus_or_reveal_window(
            session,
            id,
            SERIAL_COUNTER.next_serial(),
            true,
        )
    }
}

fn directional_field_window_is_eligible(
    output_name: &str,
    field_visible: bool,
    record: Option<(&str, bool)>,
) -> bool {
    field_visible && record.is_some_and(|(output, attached)| attached && output == output_name)
}

fn field_window_is_eligible_on_output<D: SessionDriver>(
    session: &Session<D>,
    id: halley_core::field::WindowId,
    output_name: &str,
) -> bool {
    let record = session
        .windows
        .record(id)
        .filter(|record| {
            record.in_sight()
                && !super::tiling::out_of_reach(session, record)
                && !crate::window::closing::pending(&record.window)
        })
        .map(|record| (record.output.as_str(), record.shown()));
    directional_field_window_is_eligible(
        output_name,
        session.windows.field().is_visible(id),
        record,
    )
}

/// Where a window is in the Field, as it is seen.
fn window_rect<D: SessionDriver>(
    session: &Session<D>,
    id: halley_core::field::WindowId,
) -> Option<halley_core::focus::Rect> {
    let record = session.windows.record(id)?;
    if !super::pins::is_pinned(record) {
        return halley_core::focus::window_field_rect(session.windows.field(), id);
    }
    let rect = super::pins::in_field(session, record, record.geometry);
    Some(halley_core::focus::Rect {
        x: rect.loc.x as f32,
        y: rect.loc.y as f32,
        w: rect.size.w as f32,
        h: rect.size.h as f32,
    })
}

/// Selects a directional neighbour in the output's Field. Windows
/// participate using their visible bounds.
pub(super) fn focus_directional_field<D: SessionDriver>(
    session: &mut Session<D>,
    output_name: &str,
    direction: halley_config::Direction,
) -> bool {
    // Directional Field focus must not punch through another presentation's
    // camera ownership (fullscreen or maximize).
    if session.cameras.get(output_name).is_none() || session.cameras.is_presenting(output_name) {
        return false;
    }
    let current = session
        .windows
        .focused()
        .filter(|id| field_window_is_eligible_on_output(session, *id, output_name))
        .or_else(|| {
            session
                .windows
                .focused_on_output(output_name)
                .filter(|id| field_window_is_eligible_on_output(session, *id, output_name))
        });
    let Some(current) = current else {
        return false;
    };
    let Some(current_rect) = window_rect(session, current) else {
        return false;
    };
    let direction = focus_direction(direction);
    let target = session
        .windows
        .field()
        .windows()
        .keys()
        .copied()
        .filter(|id| {
            *id != current && field_window_is_eligible_on_output(session, *id, output_name)
        })
        .filter_map(|id| {
            let rect = window_rect(session, id)?;
            let score =
                halley_core::focus::directional_candidate_score(current_rect, rect, direction)?;
            Some((score, id.as_u64(), id))
        })
        .min_by(|a, b| {
            a.0.0
                .total_cmp(&b.0.0)
                .then_with(|| a.0.1.total_cmp(&b.0.1))
                .then_with(|| a.0.2.total_cmp(&b.0.2))
                .then_with(|| a.0.3.total_cmp(&b.0.3))
                .then_with(|| a.1.cmp(&b.1))
        })
        .map(|(_, _, id)| id);

    target.is_some_and(|id| {
        crate::session::reveal::focus_or_reveal_window(
            session,
            id,
            SERIAL_COUNTER.next_serial(),
            true,
        )
    })
}

/// Focuses the output's most recent Field window and pans that output's camera
/// to its stored center. It never changes window geometry, and camera ownership makes this a no-op in
/// fullscreen and maximized presentations.
pub(super) fn center_last_focused<D: SessionDriver>(
    session: &mut Session<D>,
    output_name: &str,
) -> bool {
    let Some(id) = session.windows.focused_on_output(output_name) else {
        return false;
    };
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    let Some(field_window) = session.windows.field().window(id) else {
        return false;
    };
    if !record.shown() || record.output != output_name || super::pins::is_pinned(&record) {
        return false;
    }
    let Some(output) = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == output_name)
        .cloned()
    else {
        return false;
    };
    let Some(output_geometry) = session.wayland.space.output_geometry(&output) else {
        return false;
    };
    let target = output_local_center(
        field_window.pos,
        (output_geometry.loc.x, output_geometry.loc.y),
    );
    let Some(camera) = session.cameras.get_mut(output_name) else {
        return false;
    };
    camera.pan_vel = Vec2 { x: 0.0, y: 0.0 };
    camera.target_center = target;

    super::focus_window(session, &record.window, SERIAL_COUNTER.next_serial());
    session.request_redraw();
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directional_field_eligibility_needs_a_visible_window_on_the_output() {
        assert!(directional_field_window_is_eligible(
            "DP-2",
            true,
            Some(("DP-2", true)),
        ));
        assert!(!directional_field_window_is_eligible(
            "DP-2",
            true,
            Some(("DP-1", true)),
        ));
        assert!(!directional_field_window_is_eligible(
            "DP-2",
            true,
            Some(("DP-2", false)),
        ));
        assert!(!directional_field_window_is_eligible(
            "DP-2",
            false,
            Some(("DP-2", true)),
        ));
    }

    #[test]
    fn maps_config_directions_to_field_directions() {
        assert_eq!(
            focus_direction(halley_config::Direction::Left),
            Direction::Left
        );
        assert_eq!(
            focus_direction(halley_config::Direction::Right),
            Direction::Right
        );
        assert_eq!(focus_direction(halley_config::Direction::Up), Direction::Up);
        assert_eq!(
            focus_direction(halley_config::Direction::Down),
            Direction::Down
        );
    }

    #[test]
    fn output_pointer_center_uses_global_layout_coordinates() {
        let secondary = smithay::utils::Rectangle::new((2560, -120).into(), (1920, 1200).into());

        assert_eq!(output_geometry_center(secondary), (3520.0, 480.0));
    }

    #[test]
    fn centering_converts_global_field_position_to_output_local_camera_position() {
        assert_eq!(
            output_local_center(
                Vec2 {
                    x: 2080.0,
                    y: 500.0
                },
                (1280, 0)
            ),
            Vec2 { x: 800.0, y: 500.0 }
        );
    }
}
