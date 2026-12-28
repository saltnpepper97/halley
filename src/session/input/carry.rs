//! The mouse and keyboard on the drawer of carried windows.

use halley_config::Direction;

use super::*;
use crate::input::buttons::BTN_RIGHT;
use crate::session::carry::{self, SelectKey};
use crate::shell::carry::{Hit, Press};

/// Claims presses on the drawer and what follows from them. A press elsewhere
/// only ends selecting with the keyboard.
pub(super) fn handle_pointer<D: SessionDriver, B: InputBackend>(
    session: &mut Session<D>,
    event: &InputEvent<B>,
) -> bool {
    let InputEvent::PointerButton { event } = event else {
        return false;
    };
    let button = event.button_code();
    if event.state() == ButtonState::Released {
        if session
            .shell
            .carry
            .press
            .as_ref()
            .is_none_or(|press| press.button != button)
        {
            return false;
        }
        let press = session.shell.carry.press.take().expect("checked above");
        if carry::hit(session).is_some_and(|(_, hit)| hit == press.hit) {
            carry::click(session, &press.output, press.hit, button, press.shown);
        }
        session.request_redraw();
        return true;
    }
    session.shell.carry.press = None;
    let hit = carry::hit(session);
    if session.shell.carry.selecting.take().is_some() {
        session.request_redraw();
    }
    let Some((output, hit)) = hit.filter(|_| matches!(button, BTN_LEFT | BTN_RIGHT)) else {
        return false;
    };
    let shown = carry::is_shown(session, &output.name());
    wayland::focus::select_output(&mut session.wayland, &output);
    session.shell.carry.press = Some(Press {
        output: output.name(),
        hit,
        button,
        at: session.pointer.position().into(),
        shown,
    });
    true
}

/// Turns a held press into pulling the handle or a window.
pub(super) fn pointer_moved<D: SessionDriver>(session: &mut Session<D>) {
    let position = session.pointer.position();
    let threshold = session.settings.input.drag_threshold;
    let Some(press) = session
        .shell
        .carry
        .press
        .clone()
        .filter(|press| press.button == BTN_LEFT)
        .filter(|press| drag_threshold_reached(press.at, position, threshold))
    else {
        return;
    };
    session.shell.carry.press = None;
    match press.hit {
        Hit::Thumbnail(id) | Hit::Close(id) => {
            carry::drag_out(session, id, &press.output, press.button, press.at);
            if !session.interactions.has_grab() {
                session
                    .interactions
                    .screenshot_buttons
                    .suppress(press.button);
            }
        }
        Hit::Handle => {
            // Its release belongs to the pull, not to what is under it.
            session
                .interactions
                .screenshot_buttons
                .suppress(press.button);
            let pull = Point::from(position) - press.at;
            carry::pull_handle(session, &press.output, pull);
        }
    }
}

/// What a key does while a thumbnail is selected. Keys that are not for the
/// drawer still reach keybinds, so workspaces can be switched meanwhile.
pub(super) fn select_key(
    sym: Option<Keysym>,
    ctrl: bool,
    other_modifier: bool,
) -> Option<SelectKey> {
    let sym = sym?;
    if other_modifier || ctrl && !matches!(sym, Keysym::Return | Keysym::KP_Enter) {
        return None;
    }
    Some(match sym {
        Keysym::Up => SelectKey::Move(Direction::Up),
        Keysym::Down => SelectKey::Move(Direction::Down),
        Keysym::Left => SelectKey::Move(Direction::Left),
        Keysym::Right => SelectKey::Move(Direction::Right),
        Keysym::Return | Keysym::KP_Enter if ctrl => SelectKey::Scatter,
        // With Shift too, as in Browse, where that never brings more than one.
        Keysym::Return | Keysym::KP_Enter => SelectKey::Drop,
        Keysym::BackSpace => SelectKey::SendBack,
        Keysym::Escape => SelectKey::Leave,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_keys_leave_keybinds_alone() {
        let key = |sym, ctrl, other| select_key(Some(sym), ctrl, other);
        assert_eq!(key(Keysym::Return, false, false), Some(SelectKey::Drop));
        assert_eq!(key(Keysym::Return, true, false), Some(SelectKey::Scatter));
        assert_eq!(
            key(Keysym::BackSpace, false, false),
            Some(SelectKey::SendBack)
        );
        assert_eq!(key(Keysym::Left, true, false), None, "a bound chord");
        assert_eq!(key(Keysym::Left, false, true), None, "a bound chord");
        assert_eq!(key(Keysym::a, false, false), None);
    }
}
