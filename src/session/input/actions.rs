use std::ffi::OsStr;

use smithay::output::Output;
use smithay::wayland::seat::WaylandFocus;

use super::super::tiling;
use super::{Session, SessionDriver, focus_output_target};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DispatchOrigin {
    Keyboard,
    Other,
}

fn action_hides_cursor_for_keyboard_navigation(action: &halley_config::Action) -> bool {
    matches!(
        action,
        halley_config::Action::FocusCycle(_)
            | halley_config::Action::FocusDirection(_)
            | halley_config::Action::CenterLastFocused
            | halley_config::Action::MonitorFocus(_)
            | halley_config::Action::Workspace(_)
    )
}

pub(super) fn window_action_output(
    origin: DispatchOrigin,
    focus_mode: halley_config::FocusMode,
    pointer_output: Option<&str>,
    selected_output: Option<&str>,
) -> Option<String> {
    if origin == DispatchOrigin::Keyboard {
        return selected_output.map(str::to_owned);
    }
    match focus_mode {
        halley_config::FocusMode::Hover => pointer_output.or(selected_output).map(str::to_owned),
        halley_config::FocusMode::Click => selected_output.map(str::to_owned),
    }
}

pub(crate) fn dispatch<D: SessionDriver>(
    session: &mut Session<D>,
    action: halley_config::Action,
    socket_name: &OsStr,
    output_name: Option<&str>,
    origin: DispatchOrigin,
) {
    super::super::hints::used(session, &action);
    if origin == DispatchOrigin::Keyboard
        && action_hides_cursor_for_keyboard_navigation(&action)
        && session.cursor_policy.keyboard_navigation()
    {
        session.request_redraw();
    }
    let zoom_action = matches!(
        &action,
        halley_config::Action::ZoomIn
            | halley_config::Action::ZoomOut
            | halley_config::Action::ZoomReset
    );
    let selected_output =
        crate::wayland::focus::selected_output(&session.wayland).map(Output::name);
    let action_output = window_action_output(
        origin,
        session.settings.input.focus_mode,
        output_name,
        selected_output.as_deref(),
    );
    let output_name = if origin == DispatchOrigin::Keyboard {
        selected_output.as_deref()
    } else {
        output_name
    };
    let x11_display = session.xwayland.display_name();
    let camera = output_name.and_then(|name| session.cameras.get_mut(name));
    let zoom_camera_available = camera.is_some();
    match super::dispatch::dispatch_action(
        action,
        session.keyboard.terminal_command(),
        super::dispatch::SpawnContext {
            socket_name,
            x11_display: x11_display.as_deref(),
            cursor_size: session.cursor.size(),
            environment: session.launch.environment(),
        },
        camera,
        &session.settings.zoom,
    ) {
        super::dispatch::SessionControl::Continue => {}
        super::dispatch::SessionControl::Quit => session.show_exit_confirmation(),
        super::dispatch::SessionControl::CloseFocusedWindow => {
            // The thumbnail selected in the drawer is what the keyboard is on.
            let selected =
                origin == DispatchOrigin::Keyboard && super::super::carry::close_selected(session);
            if !selected {
                crate::session::closing::close_focused_on_output(session, action_output.as_deref());
            }
        }
        super::dispatch::SessionControl::ToggleFullscreen => {
            super::super::toggle_focused_fullscreen(session, action_output.as_deref())
        }
        super::dispatch::SessionControl::ToggleFieldMaximize => {
            super::super::toggle_focused_field_maximize(session, action_output.as_deref())
        }
        super::dispatch::SessionControl::ToggleFocusedPin => {
            super::super::pins::toggle_focused(session, action_output.as_deref());
        }
        super::dispatch::SessionControl::TogglePinsHidden => {
            if let Some(output) = action_output {
                super::super::pins::toggle_hidden(session, &output);
            }
        }
        super::dispatch::SessionControl::ZoomFit => {
            crate::session::zoom_fit::toggle(session);
        }
        super::dispatch::SessionControl::FocusCycle(direction) => {
            crate::shell::focus_cycle::start_or_step(session, direction);
        }
        super::dispatch::SessionControl::FocusDirection(direction) => {
            if let Some(output) = action_output {
                super::super::navigation::focus_directional_field(session, &output, direction);
            }
        }
        super::dispatch::SessionControl::TransferWindow(direction) => {
            if let Err(error) = crate::session::placement::transfer_window(session, direction) {
                tracing::debug!("window transfer: {error}");
            }
        }
        super::dispatch::SessionControl::PanField(direction) => {
            if let Err(error) = crate::session::reveal::pan_field(session, direction) {
                tracing::debug!("pan field: {error}");
            }
        }
        super::dispatch::SessionControl::MoveWindow(direction) => {
            if let Some(output) = action_output {
                crate::session::placement::move_selected_direction(
                    session,
                    direction,
                    Some(&output),
                );
            }
        }
        super::dispatch::SessionControl::MoveWindowBy {
            direction,
            distance,
        } => {
            if let Some(output) = action_output {
                crate::session::placement::move_selected_by(
                    session,
                    direction,
                    distance,
                    Some(&output),
                );
            }
        }
        super::dispatch::SessionControl::ResizeWindow(direction) => {
            if let Some(output) = action_output {
                crate::session::placement::resize_selected_direction(
                    session,
                    direction,
                    Some(&output),
                );
            }
        }
        super::dispatch::SessionControl::CenterLastFocused => {
            if let Some(output) = action_output {
                super::super::navigation::center_last_focused(session, &output);
            }
        }
        super::dispatch::SessionControl::MonitorFocus(target) => {
            focus_output_target(session, target)
        }
        super::dispatch::SessionControl::Workspace(target) => {
            if let Some(output) = action_output {
                match session.workspaces.on(&output).find(&target) {
                    Some(number) => {
                        super::super::workspaces::switch_by_key(session, &output, number);
                    }
                    None => super::super::workspaces::report_missing(session, &target),
                }
            }
        }
        super::dispatch::SessionControl::MoveToWorkspace(target) => {
            if let Some(output) = action_output {
                match session.workspaces.on(&output).find(&target) {
                    Some(number) => {
                        super::super::workspaces::move_focused(session, &output, number);
                    }
                    None => super::super::workspaces::report_missing(session, &target),
                }
            }
        }
        super::dispatch::SessionControl::Reload => {
            if !session.config_source.request_reload() {
                tracing::warn!("config: manual reload requested without a watched file");
            }
        }
        super::dispatch::SessionControl::DecayBounceToggle => {
            session.settings.decay.bounce = !session.settings.decay.bounce;
        }
        super::dispatch::SessionControl::Browse => {
            if let Some(output) = action_output {
                super::super::browse::toggle(session, &output);
            }
        }
        super::dispatch::SessionControl::BringBack => {
            super::super::browse::send_focused_back(session);
        }
        super::dispatch::SessionControl::Tiling => {
            if let Some(output) = action_output {
                tiling::toggle(session, &output);
            }
        }
        super::dispatch::SessionControl::TileToggle => {
            if let Some(output) = action_output {
                tiling::toggle_tile(session, &output);
            }
        }
        super::dispatch::SessionControl::DropBehind => {
            if let Some(output) = action_output {
                tiling::drop_behind(session, &output);
            }
        }
        super::dispatch::SessionControl::FetchBehind => {
            if let Some(output) = action_output {
                tiling::fetch_behind(session, &output);
            }
        }
        super::dispatch::SessionControl::TileFlip => {
            if let Some(output) = action_output {
                tiling::flip(session, &output);
            }
        }
        super::dispatch::SessionControl::TileEven => {
            if let Some(output) = action_output {
                tiling::even_out(session, &output);
            }
        }
        super::dispatch::SessionControl::TileUndo => {
            if let Some(output) = action_output {
                tiling::undo(session, &output);
            }
        }
        super::dispatch::SessionControl::TileMove(direction) => {
            if let Some(output) = action_output {
                tiling::move_focused(session, &output, tiling::side(direction));
            }
        }
        super::dispatch::SessionControl::TileTrade(direction) => {
            if let Some(output) = action_output {
                tiling::trade_focused(session, &output, tiling::side(direction));
            }
        }
        super::dispatch::SessionControl::CarryPickUp => {
            super::super::carry::pick_up_focused(session, action_output.as_deref());
        }
        super::dispatch::SessionControl::CarryDrop => {
            if let Some(output) = action_output {
                super::super::carry::drop_last(session, &output);
            }
        }
        super::dispatch::SessionControl::CarryScatter => {
            if let Some(output) = action_output {
                super::super::carry::scatter(session, &output);
            }
        }
        super::dispatch::SessionControl::CarryDrawer => {
            if let Some(output) = action_output {
                super::super::carry::toggle_drawer(session, &output);
            }
        }
        super::dispatch::SessionControl::Screenshot => {
            let window_available = session.wayland.space.elements().any(|window| {
                window.wl_surface().is_some()
                    && crate::wayland::window_output_name(window)
                        .map(|name| Some(name.as_str()) == output_name)
                        .unwrap_or_else(|| {
                            output_name
                                .is_some_and(|name| name == session.driver.primary_output().name())
                        })
            });
            crate::capture::begin_local(session, output_name, window_available);
        }
    }
    if zoom_action
        && zoom_camera_available
        && let Some(output_name) = output_name
    {
        if session.settings.zoom.enabled
            && let Some(live_scale) = session
                .cameras
                .get(output_name)
                .map(crate::input::zoom::scale)
        {
            session.shell.overlays.show_zoom_indicator(
                output_name,
                live_scale,
                &session.settings.overlays.zoom_indicator,
                crate::frame_clock::monotonic_now(),
            );
        }
        session.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_navigation_actions_hide_the_cursor() {
        assert!(action_hides_cursor_for_keyboard_navigation(
            &halley_config::Action::CenterLastFocused
        ));
        assert!(action_hides_cursor_for_keyboard_navigation(
            &halley_config::Action::MonitorFocus(halley_config::MonitorTarget::Direction(
                halley_config::Direction::Left,
            ))
        ));
        assert!(!action_hides_cursor_for_keyboard_navigation(
            &halley_config::Action::ResizeWindow(halley_config::Direction::Left)
        ));
        assert!(!action_hides_cursor_for_keyboard_navigation(
            &halley_config::Action::ZoomOut
        ));
    }
}
