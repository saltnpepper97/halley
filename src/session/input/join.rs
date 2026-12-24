//! The mouse and keyboard while a window to join is being chosen. Both belong
//! to that until it is done.

use halley_core::join::Side;

use super::*;
use crate::input::buttons::BTN_RIGHT;
use crate::session::join::choose;
use crate::shell::join::Key;

pub(super) fn handle_pointer<D: SessionDriver, B: InputBackend>(
    session: &mut Session<D>,
    event: &InputEvent<B>,
) -> bool {
    if !session.shell.join.is_open() {
        return false;
    }
    match event {
        InputEvent::PointerMotion { .. } | InputEvent::PointerMotionAbsolute { .. } => {
            choose::point(session, session.pointer.position().into());
        }
        InputEvent::PointerButton { event } => {
            let button = event.button_code();
            if event.state() == ButtonState::Pressed {
                session.interactions.screenshot_buttons.suppress(button);
                match button {
                    BTN_LEFT => choose::press(session, session.pointer.position().into()),
                    BTN_RIGHT => choose::key(session, Key::Cancel),
                    _ => {}
                }
            } else if session
                .interactions
                .screenshot_buttons
                .release_is_suppressed(button)
            {
                if button == BTN_LEFT {
                    choose::release(session);
                }
            } else {
                // Held since before, so its app is still waiting.
                return false;
            }
        }
        InputEvent::PointerAxis { .. } => session.interactions.wheel_accumulator.reset_all(),
        _ => return false,
    }
    true
}

pub(super) fn key(sym: Option<Keysym>, other_modifier: bool, vim_keys: bool) -> Option<Key> {
    let sym = sym?;
    if sym == Keysym::Escape {
        return Some(Key::Cancel);
    }
    if other_modifier {
        return None;
    }
    Some(match sym {
        Keysym::Left => Key::Side(Side::Left),
        Keysym::Right => Key::Side(Side::Right),
        Keysym::Up => Key::Side(Side::Up),
        Keysym::Down => Key::Side(Side::Down),
        Keysym::h | Keysym::H if vim_keys => Key::Side(Side::Left),
        Keysym::l | Keysym::L if vim_keys => Key::Side(Side::Right),
        Keysym::k | Keysym::K if vim_keys => Key::Side(Side::Up),
        Keysym::j | Keysym::J if vim_keys => Key::Side(Side::Down),
        Keysym::BackSpace => Key::Back,
        sym => Key::Letter(
            sym.key_char()
                .filter(|letter| letter.is_alphabetic())?
                .to_lowercase()
                .next()?,
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_choose_and_arrows_place() {
        let plain = |sym, vim| key(Some(sym), false, vim);
        assert_eq!(plain(Keysym::f, false), Some(Key::Letter('f')));
        assert_eq!(plain(Keysym::F, false), Some(Key::Letter('f')));
        assert_eq!(plain(Keysym::h, false), Some(Key::Letter('h')));
        assert_eq!(plain(Keysym::h, true), Some(Key::Side(Side::Left)));
        assert_eq!(plain(Keysym::Down, false), Some(Key::Side(Side::Down)));
        assert_eq!(plain(Keysym::BackSpace, false), Some(Key::Back));
        assert_eq!(plain(Keysym::F5, false), None);
        assert_eq!(key(Some(Keysym::f), true, false), None);
        assert_eq!(key(Some(Keysym::Escape), true, false), Some(Key::Cancel));
    }
}
