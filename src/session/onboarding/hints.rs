//! One line about a feature, once, at the moment it would first help.
//!
//! A hint never takes input, and a feature the user already found is never
//! pointed out. What is done is kept in the user state file beside the basics
//! card, and like the card, hints only appear in native sessions.

use std::time::Duration;

use halley_config::Action;
use halley_core::join::Frame;
use smithay::output::Output;

use super::{Session, SessionDriver, bring, join, travel};
use crate::input::BindingContext;
use crate::input::keybinds::{BackendKind, shortcut_label};

/// Time between two hints, so that they never come as a lecture.
const APART: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hint {
    Bring,
    Join,
    Carry,
}

impl Hint {
    const ALL: [Self; 3] = [Self::Bring, Self::Join, Self::Carry];

    /// Its name in the user state file, which must not change.
    fn name(self) -> &'static str {
        match self {
            Self::Bring => "bring",
            Self::Join => "join",
            Self::Carry => "carry",
        }
    }

    fn action(self) -> Action {
        match self {
            Self::Bring => Action::Bring,
            Self::Join => Action::Join,
            Self::Carry => Action::CarryPickUp,
        }
    }

    fn text(self, chord: &str) -> String {
        match self {
            Self::Bring => format!("A window is out of view. {chord} brings it here"),
            Self::Join => format!("{chord} joins two windows side by side"),
            Self::Carry => format!("{chord} carries a window along as you switch workspaces"),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Hints {
    last: Option<Duration>,
    /// A window was just sent to another workspace.
    sent_away: bool,
}

/// Take note of an action the user chose.
pub(super) fn used<D: SessionDriver>(session: &mut Session<D>, action: &Action) {
    if D::BACKEND_KIND != BackendKind::Tty {
        return;
    }
    if let Some(hint) = Hint::ALL.into_iter().find(|hint| hint.action() == *action) {
        session.user_state.finish_hint(hint.name());
    }
    if matches!(action, Action::MoveToWorkspace(_)) {
        session.hints.sent_away = true;
    }
}

/// Show the hint that fits what is on a monitor, if one is still to come.
pub(super) fn refresh<D: SessionDriver>(session: &mut Session<D>, output: &Output, now: Duration) {
    if crate::wayland::focus::selected_output(&session.wayland) != Some(output) {
        return;
    }
    let sent_away = std::mem::take(&mut session.hints.sent_away);
    let config = session.settings.overlays.notifications;
    if D::BACKEND_KIND != BackendKind::Tty
        || !config.hints
        || Hint::ALL
            .iter()
            .all(|hint| session.user_state.hint_done(hint.name()))
        || session
            .hints
            .last
            .is_some_and(|last| now.saturating_sub(last) < APART)
        || !travel::allowed(session)
        || session.shell.choosing_window()
        || session.fullscreen.presents_immersive_on_output(output)
    {
        return;
    }
    let fits = |hint: &Hint| match hint {
        Hint::Bring => bring::out_of_view(session, output, now),
        Hint::Join => next_to_each_other(session, output),
        Hint::Carry => sent_away,
    };
    let Some((hint, chord)) = Hint::ALL
        .into_iter()
        .filter(|hint| !session.user_state.hint_done(hint.name()))
        .find_map(|hint| {
            let bound = |action: &Action| *action == hint.action();
            let chord = shortcut_label(&session.keyboard.binds, BindingContext::field(), bound)?;
            fits(&hint).then_some((hint, chord))
        })
    else {
        return;
    };
    if session.shell.overlays.show_hint(
        output.name(),
        hint.text(&chord),
        config.hint_duration_ms,
        now,
    ) {
        session.hints.last = Some(now);
        session.user_state.finish_hint(hint.name());
        session.request_redraw();
    }
}

/// Whether the focused window has another beside it, as if they were a pair.
fn next_to_each_other<D: SessionDriver>(session: &Session<D>, output: &Output) -> bool {
    let Some(focused) = session.windows.focused() else {
        return false;
    };
    let frames = |is_focused: bool| {
        session
            .windows
            .records()
            .filter(|record| record.attached && record.shown() && record.output == output.name())
            .filter(move |record| (record.id == focused) == is_focused)
            .filter(|record| session.joins.of(record.id).is_none())
            .map(|record| join::frame_of(session, record))
    };
    let reach = join::gap(session).max(0) * 2;
    frames(true).any(|one| frames(false).any(|other| beside(one, other, reach)))
}

/// Whether two windows stand side by side, no further apart than `reach` and
/// level for at least half of the shorter one.
fn beside(a: Frame, b: Frame, reach: i32) -> bool {
    let (left, right) = if a.x <= b.x { (a, b) } else { (b, a) };
    let apart = right.x - (left.x + left.w);
    let level = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    (0..=reach).contains(&apart) && level * 2 >= a.h.min(b.h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: i32, y: i32, w: i32, h: i32) -> Frame {
        Frame { x, y, w, h }
    }

    #[test]
    fn only_neighbours_on_a_level_look_like_a_pair() {
        let one = frame(0, 0, 400, 300);
        assert!(beside(one, frame(420, 20, 500, 300), 40));
        assert!(beside(frame(420, 20, 500, 300), one, 40));
        assert!(!beside(one, frame(300, 0, 400, 300), 40), "overlapping");
        assert!(!beside(one, frame(600, 0, 400, 300), 40), "far away");
        assert!(!beside(one, frame(420, 280, 400, 300), 40), "at a corner");
        assert!(!beside(one, frame(0, 320, 400, 300), 40), "underneath");
    }

    #[test]
    fn a_hint_names_the_key_it_is_about() {
        for hint in Hint::ALL {
            assert!(hint.text("Super+X").contains("Super+X"));
        }
    }
}
