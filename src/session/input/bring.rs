//! The mouse and keyboard while the mosaic of windows to bring is open. It has
//! them to itself.

use halley_config::Direction;

use super::*;
use crate::input::buttons::BTN_RIGHT;
use crate::session::bring::{self, Key};

pub(super) fn handle_pointer<D: SessionDriver, B: InputBackend>(
    session: &mut Session<D>,
    event: &InputEvent<B>,
) -> bool {
    if !session.shell.bring.is_open() {
        return false;
    }
    let position = session.pointer.position().into();
    match event {
        InputEvent::PointerMotion { .. } | InputEvent::PointerMotionAbsolute { .. } => {
            bring::hover(session, position);
        }
        InputEvent::PointerButton { event } if event.state() == ButtonState::Pressed => {
            let button = event.button_code();
            session.interactions.screenshot_buttons.suppress(button);
            if matches!(button, BTN_LEFT | BTN_RIGHT) {
                bring::press(session, position, button == BTN_RIGHT);
            }
        }
        // Held since before the mosaic opened, so its app is still waiting.
        InputEvent::PointerButton { .. } => return false,
        InputEvent::PointerAxis { .. } => session.interactions.wheel_accumulator.reset_all(),
        _ => return false,
    }
    true
}

/// What a key does. `text` is what it would type.
pub(super) fn key(
    sym: Option<Keysym>,
    text: Option<char>,
    shift: bool,
    ctrl: bool,
    other_modifier: bool,
) -> Option<Key> {
    if other_modifier {
        return None;
    }
    Some(match sym? {
        Keysym::Up => Key::Move(Direction::Up),
        Keysym::Down => Key::Move(Direction::Down),
        Keysym::Left => Key::Move(Direction::Left),
        Keysym::Right => Key::Move(Direction::Right),
        Keysym::Tab | Keysym::ISO_Left_Tab if shift => Key::Previous,
        Keysym::Tab => Key::Next,
        Keysym::Return | Keysym::KP_Enter if shift => Key::Visit,
        Keysym::Return | Keysym::KP_Enter => Key::Take,
        Keysym::Escape => Key::Leave,
        Keysym::BackSpace if ctrl => Key::Clear,
        Keysym::BackSpace => Key::Erase,
        Keysym::space => Key::Mark,
        _ if ctrl => return None,
        _ => Key::Type(
            text.filter(|text| !text.is_control() && !text.is_whitespace())?
                .to_string(),
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_filter_and_the_rest_chooses() {
        let plain = |sym, text| key(Some(sym), text, false, false, false);
        assert_eq!(plain(Keysym::s, Some('s')), Some(Key::Type("s".into())));
        assert_eq!(plain(Keysym::space, Some(' ')), Some(Key::Mark));
        assert_eq!(plain(Keysym::Return, Some('\r')), Some(Key::Take));
        assert_eq!(plain(Keysym::F5, None), None);
        assert_eq!(
            key(Some(Keysym::Return), None, true, false, false),
            Some(Key::Visit)
        );
        assert_eq!(
            key(Some(Keysym::BackSpace), None, false, true, false),
            Some(Key::Clear)
        );
        assert_eq!(key(Some(Keysym::b), Some('b'), false, false, true), None);
        assert_eq!(key(Some(Keysym::u), Some('u'), false, true, false), None);
    }
}
