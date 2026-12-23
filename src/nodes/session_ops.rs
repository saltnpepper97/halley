use super::*;

pub(crate) fn set_output<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    output: &Output,
) {
    let changed = session
        .nodes
        .record(id)
        .is_some_and(|record| record.output != output.name());
    if !changed {
        return;
    }
    let window = session.nodes.record(id).map(|record| record.window.clone());
    if let Some(record) = session.nodes.record_mut(id) {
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
            || (session.wayland.focused_window.is_none() && session.nodes.focused() == Some(id))
        {
            crate::wayland::focus::select_output(&mut session.wayland, output);
        }
    }
}

/// Moves a window so its centre is at `center` in the Field, without changing
/// its size or stacking.
pub(crate) fn move_window_center<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    center: Vec2,
) -> bool {
    session.nodes.sync_from_space(&session.wayland.space);
    let Some(record) = session.nodes.record(id) else {
        return false;
    };
    if !record.shown()
        || session.fullscreen.is_fullscreen_or_pending(&record.surface)
        || session.maximize.is_maximized_or_pending(&record.surface)
    {
        return false;
    }
    let window = record.window.clone();
    let geometry = centered_rect(center, record.geometry.size);
    if geometry == record.geometry {
        return false;
    }
    if let Some(node) = session.nodes.field.node_mut(id) {
        node.pos = center;
    }
    // `Space::map_element` would also raise the window.
    session
        .wayland
        .space
        .relocate_element(&window, geometry.loc);
    if let Some(record) = session.nodes.record_mut(id) {
        record.geometry = geometry;
    }
    if crate::xwayland::is_x11(&window) {
        crate::xwayland::configure_window(session, &window, geometry);
    }
    session.request_redraw();
    true
}

pub fn close_focused_on_output<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    output: Option<&str>,
) {
    let belongs_to_output = |id: NodeId| {
        session.nodes.record(id).is_some_and(|record| {
            !crate::window::closing::pending(&record.window)
                && output.is_none_or(|output| record.output == output)
        })
    };

    // The live client focus is authoritative; logical focus covers a window that
    // is losing its client surface.
    let client_focused = session
        .wayland
        .focused_window
        .as_ref()
        .and_then(|surface| session.nodes.id_for_surface(surface))
        .filter(|id| belongs_to_output(*id));
    let logical_focused = session.nodes.focused().filter(|id| belongs_to_output(*id));
    let output_focused = output
        .and_then(|output| session.nodes.focused_on_output(output))
        .filter(|id| belongs_to_output(*id));
    let Some(id) = preferred_close_candidate(client_focused, logical_focused, output_focused)
    else {
        return;
    };
    let _ = close(session, id);
}

/// Requests closure for a managed node through the compositor's single close
/// path.
pub fn close<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
) -> bool {
    let Some(window) = session.nodes.record(id).map(|record| record.window.clone()) else {
        return false;
    };
    crate::session::request_window_close(session, &window);
    true
}

fn preferred_close_candidate(
    client_focused: Option<NodeId>,
    logical_focused: Option<NodeId>,
    output_focused: Option<NodeId>,
) -> Option<NodeId> {
    client_focused.or(logical_focused).or(output_focused)
}

pub fn pan_after_close_restore<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    policy: halley_config::CloseRestorePan,
) {
    if policy == halley_config::CloseRestorePan::Never {
        return;
    }
    let Some(record) = session.nodes.record(id).cloned() else {
        return;
    };
    if session.fullscreen.is_fullscreen_or_pending(&record.surface)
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
pub fn focus_and_center_node<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    serial: smithay::utils::Serial,
) -> bool {
    focus_navigation_node(session, id, serial, true)
}

/// Alt+Tab raises an onscreen target in place. Only a target needing a reveal
/// may release presentation ownership on its output. See docs/alt-tab.md.
pub fn focus_cycle_node<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    serial: smithay::utils::Serial,
) -> bool {
    focus_navigation_node(session, id, serial, false)
}

fn focus_navigation_node<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    serial: smithay::utils::Serial,
    center: bool,
) -> bool {
    let Some(record) = session.nodes.record(id).cloned() else {
        return false;
    };
    let Some(node) = session.nodes.field.node(id).cloned() else {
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
    let presented = session.fullscreen.is_fullscreen_or_pending(&record.surface)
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
    let candidates = if center || needs_pan {
        session
            .fullscreen
            .navigation_candidates(&record.output, &record.surface)
    } else {
        Vec::new()
    };
    for surface in candidates {
        let Some(outgoing) = session
            .nodes
            .id_for_surface(&surface)
            .and_then(|id| session.nodes.record(id))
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
                .pause_presentation_on_output(&surface, &record.output);
        } else {
            crate::session::leave_fullscreen_for_navigation(session, outgoing.clone());
        }
        let output = session
            .wayland
            .space
            .outputs()
            .find(|output| output.name() == outgoing.output)
            .cloned();
        if let Some(output) = output {
            session.sync_fullscreen_camera(&output, crate::frame_clock::monotonic_now());
        }
    }
    if !center && needs_pan {
        let maximized = session
            .nodes
            .records()
            .filter(|outgoing| {
                outgoing.output == record.output
                    && outgoing.surface != record.surface
                    && session.maximize.contains(&outgoing.surface)
            })
            .map(|outgoing| outgoing.surface.clone())
            .collect::<Vec<_>>();
        for surface in maximized {
            crate::session::set_surface_field_maximized(session, &surface, false);
        }
    }
    // Keyboard navigation selects the destination monitor before the old
    // client sees focus loss. A cursor warp alone does not update that state.
    if let Some(output) = selected_output.as_ref() {
        crate::wayland::focus::select_output(&mut session.wayland, output);
    }
    crate::session::focus_window(session, &record.window, serial);

    // Presentation owners already place their window at the output center.
    // Rewriting the parked Field camera underneath them would make their later
    // restore jump to an unrelated selection.
    if !session.fullscreen.is_fullscreen_or_pending(&record.surface)
        && !session.maximize.contains(&record.surface)
        && let Some(output) = selected_output
        && let Some(output_geometry) = session.wayland.space.output_geometry(&output)
    {
        if center {
            let _ = session.cameras.center_field_on(
                &record.output,
                Vec2 {
                    x: node.pos.x - output_geometry.loc.x as f32,
                    y: node.pos.y - output_geometry.loc.y as f32,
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
    let _ = crate::session::center_pointer_on_output(session, &record.output);
    session.request_redraw();
    true
}

/// Activate a window and make it visible in one operation. It is focused
/// immediately; when `pan` is true, the camera only moves far enough to reveal
/// its bounds.
pub fn focus_or_reveal_node<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    id: NodeId,
    serial: smithay::utils::Serial,
    pan: bool,
) -> bool {
    let Some(record) = session.nodes.record(id).cloned() else {
        return false;
    };
    if !record.shown() {
        return false;
    }

    crate::session::focus_window(session, &record.window, serial);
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
    if pan {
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

fn apply_camera_reveal_delta<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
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

pub(super) fn minimal_reveal_delta(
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
mod close_tests {
    use super::preferred_close_candidate;
    use halley_core::field::NodeId;

    #[test]
    fn live_client_focus_wins_over_stale_logical_focus() {
        let live_focus = NodeId::new(1);
        let stale_logical = NodeId::new(2);
        let output_history = NodeId::new(3);

        assert_eq!(
            preferred_close_candidate(Some(live_focus), Some(stale_logical), Some(output_history),),
            Some(live_focus)
        );
    }

    #[test]
    fn logical_node_focus_is_used_when_no_client_surface_is_focused() {
        let node = NodeId::new(4);
        assert_eq!(
            preferred_close_candidate(None, Some(node), Some(NodeId::new(5))),
            Some(node)
        );
    }
}
