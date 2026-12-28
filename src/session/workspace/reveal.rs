//! Bringing windows into view: focusing one and moving the camera to it, and
//! panning the camera from the keyboard.

use halley_core::field::{Vec2, WindowId};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Rectangle};

use super::{Session, SessionDriver};

pub(crate) fn pan_after_close_restore<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    policy: halley_config::CloseRestorePan,
) {
    if policy == halley_config::CloseRestorePan::Never {
        return;
    }
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    if super::pins::is_pinned(&record)
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.contains(&record.surface)
    {
        return;
    }
    let Some(output) = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == record.output)
        .cloned()
    else {
        return;
    };
    let Some(output_geometry) = session.wayland.space.output_geometry(&output) else {
        return;
    };
    let Some(view) = session.cameras.view(&record.output) else {
        return;
    };
    let geometry = session
        .wayland
        .space
        .element_geometry(&record.window)
        .unwrap_or(record.geometry);
    let viewport = crate::presentation::camera::world_viewport(view, output_geometry);
    let delta = match policy {
        halley_config::CloseRestorePan::Never => return,
        halley_config::CloseRestorePan::IfOffscreen => {
            if viewport.intersection(geometry).is_some() {
                return;
            }
            minimal_reveal_delta(viewport, geometry, 24)
        }
        halley_config::CloseRestorePan::Always => Vec2 {
            x: geometry.loc.x as f32 + geometry.size.w as f32 * 0.5
                - (viewport.loc.x as f32 + viewport.size.w as f32 * 0.5),
            y: geometry.loc.y as f32 + geometry.size.h as f32 * 0.5
                - (viewport.loc.y as f32 + viewport.size.h as f32 * 0.5),
        },
    };
    if let Some(camera) = session.cameras.get_mut(&record.output) {
        camera.pan_vel = Vec2 { x: 0.0, y: 0.0 };
        camera.target_center = Vec2 {
            x: camera.center.x + delta.x,
            y: camera.center.y + delta.y,
        };
    }
}

/// Focus and raise a presentation-navigation target, then smoothly place its
/// center at the output center. Used by explicit spatial retrieval.
pub(crate) fn focus_and_center_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    serial: smithay::utils::Serial,
) -> bool {
    focus_navigation_window(session, id, serial, true)
}

/// Alt+Tab raises an onscreen target in place. Only a target needing a reveal
/// may release presentation ownership on its output. See docs/alt-tab.md.
pub(crate) fn focus_cycle_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    serial: smithay::utils::Serial,
) -> bool {
    focus_navigation_window(session, id, serial, false)
}

/// Uncover a monitor for `surface`: a fullscreen game there pauses, and
/// anything else leaves fullscreen.
pub(super) fn yield_fullscreen<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    surface: &WlSurface,
) {
    let candidates = session.fullscreen.navigation_candidates(output, surface);
    for surface in candidates {
        let Some(outgoing) = session
            .windows
            .id_for_surface(&surface)
            .and_then(|id| session.windows.record(id))
            .cloned()
        else {
            continue;
        };
        let rule = session
            .window_rules
            .resolve_identity(&crate::window::rules::identity(&outgoing.window));
        if session.window_rules.games.is_game(
            &outgoing.window,
            &session.wayland.display_handle,
            rule.game,
        ) {
            session
                .fullscreen
                .pause_presentation_on_output(&surface, output);
        } else {
            super::leave_fullscreen_for_navigation(session, outgoing.clone());
        }
        let shown_on = session
            .wayland
            .space
            .outputs()
            .find(|output| output.name() == outgoing.output)
            .cloned();
        if let Some(shown_on) = shown_on {
            session.sync_fullscreen_camera(&shown_on, crate::frame_clock::monotonic_now());
        }
    }
}

/// Restore the maximized windows on a monitor, except `surface`.
pub(super) fn yield_maximized<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    surface: &WlSurface,
) {
    let maximized = session
        .windows
        .records()
        .filter(|outgoing| {
            outgoing.shown()
                && outgoing.output == output
                && outgoing.surface != *surface
                && session.maximize.contains(&outgoing.surface)
        })
        .map(|outgoing| outgoing.surface.clone())
        .collect::<Vec<_>>();
    for surface in maximized {
        super::set_surface_field_maximized(session, &surface, false);
    }
}

fn focus_navigation_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    serial: smithay::utils::Serial,
    center: bool,
) -> bool {
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    let Some(field_window) = session.windows.field().window(id).cloned() else {
        return false;
    };
    let selected_output = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == record.output)
        .cloned();
    if !record.shown() {
        return false;
    }
    super::overview::step_aside(session);
    if super::tiling::out_of_reach(session, &record) && super::browse::come_here(session, id) {
        return true;
    }
    // A pinned window is in view wherever the view goes.
    let pinned = super::pins::is_pinned(&record);
    let center = center && !pinned;
    let presented = pinned
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.contains(&record.surface);
    let target_geometry = session
        .wayland
        .space
        .element_geometry(&record.window)
        .unwrap_or(record.geometry);
    let target_geometry = crate::titlebar::outer_rect_for_client(
        &record.window,
        target_geometry,
        &session.settings.decorations,
        &session.settings.font,
    );
    let needs_pan = !presented
        && selected_output.as_ref().is_some_and(|output| {
            let Some(geometry) = session.wayland.space.output_geometry(output) else {
                return false;
            };
            let Some(view) = session.cameras.view(&record.output) else {
                return false;
            };
            let viewport = crate::presentation::camera::world_viewport(view, geometry);
            let delta = if viewport.contains_rect(target_geometry) {
                Vec2 { x: 0.0, y: 0.0 }
            } else {
                minimal_reveal_delta(viewport, target_geometry, 24)
            };
            delta.x != 0.0 || delta.y != 0.0
        });
    if !center {
        session.cameras.cancel_queued_field_center(&record.output);
    }
    if center || needs_pan {
        yield_fullscreen(session, &record.output, &record.surface);
    }
    if !center && needs_pan {
        yield_maximized(session, &record.output, &record.surface);
    }
    // Keyboard navigation selects the destination monitor before the old
    // client sees focus loss. A cursor warp alone does not update that state.
    if let Some(output) = selected_output.as_ref() {
        crate::wayland::focus::select_output(&mut session.wayland, output);
    }
    super::focus_window(session, &record.window, serial);

    // Presentation owners already place their window at the output center.
    // Rewriting the parked Field camera underneath them would make their later
    // restore jump to an unrelated selection.
    if !presented
        && let Some(output) = selected_output
        && let Some(output_geometry) = session.wayland.space.output_geometry(&output)
    {
        if center {
            let _ = session.cameras.center_field_on(
                &record.output,
                Vec2 {
                    x: field_window.pos.x - output_geometry.loc.x as f32,
                    y: field_window.pos.y - output_geometry.loc.y as f32,
                },
            );
        } else if needs_pan && let Some(view) = session.cameras.field_restore_view(&record.output) {
            let viewport = crate::presentation::camera::world_viewport(view, output_geometry);
            let delta = if viewport.contains_rect(target_geometry) {
                Vec2 { x: 0.0, y: 0.0 }
            } else {
                minimal_reveal_delta(viewport, target_geometry, 24)
            };
            session.cameras.queue_field_center(
                &record.output,
                Vec2 {
                    x: view.center.x + delta.x,
                    y: view.center.y + delta.y,
                },
            );
        }
    }
    let _ = super::center_pointer_on_output(session, &record.output);
    session.request_redraw();
    true
}

/// Activate a window and make it visible in one operation. It is focused
/// immediately; when `pan` is true, the camera only moves far enough to reveal
/// its bounds.
pub(crate) fn focus_or_reveal_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    serial: smithay::utils::Serial,
    pan: bool,
) -> bool {
    let Some(record) = session.windows.record(id).cloned() else {
        return false;
    };
    if !record.shown() {
        return false;
    }
    super::overview::step_aside(session);
    if super::tiling::out_of_reach(session, &record) && super::browse::come_here(session, id) {
        return true;
    }

    super::focus_window(session, &record.window, serial);
    let Some(output) = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == record.output)
        .cloned()
    else {
        session.request_redraw();
        return true;
    };
    let Some(output_geometry) = session.wayland.space.output_geometry(&output) else {
        session.request_redraw();
        return true;
    };
    let Some(view) = session.cameras.view(&record.output) else {
        session.request_redraw();
        return true;
    };
    let geometry = session
        .wayland
        .space
        .element_geometry(&record.window)
        .unwrap_or(record.geometry);
    if pan && !super::pins::is_pinned(&record) {
        let delta = minimal_reveal_delta(
            crate::presentation::camera::world_viewport(view, output_geometry),
            geometry,
            24,
        );
        apply_camera_reveal_delta(session, &record.output, delta);
    }
    session.request_redraw();
    true
}

pub(crate) fn pan_field<D: SessionDriver>(
    session: &mut Session<D>,
    direction: halley_config::Direction,
) -> Result<(), String> {
    let output = crate::wayland::focus::selected_output(&session.wayland)
        .cloned()
        .ok_or("no selected monitor")?;
    let camera = session
        .cameras
        .get(&output.name())
        .ok_or("monitor camera unavailable")?;
    let delta = pan_delta(direction, camera.view_size);
    let target = Vec2 {
        x: camera.target_center.x + delta.x,
        y: camera.target_center.y + delta.y,
    };
    if !session.cameras.center_field_on(&output.name(), target) {
        return Err("camera is locked by fullscreen, maximize or tiling".into());
    }
    session.request_redraw();
    Ok(())
}

fn pan_delta(direction: halley_config::Direction, view: Vec2) -> Vec2 {
    match direction {
        halley_config::Direction::Left => Vec2 {
            x: -view.x * 0.1,
            y: 0.0,
        },
        halley_config::Direction::Right => Vec2 {
            x: view.x * 0.1,
            y: 0.0,
        },
        halley_config::Direction::Up => Vec2 {
            x: 0.0,
            y: -view.y * 0.1,
        },
        halley_config::Direction::Down => Vec2 {
            x: 0.0,
            y: view.y * 0.1,
        },
    }
}

fn apply_camera_reveal_delta<D: SessionDriver>(
    session: &mut Session<D>,
    output: &str,
    delta: Vec2,
) {
    if (delta.x != 0.0 || delta.y != 0.0)
        && let Some(camera) = session.cameras.get_mut(output)
    {
        camera.pan_vel = Vec2 { x: 0.0, y: 0.0 };
        camera.target_center = Vec2 {
            x: camera.center.x + delta.x,
            y: camera.center.y + delta.y,
        };
    }
}

fn minimal_reveal_delta(
    viewport: Rectangle<i32, Logical>,
    target: Rectangle<i32, Logical>,
    margin: i32,
) -> Vec2 {
    fn axis_delta(
        view_start: i32,
        view_extent: i32,
        target_start: i32,
        target_extent: i32,
        margin: i32,
    ) -> f32 {
        let available = (view_extent - margin.saturating_mul(2)).max(1);
        if target_extent > available {
            return (target_start as f32 + target_extent as f32 * 0.5)
                - (view_start as f32 + view_extent as f32 * 0.5);
        }
        let minimum = view_start + margin;
        let maximum = view_start + view_extent - margin;
        if target_start < minimum {
            (target_start - minimum) as f32
        } else if target_start + target_extent > maximum {
            (target_start + target_extent - maximum) as f32
        } else {
            0.0
        }
    }

    Vec2 {
        x: axis_delta(
            viewport.loc.x,
            viewport.size.w,
            target.loc.x,
            target.size.w,
            margin,
        ),
        y: axis_delta(
            viewport.loc.y,
            viewport.size.h,
            target.loc.y,
            target.size.h,
            margin,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reveal_only_pans_enough_to_reveal_a_live_window() {
        let viewport = Rectangle::<i32, Logical>::new((0, 0).into(), (1_000, 700).into());
        assert_eq!(
            minimal_reveal_delta(
                viewport,
                Rectangle::new((1_050, 200).into(), (300, 200).into()),
                24,
            ),
            Vec2 { x: 374.0, y: 0.0 }
        );
        assert_eq!(
            minimal_reveal_delta(
                viewport,
                Rectangle::new((100, 100).into(), (300, 200).into()),
                24,
            ),
            Vec2 { x: 0.0, y: 0.0 }
        );
    }

    #[test]
    fn pan_steps_are_directional_and_relative_to_view() {
        let view = Vec2 {
            x: 1000.0,
            y: 600.0,
        };
        assert_eq!(
            pan_delta(halley_config::Direction::Right, view),
            Vec2 { x: 100.0, y: 0.0 }
        );
        assert_eq!(
            pan_delta(halley_config::Direction::Up, view),
            Vec2 { x: 0.0, y: -60.0 }
        );
    }
}
