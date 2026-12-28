//! Opening and closing the overview, and what the mouse does in it.
//!
//! It is [zoom to fit](super::zoom_fit) in a frame. Without a shell that asks for the
//! frame, it is zoom to fit and nothing else.

use std::time::Duration;

use halley_core::field::WindowId;
use smithay::backend::input::{ButtonState, InputBackend, InputEvent, PointerButtonEvent};
use smithay::output::Output;
use smithay::utils::{Logical, Point};
use smithay::wayland::seat::WaylandFocus;

use super::{Session, SessionDriver};
use crate::input::pointer::PointerTarget;

/// Whether there is anything to go back from.
pub(crate) fn showing<D: SessionDriver>(session: &Session<D>) -> bool {
    session.shell.overview.is_open() || super::zoom_fit::showing(session)
}

pub(crate) fn toggle<D: SessionDriver>(session: &mut Session<D>) -> bool {
    if showing(session) {
        close(session)
    } else {
        open(session)
    }
}

pub(crate) fn open<D: SessionDriver>(session: &mut Session<D>) -> bool {
    if showing(session) || session.session_lock.active() {
        return false;
    }
    if !session.shell.overview.wanted() {
        return super::zoom_fit::enter(session);
    }
    let on = if session.settings.overview.every_monitor {
        None
    } else {
        let output = crate::wayland::focus::selected_output(&session.wayland)
            .unwrap_or(session.driver.primary_output());
        Some(vec![output.name()])
    };
    super::browse::cancel(session);
    crate::shell::focus_cycle::cancel(session);
    super::workspaces::dismiss_popup(session);
    super::cancel_compositor_grab(session);
    // A game lets go of the mouse.
    super::pointer::release_for_compositor_warp(session);
    super::zoom_fit::enter(session);
    session.shell.overview.open(on);
    steer(session);
    true
}

pub(crate) fn close<D: SessionDriver>(session: &mut Session<D>) -> bool {
    let left = super::zoom_fit::leave(session);
    if !session.shell.overview.is_open() {
        return left;
    }
    session.shell.overview.close();
    steer(session);
    true
}

/// Get out of the way of something the user went to.
pub(crate) fn step_aside<D: SessionDriver>(session: &mut Session<D>) {
    if session.shell.overview.is_open() {
        close(session);
    }
}

/// A shell asks for the frame, or for other room around it.
pub(crate) fn ask<D: SessionDriver>(
    session: &mut Session<D>,
    client: u64,
    room: halley_ipc::OverviewRoom,
    hold: std::sync::mpsc::SyncSender<halley_ipc::Response>,
) {
    session.shell.overview.ask(client, room, hold);
    steer(session);
}

pub(crate) fn client_gone<D: SessionDriver>(session: &mut Session<D>, client: u64) {
    let wanted = session.shell.overview.wanted();
    session.shell.overview.forget(client);
    if session.shell.overview.wanted() {
        steer(session);
    } else if wanted {
        step_aside(session);
    }
}

/// Another workspace came to a monitor, which stays in the overview.
pub(super) fn workspace_shown<D: SessionDriver>(session: &mut Session<D>, output: &str) {
    if session.shell.overview.open_on(output) {
        super::zoom_fit::enter_shown(session, output);
    }
}

/// Send every desktop to where it should be.
fn steer<D: SessionDriver>(session: &mut Session<D>) {
    let now = crate::frame_clock::monotonic_now();
    for output in session.wayland.space.outputs().cloned().collect::<Vec<_>>() {
        steer_output(session, &output, now);
    }
    super::pointer::update_client_state(session, session.start_time.elapsed().as_millis() as u32);
    session.request_redraw();
}

fn steer_output<D: SessionDriver>(session: &mut Session<D>, output: &Output, now: Duration) {
    let Some(geometry) = session.wayland.space.output_geometry(output) else {
        return;
    };
    let config = session.settings.overview;
    let motion = if session.settings.animations.enabled {
        config.motion
    } else {
        halley_config::AnimationMotion::IMMEDIATE
    };
    let name = output.name();
    let overview = &mut session.shell.overview;
    overview.steer(
        &name,
        geometry.size,
        f64::from(config.min_scale),
        motion,
        now,
    );
    session
        .fullscreen
        .show_panels(&name, overview.covers(&name));
}

/// Move a monitor's desktop on. Returns whether it needs another frame.
pub(crate) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    // The monitor may have another size now.
    if session.shell.overview.is_open() {
        steer_output(session, output, now);
    }
    let name = output.name();
    let (animating, back) = session.shell.overview.tick(&name, now);
    if back {
        session.fullscreen.show_panels(&name, false);
        super::pointer::update_client_state(
            session,
            session.start_time.elapsed().as_millis() as u32,
        );
    }
    animating
}

/// What every monitor's overview is doing.
pub(crate) fn infos<D: SessionDriver>(session: &Session<D>) -> Vec<halley_ipc::OverviewInfo> {
    session
        .wayland
        .space
        .outputs()
        .filter_map(|output| {
            let size = session.wayland.space.output_geometry(output)?.size;
            Some(session.shell.overview.info(output.name(), size))
        })
        .collect()
}

/// Choose what is at a place, or go back if nothing is.
pub(crate) fn press<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
) -> bool {
    let Some(output) = covered_output(session, position) else {
        return false;
    };
    if on_panel(session, position) {
        return false;
    }
    if session.shell.overview.open_on(&output.name()) {
        let window = window_at(session, &output, position);
        super::zoom_fit::go(session, &output.name(), window);
        close(session);
    }
    true
}

fn covered_output<D: SessionDriver>(
    session: &Session<D>,
    position: Point<f64, Logical>,
) -> Option<Output> {
    session
        .wayland
        .space
        .output_under(position)
        .next()
        .filter(|output| session.shell.overview.covers(&output.name()))
        .cloned()
}

fn on_panel<D: SessionDriver>(session: &Session<D>, position: Point<f64, Logical>) -> bool {
    super::pointer::route_at(session, position)
        .is_some_and(|route| matches!(route.target, PointerTarget::Layer(_)))
}

fn window_at<D: SessionDriver>(
    session: &Session<D>,
    output: &Output,
    position: Point<f64, Logical>,
) -> Option<WindowId> {
    let now = crate::frame_clock::monotonic_now();
    let geometry = session.wayland.space.output_geometry(output)?;
    let shrunk = session.shell.overview.shrunk(&output.name(), now)?;
    let place = shrunk.on_desktop(position - geometry.loc.to_f64());
    if !smithay::utils::Rectangle::from_size(geometry.size.to_f64()).contains(place) {
        return None;
    }
    let window = super::pointer::window_at(session, output, place, now)?;
    session
        .windows
        .id_for_surface(window.wl_surface()?.as_ref())
}

/// Claims clicks and scrolling on the desktop in its frame and the space around it.
/// Panels keep theirs.
pub(crate) fn handle_pointer<D, B>(session: &mut Session<D>, event: &InputEvent<B>) -> bool
where
    D: SessionDriver,
    B: InputBackend,
{
    let position = Point::<f64, Logical>::from(session.pointer.position());
    match event {
        InputEvent::PointerButton { event } if event.state() == ButtonState::Pressed => {
            let button = event.button_code();
            let claimed = if button == crate::input::buttons::BTN_LEFT {
                press(session, position)
            } else {
                covered_output(session, position).is_some() && !on_panel(session, position)
            };
            if claimed {
                session.interactions.screenshot_buttons.suppress(button);
            }
            claimed
        }
        InputEvent::PointerAxis { .. } => {
            covered_output(session, position).is_some() && !on_panel(session, position)
        }
        _ => false,
    }
}
