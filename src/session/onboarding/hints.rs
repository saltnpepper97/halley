//! One line about a feature, once, at the moment it would first help.
//!
//! A hint never takes input, and a feature the user already found is never
//! pointed out. What is done is kept in the user state file beside the basics
//! card, and like the card, hints only appear in native sessions.

use std::time::Duration;

use halley_config::Action;
use smithay::output::Output;

use super::{Session, SessionDriver, browse, tiling, travel};
use crate::input::BindingContext;
use crate::input::keybinds::{BackendKind, shortcut_label};

/// Time between two hints, so that they never come as a lecture.
const APART: Duration = Duration::from_secs(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hint {
    Browse,
    Tiling,
    Carry,
}

impl Hint {
    const ALL: [Self; 3] = [Self::Browse, Self::Tiling, Self::Carry];

    /// Its name in the user state file, which must not change.
    fn name(self) -> &'static str {
        match self {
            Self::Browse => "browse",
            Self::Tiling => "tiling",
            Self::Carry => "carry",
        }
    }

    fn action(self) -> Action {
        match self {
            Self::Browse => Action::Browse,
            Self::Tiling => Action::Tiling,
            Self::Carry => Action::CarryPickUp,
        }
    }

    fn text(self, chord: &str) -> String {
        match self {
            Self::Browse => format!("A window is out of view. {chord} brings it here"),
            Self::Tiling => format!("{chord} tiles the windows you see"),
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
        Hint::Browse => browse::out_of_view(session, output, now),
        Hint::Tiling => tiling::worth_a_hint(session, output),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hint_names_the_key_it_is_about() {
        for hint in Hint::ALL {
            assert!(hint.text("Super+X").contains("Super+X"));
        }
    }
}
