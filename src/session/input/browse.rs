//! The mouse and keyboard while Browse is open. It has
//! them to itself.

use halley_config::Direction;

use super::*;
use crate::input::buttons::BTN_RIGHT;
use crate::session::browse::{self, Key};
use crate::shell::browse::field::{Edit, Reach};

pub(super) fn handle_pointer<D: SessionDriver, B: InputBackend>(
    session: &mut Session<D>,
    event: &InputEvent<B>,
) -> bool {
    if !session.shell.browse.is_open() {
        return false;
    }
    let position = session.pointer.position().into();
    match event {
        InputEvent::PointerMotion { .. } | InputEvent::PointerMotionAbsolute { .. } => {
            browse::hover(session, position);
        }
        InputEvent::PointerButton { event } if event.state() == ButtonState::Pressed => {
            let button = event.button_code();
            session.interactions.screenshot_buttons.suppress(button);
            if matches!(button, BTN_LEFT | BTN_RIGHT) {
                browse::press(session, position, button == BTN_RIGHT);
            }
        }
        // One held since before the mosaic opened has an app that still waits.
        InputEvent::PointerButton { .. } => {
            browse::release(session);
            return false;
        }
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
    let word = |letter, word| if ctrl { word } else { letter };
    Some(match sym? {
        // Alone, the arrows do what suits where the keys go.
        Keysym::Left if ctrl || shift => {
            Key::Edit(Edit::Move(word(Reach::Back, Reach::WordBack), shift))
        }
        Keysym::Right if ctrl || shift => {
            Key::Edit(Edit::Move(word(Reach::Forward, Reach::WordForward), shift))
        }
        Keysym::Home => Key::Edit(Edit::Move(Reach::Start, shift)),
        Keysym::End => Key::Edit(Edit::Move(Reach::End, shift)),
        Keysym::a if ctrl => Key::Edit(Edit::SelectAll),
        Keysym::u if ctrl => Key::Edit(Edit::Delete(Reach::Start)),
        Keysym::BackSpace => Key::Edit(Edit::Delete(word(Reach::Back, Reach::WordBack))),
        Keysym::Delete => Key::Edit(Edit::Delete(word(Reach::Forward, Reach::WordForward))),
        Keysym::Up => Key::Move(Direction::Up),
        Keysym::Down => Key::Move(Direction::Down),
        Keysym::Left => Key::Move(Direction::Left),
        Keysym::Right => Key::Move(Direction::Right),
        Keysym::space if !ctrl => Key::Space,
        Keysym::Tab if !ctrl && !shift => Key::Mark,
        Keysym::Return | Keysym::KP_Enter if shift => Key::Visit,
        Keysym::Return | Keysym::KP_Enter => Key::Take,
        Keysym::Escape => Key::Leave,
        _ if ctrl => return None,
        _ => Key::Edit(Edit::Insert(
            text.filter(|text| !text.is_control())?.to_string(),
        )),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_filter_and_the_rest_chooses() {
        let plain = |sym, text| key(Some(sym), text, false, false, false);
        assert_eq!(
            plain(Keysym::s, Some('s')),
            Some(Key::Edit(Edit::Insert("s".into())))
        );
        assert_eq!(plain(Keysym::space, Some(' ')), Some(Key::Space));
        assert_eq!(plain(Keysym::Tab, Some('\t')), Some(Key::Mark));
        assert_eq!(
            key(Some(Keysym::ISO_Left_Tab), Some('\t'), true, false, false),
            None
        );
        assert_eq!(plain(Keysym::Return, Some('\r')), Some(Key::Take));
        assert_eq!(plain(Keysym::F5, None), None);
        assert_eq!(
            key(Some(Keysym::Return), None, true, false, false),
            Some(Key::Visit)
        );
        assert_eq!(
            key(Some(Keysym::BackSpace), None, false, true, false),
            Some(Key::Edit(Edit::Delete(Reach::WordBack)))
        );
        assert_eq!(key(Some(Keysym::b), Some('b'), false, false, true), None);
        assert_eq!(key(Some(Keysym::k), Some('k'), false, true, false), None);
        assert_eq!(
            key(Some(Keysym::Left), None, true, true, false),
            Some(Key::Edit(Edit::Move(Reach::WordBack, true)))
        );
        assert_eq!(plain(Keysym::Left, None), Some(Key::Move(Direction::Left)));
    }
}
