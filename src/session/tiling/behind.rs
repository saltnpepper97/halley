//! The sign that windows wait behind the tiles of a monitor: what it says, and
//! what a click on it does.

use std::time::Duration;

use halley_config::Action;
use smithay::output::Output;
use smithay::utils::{Logical, Point};

use super::super::{Session, SessionDriver, carry, pins};
use crate::input::BindingContext;
use crate::input::keybinds::shortcut_label;
use crate::shell::behind::{Manner, Place, Waiting};
use crate::shell::browse::search;

/// Bring the sign of a monitor up to date. There is none over a fullscreen
/// window. Returns whether it is still moving.
pub(in crate::session) fn refresh<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    let name = output.name();
    if session.fullscreen.presents_immersive_on_output(output) {
        session.shell.tiling.behind.clear(&name);
        return false;
    }
    // It opens and moves like the icons it stands beside.
    let icons = &session.settings.attention;
    let shown = waiting(session, &name).map(|waiting| {
        let place = Place::beside(
            pins::sign_on(session, output),
            waiting.count,
            &session.settings.field.pins,
            session.settings.font.size,
            output,
            icons.gap,
        );
        (waiting, place)
    });
    let pointer = carry::usable_point(session, output, session.pointer.position().into());
    let manner = Manner {
        delay: Duration::from_millis(icons.hover_delay_ms.into()),
        motion: crate::animation::motion(icons.motion, session.settings.animations.enabled),
    };
    let state = &mut session.shell.tiling.behind;
    state.arrange(&name, shown, pointer, manner, now)
}

fn waiting<D: SessionDriver>(session: &Session<D>, output: &str) -> Option<Waiting> {
    if !session.settings.tiling.behind_sign {
        return None;
    }
    let behind = super::behind(session, output);
    let next = behind.last()?;
    let length = session.settings.attention.title_length as usize;
    Some(Waiting {
        count: behind.len(),
        next: next.id,
        title: search::shorten(next.title.trim(), length),
        key: shortcut_label(&session.keyboard.binds, BindingContext::field(), |action| {
            *action == Action::FetchBehind
        }),
    })
}

/// The monitor whose sign is at a place on screen.
pub(in crate::session) fn sign_at<D: SessionDriver>(
    session: &Session<D>,
    position: Point<f64, Logical>,
) -> Option<Output> {
    let output = session.wayland.space.output_under(position).next()?;
    let at = carry::usable_point(session, output, position)?;
    let now = crate::frame_clock::monotonic_now();
    let state = &session.shell.tiling.behind;
    state.is_at(&output.name(), at, now).then(|| output.clone())
}

/// The mouse moved. Going onto the sign or off it needs a frame.
pub(in crate::session) fn pointer_moved<D: SessionDriver>(session: &mut Session<D>) {
    let on = sign_at(session, session.pointer.position().into());
    let state = &session.shell.tiling.behind;
    let changed = session
        .wayland
        .space
        .outputs()
        .any(|output| state.under(&output.name()) != (on.as_ref() == Some(output)));
    if changed {
        session.request_redraw();
    }
}

/// A click or a tap on the sign gets the last window back. Returns whether it was
/// on it.
pub(in crate::session) fn press<D: SessionDriver>(
    session: &mut Session<D>,
    position: Point<f64, Logical>,
) -> bool {
    let Some(output) = sign_at(session, position) else {
        return false;
    };
    crate::wayland::focus::select_output(&mut session.wayland, &output);
    super::fetch_behind(session, &output.name());
    session.request_redraw();
    true
}
