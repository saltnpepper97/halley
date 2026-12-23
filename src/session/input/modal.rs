use super::*;

// Runs before touch and gesture dispatch, so owned streams never reach clients.
pub(super) fn intercept_early<D: SessionDriver, B: InputBackend>(
    session: &mut Session<D>,
    event: &InputEvent<B>,
) -> bool {
    if session.shell.overlays.confirmation_modal_active()
        && !matches!(event, InputEvent::Keyboard { .. })
    {
        session.interactions.steam_close_pressed = None;
        match event {
            InputEvent::PointerMotion { .. } | InputEvent::PointerMotionAbsolute { .. } => {
                session
                    .pointer
                    .process_input_event(event, &session.wayland.space);
                session.cursor_policy.pointer_activity();
                session.request_redraw();
            }
            InputEvent::PointerButton { event } => match event.state() {
                ButtonState::Pressed => session
                    .interactions
                    .suppressed_buttons
                    .suppress(event.button_code()),
                ButtonState::Released => {
                    session
                        .interactions
                        .suppressed_buttons
                        .release_is_suppressed(event.button_code());
                }
            },
            InputEvent::PointerAxis { .. } => session.interactions.wheel_accumulator.reset_all(),
            _ => {}
        }
        return true;
    }
    // The basics card is not modal. It owns only the press/touch stream that
    // dismisses it; card visibility continues through the fade, but ownership
    // does not extend to a new press or touch during that fade.
    let basics_routing = match event {
        InputEvent::PointerButton { event } => basics_pointer_button_routing(
            session.shell.overlays.basics_card_accepts_input(),
            event.button_code(),
            event.state(),
            &mut session.interactions.basics_buttons,
        ),
        InputEvent::TouchDown { event } => basics_touch_routing(
            session.shell.overlays.basics_card_accepts_input(),
            event.slot(),
            BasicsTouchPhase::Down,
            &mut session.interactions.basics_touches,
        ),
        InputEvent::TouchMotion { event } => basics_touch_routing(
            false,
            event.slot(),
            BasicsTouchPhase::Motion,
            &mut session.interactions.basics_touches,
        ),
        InputEvent::TouchUp { event } => basics_touch_routing(
            false,
            event.slot(),
            BasicsTouchPhase::Up,
            &mut session.interactions.basics_touches,
        ),
        InputEvent::TouchCancel { .. } => {
            session.interactions.basics_touches.clear();
            BasicsInputRouting::Forward
        }
        _ => BasicsInputRouting::Forward,
    };
    match basics_routing {
        BasicsInputRouting::Dismiss => {
            session.dismiss_basics_card();
            return true;
        }
        BasicsInputRouting::SuppressOwned => return true,
        BasicsInputRouting::Forward => {}
    }
    false
}

pub(super) fn capture<D: SessionDriver, B: InputBackend>(
    session: &mut Session<D>,
    event: &InputEvent<B>,
    proposed_position: (f64, f64),
) -> bool {
    if session.capture.is_active() {
        match event {
            InputEvent::PointerMotion { .. } | InputEvent::PointerMotionAbsolute { .. } => {
                update_capture_pointer(session, proposed_position);
                session.request_redraw();
                return true;
            }
            InputEvent::PointerButton { event } => {
                if event.button_code() == BTN_LEFT {
                    update_capture_pointer(session, proposed_position);
                    match event.state() {
                        ButtonState::Pressed => {
                            session.interactions.suppressed_buttons.suppress(BTN_LEFT);
                            match session.capture.press(proposed_position) {
                                Some(crate::capture::CapturePress::ActivateScreenshot(mode)) => {
                                    if session.capture.activate_menu(mode, &session.wayland.space) {
                                        update_capture_pointer(session, proposed_position);
                                    }
                                }
                                Some(crate::capture::CapturePress::ActivateSource(mode)) => {
                                    if session.capture.activate_source(mode) {
                                        update_capture_pointer(session, proposed_position);
                                    }
                                }
                                Some(crate::capture::CapturePress::Accept) => {
                                    crate::capture::accept_selected(session);
                                }
                                Some(crate::capture::CapturePress::Consumed) | None => {}
                            }
                        }
                        ButtonState::Released => {
                            session
                                .interactions
                                .suppressed_buttons
                                .release_is_suppressed(BTN_LEFT);
                            session.capture.release();
                        }
                    }
                }
                session.request_redraw();
                return true;
            }
            InputEvent::PointerAxis { .. } => return true,
            _ => {}
        }
    }
    false
}
