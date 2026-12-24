use super::*;

enum KeyboardOutcome {
    Action(crate::input::keybinds::ResolvedBind),
    ExitConfirm,
    ExitCancel,
    ExitIntercept,
    AccessibilityIntercept,
    ZoomFitLeave,
    FocusCycleCancel,
    FocusCycleIntercept,
    Bring(crate::session::bring::Key),
    BringIntercept,
    Join(crate::shell::join::Key),
    JoinIntercept,
    Carry(crate::session::carry::SelectKey),
    CarryIntercept,
    CaptureAccept,
    CaptureCancel,
    CapturePrevious,
    CaptureNext,
    CaptureAdjustRegion(i32, i32, bool),
    CaptureIntercept,
    BearingsRelease,
    BasicsDismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BasicsKeyRouting {
    Dismiss,
    EvaluateNormally,
}

pub(super) fn basics_key_routing(
    accepts_input: bool,
    state: KeyState,
    sym: Option<Keysym>,
) -> BasicsKeyRouting {
    if accepts_input
        && state == KeyState::Pressed
        && matches!(
            sym,
            Some(Keysym::Return | Keysym::KP_Enter | Keysym::Escape)
        )
    {
        BasicsKeyRouting::Dismiss
    } else {
        BasicsKeyRouting::EvaluateNormally
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ModalKeyRouting {
    Evaluate,
    RetireUnfocusedRelease,
    SuppressRelease,
}

pub(super) fn modal_key_routing(
    modal_active: bool,
    state: KeyState,
    release_is_suppressed: bool,
) -> ModalKeyRouting {
    if state == KeyState::Released && release_is_suppressed {
        ModalKeyRouting::SuppressRelease
    } else if modal_active && state == KeyState::Released {
        ModalKeyRouting::RetireUnfocusedRelease
    } else {
        ModalKeyRouting::Evaluate
    }
}

pub(super) fn handle<D, B>(
    session: &mut Session<D>,
    key_event: &B::KeyboardKeyEvent,
    socket_name: &OsStr,
) where
    D: SessionDriver,
    B: InputBackend,
{
    session.interactions.wheel_accumulator.reset_all();
    let keycode = key_event.key_code();
    let state = key_event.state();
    session.keyboard.side_modifiers.update(keycode, state);
    let time = key_event.time();
    if state == KeyState::Released {
        session.key_repeat.release(keycode);
    } else {
        session.key_repeat.cancel();
    }
    if state == KeyState::Pressed && session.cursor_policy.keyboard_press() {
        session.request_redraw();
    }
    let release_is_suppressed = state == KeyState::Released
        && session
            .interactions
            .suppressed_keys
            .release_is_suppressed(keycode);
    let accessibility = if session.shell.overlays.confirmation_modal_active() {
        crate::accessibility::KeyboardDisposition::Pass
    } else {
        crate::accessibility::process_key(
            session,
            std::time::Duration::from_millis(u64::from(time.millis())),
            keycode,
            state,
        )
    };
    let keyboard = session.keyboard_handle();
    let bindings_enabled = bindings_enabled(session);
    session.keyboard.delivery.begin();
    let mut is_modifier = false;
    let action = keyboard.input::<KeyboardOutcome, _>(
        session,
        keycode,
        state,
        SERIAL_COUNTER.next_serial(),
        time,
        |data, modifiers, handle| {
            is_modifier = handle.modified_sym().is_modifier_key();
            if data.shell.overlays.exit_modal_active() {
                if state == KeyState::Released {
                    return if release_is_suppressed {
                        FilterResult::Intercept(KeyboardOutcome::ExitIntercept)
                    } else {
                        FilterResult::Forward
                    };
                }
                return match handle.raw_latin_sym_or_raw_current_sym() {
                    Some(Keysym::Return | Keysym::KP_Enter) => {
                        FilterResult::Intercept(KeyboardOutcome::ExitConfirm)
                    }
                    Some(Keysym::Escape) => FilterResult::Intercept(KeyboardOutcome::ExitCancel),
                    _ => FilterResult::Intercept(KeyboardOutcome::ExitIntercept),
                };
            }
            // Orca's grabbed keys must not also drive compositor overlays.
            // Confirmation dialogs remain
            // above this path so their protected input policy is unchanged.
            if accessibility == crate::accessibility::KeyboardDisposition::Intercept {
                return FilterResult::Intercept(KeyboardOutcome::AccessibilityIntercept);
            }
            // The card is a one-time primer, not a modal. Intercept only its
            // dismissal keys; all other keys continue through modal checks and
            // the compositor keybind matcher below.
            if basics_key_routing(
                data.shell.overlays.basics_card_accepts_input(),
                state,
                handle.raw_latin_sym_or_raw_current_sym(),
            ) == BasicsKeyRouting::Dismiss
            {
                return FilterResult::Intercept(KeyboardOutcome::BasicsDismiss);
            }
            if state == KeyState::Released && data.shell.bearings.is_show_key_held(keycode.raw()) {
                return FilterResult::Intercept(KeyboardOutcome::BearingsRelease);
            }
            if state == KeyState::Pressed
                && handle.raw_latin_sym_or_raw_current_sym() == Some(Keysym::Escape)
                && crate::session::zoom_fit::showing(data)
            {
                return FilterResult::Intercept(KeyboardOutcome::ZoomFitLeave);
            }
            if data.shell.focus_cycle.is_open() {
                let sym = handle.raw_latin_sym_or_raw_current_sym();
                if state == KeyState::Released && matches!(sym, Some(Keysym::Alt_L | Keysym::Alt_R))
                {
                    return FilterResult::Forward;
                }
                if state == KeyState::Pressed && sym == Some(Keysym::Escape) {
                    return FilterResult::Intercept(KeyboardOutcome::FocusCycleCancel);
                }
                if state == KeyState::Pressed
                    && let Some(bind) = match_keyboard_binding(
                        &data.keyboard.binds,
                        modifiers,
                        data.keyboard.side_modifiers,
                        crate::input::BindingContext::default(),
                        sym,
                        keycode,
                    )
                    && matches!(bind.action, halley_config::Action::FocusCycle(_))
                {
                    return FilterResult::Intercept(KeyboardOutcome::Action(bind.clone()));
                }
                return FilterResult::Intercept(KeyboardOutcome::FocusCycleIntercept);
            }
            match modal_key_routing(
                data.capture.is_active() || data.shell.bring.is_open() || data.shell.join.is_open(),
                state,
                release_is_suppressed,
            ) {
                ModalKeyRouting::SuppressRelease => {
                    return FilterResult::Intercept(KeyboardOutcome::CaptureIntercept);
                }
                ModalKeyRouting::RetireUnfocusedRelease => {
                    // Focus is cleared for the lifetime of the overlay. Forwarding
                    // releases here reaches no client, but lets Smithay retire keys
                    // whose presses were forwarded before the modal opened.
                    return FilterResult::Forward;
                }
                ModalKeyRouting::Evaluate => {}
            }
            if data.capture.is_active() {
                let sym = handle.raw_latin_sym_or_raw_current_sym();
                if data.capture.kind() == Some(crate::capture::CaptureKind::Area) {
                    let direction = match sym {
                        Some(Keysym::Left) => Some((-10, 0)),
                        Some(Keysym::Right) => Some((10, 0)),
                        Some(Keysym::Up) => Some((0, -10)),
                        Some(Keysym::Down) => Some((0, 10)),
                        _ => None,
                    };
                    if let Some((dx, dy)) = direction {
                        return FilterResult::Intercept(KeyboardOutcome::CaptureAdjustRegion(
                            dx,
                            dy,
                            modifiers.shift,
                        ));
                    }
                }
                return match sym {
                    Some(Keysym::Escape) => FilterResult::Intercept(KeyboardOutcome::CaptureCancel),
                    Some(Keysym::Return | Keysym::KP_Enter) => {
                        FilterResult::Intercept(KeyboardOutcome::CaptureAccept)
                    }
                    Some(Keysym::Left | Keysym::Up) => {
                        FilterResult::Intercept(KeyboardOutcome::CapturePrevious)
                    }
                    Some(Keysym::Right | Keysym::Down) => {
                        FilterResult::Intercept(KeyboardOutcome::CaptureNext)
                    }
                    _ => FilterResult::Intercept(KeyboardOutcome::CaptureIntercept),
                };
            }
            if state != KeyState::Pressed {
                return FilterResult::Forward;
            }
            if data.shell.bring.is_open() {
                let sym = handle.raw_latin_sym_or_raw_current_sym();
                let toggled = match_keyboard_binding(
                    &data.keyboard.binds,
                    modifiers,
                    data.keyboard.side_modifiers,
                    crate::input::BindingContext::default(),
                    sym,
                    keycode,
                )
                .filter(|bind| bind.action == halley_config::Action::Bring);
                if let Some(bind) = toggled {
                    return FilterResult::Intercept(KeyboardOutcome::Action(bind.clone()));
                }
                let key = super::bring::key(
                    sym,
                    handle.modified_sym().key_char(),
                    modifiers.shift,
                    modifiers.ctrl,
                    modifiers.alt || modifiers.logo,
                );
                return FilterResult::Intercept(
                    key.map_or(KeyboardOutcome::BringIntercept, KeyboardOutcome::Bring),
                );
            }
            let sym = handle.raw_latin_sym_or_raw_current_sym();
            if data.shell.join.is_open() {
                let context = super::keyboard_binding_context(data);
                let toggled = match_keyboard_binding(
                    &data.keyboard.binds,
                    modifiers,
                    data.keyboard.side_modifiers,
                    context,
                    sym,
                    keycode,
                )
                .filter(|bind| bind.action == halley_config::Action::Join);
                if let Some(bind) = toggled {
                    return FilterResult::Intercept(KeyboardOutcome::Action(bind.clone()));
                }
                let key = super::join::key(
                    sym,
                    modifiers.ctrl || modifiers.alt || modifiers.logo,
                    data.settings.join.vim_keys,
                );
                return FilterResult::Intercept(
                    key.map_or(KeyboardOutcome::JoinIntercept, KeyboardOutcome::Join),
                );
            }
            // A launcher or another panel in use gets its keys.
            let selecting =
                data.shell.carry.selecting.is_some() && data.wayland.focused_layer.is_none();
            if selecting
                && let Some(key) = super::carry::select_key(
                    sym,
                    modifiers.shift,
                    modifiers.ctrl || modifiers.alt || modifiers.logo,
                )
            {
                return FilterResult::Intercept(KeyboardOutcome::Carry(key));
            }
            if !bindings_enabled {
                return FilterResult::Forward;
            }
            let context = super::keyboard_binding_context(data);
            match match_keyboard_binding(
                &data.keyboard.binds,
                modifiers,
                data.keyboard.side_modifiers,
                context,
                sym,
                keycode,
            ) {
                Some(bind) => FilterResult::Intercept(KeyboardOutcome::Action(bind.clone())),
                None if selecting && !is_modifier => {
                    FilterResult::Intercept(KeyboardOutcome::CarryIntercept)
                }
                None => FilterResult::Forward,
            }
        },
    );
    crate::input::keyboard_delivery::finish(session);
    // Only keys that reached an application show that it is being worked in.
    if action.is_none() && state == KeyState::Pressed && !is_modifier {
        super::super::decay::key_typed(session, crate::frame_clock::monotonic_now());
    }
    let pointer_output = session
        .wayland
        .space
        .output_under(session.pointer.position())
        .next()
        .map(Output::name);

    match action {
        Some(KeyboardOutcome::ExitConfirm) => {
            session.interactions.suppressed_keys.suppress(keycode);
            session.confirm_exit();
        }
        Some(KeyboardOutcome::ExitCancel) => {
            session.interactions.suppressed_keys.suppress(keycode);
            session.cancel_exit_confirmation();
        }
        Some(KeyboardOutcome::ExitIntercept) => {
            if state == KeyState::Pressed {
                session.interactions.suppressed_keys.suppress(keycode);
            }
        }
        Some(KeyboardOutcome::BasicsDismiss) => {
            session.interactions.suppressed_keys.suppress(keycode);
            session.dismiss_basics_card();
        }
        Some(KeyboardOutcome::Action(bind)) => {
            session.interactions.suppressed_keys.suppress(keycode);
            actions::dispatch(
                session,
                bind.action.clone(),
                socket_name,
                pointer_output.as_deref(),
                Some(keycode.raw()),
                actions::DispatchOrigin::Keyboard,
            );
            session.key_repeat.start(
                keycode,
                bind,
                session.settings.input.repeat_delay,
                session.settings.input.repeat_rate,
            );
        }
        Some(KeyboardOutcome::BearingsRelease) => {
            if session.shell.bearings.release_show_key(keycode.raw()) {
                session.request_redraw();
            }
        }
        Some(KeyboardOutcome::AccessibilityIntercept) => {}
        Some(KeyboardOutcome::ZoomFitLeave) => {
            session.interactions.suppressed_keys.suppress(keycode);
            crate::session::zoom_fit::leave(session);
        }
        Some(KeyboardOutcome::FocusCycleCancel) => {
            session.interactions.suppressed_keys.suppress(keycode);
            crate::shell::focus_cycle::cancel(session);
        }
        Some(KeyboardOutcome::FocusCycleIntercept) => {
            if state == KeyState::Pressed {
                session.interactions.suppressed_keys.suppress(keycode);
            }
        }
        Some(KeyboardOutcome::Bring(key)) => {
            session.interactions.suppressed_keys.suppress(keycode);
            crate::session::bring::key(session, key);
        }
        Some(KeyboardOutcome::BringIntercept) => {
            session.interactions.suppressed_keys.suppress(keycode);
        }
        Some(KeyboardOutcome::Join(key)) => {
            session.interactions.suppressed_keys.suppress(keycode);
            crate::session::join::choose::key(session, key);
        }
        Some(KeyboardOutcome::JoinIntercept) => {
            session.interactions.suppressed_keys.suppress(keycode);
        }
        Some(KeyboardOutcome::Carry(key)) => {
            session.interactions.suppressed_keys.suppress(keycode);
            crate::session::carry::select_key(session, key);
        }
        Some(KeyboardOutcome::CarryIntercept) => {
            session.interactions.suppressed_keys.suppress(keycode);
        }
        Some(KeyboardOutcome::CaptureAccept) => {
            if session.capture.menu_is_active() {
                if session
                    .capture
                    .activate_selected_menu(&session.wayland.space)
                {
                    update_capture_pointer(session, session.pointer.position());
                    session.request_redraw();
                }
            } else if crate::capture::accept_selected(session) {
                session.interactions.suppressed_keys.suppress(keycode);
            }
        }
        Some(KeyboardOutcome::CaptureCancel) => {
            if session.capture.return_to_menu() {
                session.request_redraw();
            } else if crate::capture::cancel_selected(session) {
                session.interactions.suppressed_keys.suppress(keycode);
            }
        }
        Some(KeyboardOutcome::CapturePrevious) => {
            if session.capture.move_menu_selection(-1)
                || crate::capture::move_source_selection(session, -1)
                || crate::capture::move_screenshot_selection(session, -1)
            {
                session.request_redraw();
            }
        }
        Some(KeyboardOutcome::CaptureNext) => {
            if session.capture.move_menu_selection(1)
                || crate::capture::move_source_selection(session, 1)
                || crate::capture::move_screenshot_selection(session, 1)
            {
                session.request_redraw();
            }
        }
        Some(KeyboardOutcome::CaptureAdjustRegion(dx, dy, resize)) => {
            if session.capture.adjust_region(dx, dy, resize) {
                session.request_redraw();
            }
        }
        Some(KeyboardOutcome::CaptureIntercept) | None => {}
    }

    if state == KeyState::Released
        && session.shell.focus_cycle.is_open()
        && !keyboard.modifier_state().alt
    {
        crate::shell::focus_cycle::commit(session, SERIAL_COUNTER.next_serial());
    }
}
