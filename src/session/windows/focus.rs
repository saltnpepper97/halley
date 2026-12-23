use smithay::desktop::{LayerSurface, Window};
use smithay::utils::Serial;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::shell::wlr_layer::KeyboardInteractivity;

use super::{Session, SessionDriver};

#[derive(Clone, Copy)]
enum FocusOrigin {
    Explicit,
    Pointer,
    Hover,
    CloseSuccession,
}

fn should_raise(origin: FocusOrigin, raise_on_click: bool) -> bool {
    match origin {
        FocusOrigin::Explicit => true,
        FocusOrigin::Pointer => raise_on_click,
        FocusOrigin::Hover | FocusOrigin::CloseSuccession => false,
    }
}

pub(crate) fn focus_layer<D: SessionDriver>(
    session: &mut Session<D>,
    layer: Option<LayerSurface>,
    serial: Serial,
) {
    crate::wayland::focus::select_layer(&mut session.wayland, layer);
    super::sync_keyboard_focus(session, serial);
}

/// Focus used by explicit activation and mapping policy. These paths retain
/// their established behavior and always raise.
pub(crate) fn focus_window<D: SessionDriver>(
    session: &mut Session<D>,
    window: &Window,
    serial: Serial,
) {
    focus_window_with_raise(
        session,
        window,
        serial,
        should_raise(FocusOrigin::Explicit, session.settings.input.raise_on_click),
    );
}

/// Pointer-initiated focus follows the configured click policy. Hover uses a
/// separate entry point below and never raises.
pub(crate) fn focus_window_from_pointer<D: SessionDriver>(
    session: &mut Session<D>,
    window: &Window,
    serial: Serial,
) {
    resume_fullscreen_presentation(session, window);
    focus_window_with_raise(
        session,
        window,
        serial,
        should_raise(FocusOrigin::Pointer, session.settings.input.raise_on_click),
    );
}

/// Focuses the successor to a window that just closed without disturbing the
/// surviving windows' stack order, including windows on other outputs.
pub(crate) fn focus_window_after_close<D: SessionDriver>(
    session: &mut Session<D>,
    window: &Window,
    serial: Serial,
) {
    focus_window_with_raise(
        session,
        window,
        serial,
        should_raise(
            FocusOrigin::CloseSuccession,
            session.settings.input.raise_on_click,
        ),
    );
}

fn resume_fullscreen_presentation<D: SessionDriver>(session: &mut Session<D>, window: &Window) {
    let Some(surface) = window.wl_surface() else {
        return;
    };
    let output_name = session.fullscreen.resume_presentation(surface.as_ref());
    sync_resumed_fullscreen(session, output_name);
}

fn sync_resumed_fullscreen<D: SessionDriver>(
    session: &mut Session<D>,
    output_name: Option<String>,
) {
    let Some(output_name) = output_name else {
        return;
    };
    let output = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == output_name)
        .cloned();
    if let Some(output) = output.as_ref() {
        session.sync_fullscreen_camera(output, crate::frame_clock::monotonic_now());
    }
    session.request_redraw();
}

fn focus_window_with_raise<D: SessionDriver>(
    session: &mut Session<D>,
    window: &Window,
    serial: Serial,
    raise: bool,
) {
    let modal = modal_focus_target(session, window);
    let raise = raise || modal.is_some();
    let window = modal.unwrap_or_else(|| window.clone());
    if !crate::window::accepts_wm_focus(&window) {
        return;
    }
    crate::window::focus(&mut session.wayland, &window, raise);
    if let Some(surface) = window.wl_surface() {
        let changed = session.nodes.focus_surface(
            surface.as_ref(),
            session.start_time.elapsed().as_millis() as u64,
        );
        if changed && let Some(id) = session.nodes.id_for_surface(surface.as_ref()) {
            session.record_trail_focus(id);
        }
    }
    if raise {
        session.xwayland.raise_window(&window);
    }
    super::sync_keyboard_focus(session, serial);
}

/// Focus a window that was mapped without focus because its workspace was not
/// known yet, unless a rule or the monitor it opened on says otherwise.
pub(super) fn focus_opened_window<D: SessionDriver>(
    session: &mut Session<D>,
    id: halley_core::field::NodeId,
    rule_focus: Option<bool>,
    rule: &crate::window::rules::ResolvedWindowRule,
) {
    let Some(record) = session.nodes.record(id).cloned() else {
        return;
    };
    let on_selected_output = crate::wayland::focus::selected_output(&session.wayland)
        .is_some_and(|output| output.name() == record.output);
    if rule_focus.unwrap_or(rule.open_on_output.is_none() || on_selected_output) {
        crate::window::focus_and_raise(&mut session.wayland, &record.window);
    }
}

/// Give the keyboard to what was last focused on a monitor's workspace, or to
/// nothing when that workspace is empty.
pub(crate) fn focus_last_on_output<D: SessionDriver>(
    session: &mut Session<D>,
    output: &smithay::output::Output,
) {
    crate::wayland::focus::select_output(&mut session.wayland, output);
    let id = session.nodes.focused_on_output(&output.name());
    let record = id.and_then(|id| session.nodes.record(id)).cloned();
    let serial = smithay::utils::SERIAL_COUNTER.next_serial();
    match record {
        Some(record) if !record.collapsed => {
            super::focus_window(session, &record.window, serial);
        }
        record => {
            crate::window::clear_focus(&mut session.wayland);
            session.nodes.focus(
                record.map(|record| record.id),
                session.start_time.elapsed().as_millis() as u64,
            );
            super::sync_keyboard_focus(session, serial);
        }
    }
    session.request_redraw();
}

fn modal_focus_target<D: SessionDriver>(
    session: &Session<D>,
    requested: &Window,
) -> Option<Window> {
    crate::window::dialog::focus_target(&session.wayland.space, requested, |candidate| {
        let Some(surface) = candidate.wl_surface() else {
            return false;
        };
        let Some(record) = session
            .nodes
            .id_for_surface(surface.as_ref())
            .and_then(|id| session.nodes.record(id))
        else {
            return false;
        };
        record.shown() && !record.collapsed && crate::window::accepts_wm_focus(candidate)
    })
}

/// Reconcile late modal hints and parent changes as well as focus paths which
/// write the persistent window directly. Preserve temporary layer focus.
pub(super) fn reconcile_modal_focus<D: SessionDriver>(session: &mut Session<D>) {
    let requested = session.wayland.focused_window.as_ref().and_then(|surface| {
        session
            .wayland
            .space
            .elements()
            .find(|window| {
                window
                    .wl_surface()
                    .is_some_and(|candidate| candidate.as_ref() == surface)
            })
            .cloned()
    });
    let Some(target) = requested.and_then(|window| modal_focus_target(session, &window)) else {
        return;
    };
    let layer = session.wayland.focused_layer.take();
    crate::window::focus(&mut session.wayland, &target, true);
    session.wayland.focused_layer = layer;
    session.request_redraw();
}

pub(super) fn focus_node_from_hover<D: SessionDriver>(
    session: &mut Session<D>,
    id: halley_core::field::NodeId,
    output: &smithay::output::Output,
    serial: Serial,
) {
    if session.settings.input.focus_mode != halley_config::FocusMode::Hover
        || hover_is_blocked(session)
        || session.nodes.focused() == Some(id)
        || !session
            .nodes
            .record(id)
            .is_some_and(|record| record.shown() && record.collapsed)
    {
        return;
    }
    focus_collapsed_node(session, id, output, serial);
}

pub(super) fn focus_node_from_pointer<D: SessionDriver>(
    session: &mut Session<D>,
    id: halley_core::field::NodeId,
    output: &smithay::output::Output,
    serial: Serial,
) {
    if !session
        .nodes
        .record(id)
        .is_some_and(|record| record.shown() && record.collapsed)
    {
        return;
    }
    focus_collapsed_node(session, id, output, serial);
}

fn focus_collapsed_node<D: SessionDriver>(
    session: &mut Session<D>,
    id: halley_core::field::NodeId,
    output: &smithay::output::Output,
    serial: Serial,
) {
    crate::wayland::focus::select_output(&mut session.wayland, output);
    crate::window::clear_focus(&mut session.wayland);
    session
        .nodes
        .focus(Some(id), session.start_time.elapsed().as_millis() as u64);
    super::sync_keyboard_focus(session, serial);
    session.request_redraw();
}

pub(super) fn update_hover<D: SessionDriver>(
    session: &mut Session<D>,
    route: &crate::input::pointer::PointerRoute,
    serial: Serial,
) {
    if session.settings.input.focus_mode != halley_config::FocusMode::Hover
        || hover_is_blocked(session)
    {
        return;
    }

    // Output selection is updated only after checking the physical crossing.
    // Hover within the same output must not undo an intentional game park.
    if let crate::input::pointer::PointerTarget::Window(window)
    | crate::input::pointer::PointerTarget::Decoration { window, .. } = &route.target
        && let Some(surface) = window.wl_surface()
    {
        let output_name = session.fullscreen.resume_presentation_on_output_return(
            surface.as_ref(),
            &route.output.name(),
            session.wayland.focused_output.as_deref(),
        );
        sync_resumed_fullscreen(session, output_name);
    }
    crate::wayland::focus::select_output(&mut session.wayland, &route.output);
    match &route.target {
        crate::input::pointer::PointerTarget::Window(window) => {
            let surface = window.wl_surface().map(std::borrow::Cow::into_owned);
            let node = surface
                .as_ref()
                .and_then(|surface| session.nodes.id_for_surface(surface));
            if surface.is_some()
                && (session.wayland.focused_window != surface || session.nodes.focused() != node)
            {
                focus_window_with_raise(
                    session,
                    window,
                    serial,
                    should_raise(FocusOrigin::Hover, session.settings.input.raise_on_click),
                );
            }
        }
        crate::input::pointer::PointerTarget::Decoration { window, .. } => {
            let surface = window.wl_surface().map(std::borrow::Cow::into_owned);
            let node = surface
                .as_ref()
                .and_then(|surface| session.nodes.id_for_surface(surface));
            if surface.is_some()
                && (session.wayland.focused_window != surface || session.nodes.focused() != node)
            {
                focus_window_with_raise(
                    session,
                    window,
                    serial,
                    should_raise(FocusOrigin::Hover, session.settings.input.raise_on_click),
                );
            }
        }
        crate::input::pointer::PointerTarget::Layer(layer)
            if layer.cached_state().keyboard_interactivity == KeyboardInteractivity::OnDemand =>
        {
            if session
                .wayland
                .focused_layer
                .as_ref()
                .is_none_or(|focused| focused != layer)
            {
                focus_layer(session, Some(layer.clone()), serial);
            }
        }
        crate::input::pointer::PointerTarget::Layer(_)
        | crate::input::pointer::PointerTarget::Background => {}
    }
}

fn hover_is_blocked<D: SessionDriver>(session: &Session<D>) -> bool {
    let pointer_grabbed = session
        .seat
        .get_pointer()
        .is_some_and(|pointer| pointer.is_grabbed());
    let exclusive_layer = matches!(
        crate::wayland::focus::current(
            &session.wayland,
            &session.fullscreen,
            crate::frame_clock::monotonic_now(),
        ),
        Some(crate::wayland::focus::KeyboardFocus::ExclusiveLayer(_))
    );

    pointer_grabbed
        || session.interactions.has_grab()
        || session.capture.is_active()
        || session.shell.focus_cycle.is_open()
        || super::pointer::has_active_constraint(session)
        || exclusive_layer
}

#[cfg(test)]
mod tests {
    use super::{FocusOrigin, should_raise};

    #[test]
    fn focus_origins_choose_the_expected_raise_policy() {
        assert!(should_raise(FocusOrigin::Explicit, false));
        assert!(should_raise(FocusOrigin::Explicit, true));
        assert!(!should_raise(FocusOrigin::Pointer, false));
        assert!(should_raise(FocusOrigin::Pointer, true));
        assert!(!should_raise(FocusOrigin::Hover, false));
        assert!(!should_raise(FocusOrigin::Hover, true));
        assert!(!should_raise(FocusOrigin::CloseSuccession, false));
        assert!(!should_raise(FocusOrigin::CloseSuccession, true));
    }
}
