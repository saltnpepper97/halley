//! Focusing a monitor because the mouse moved there.

use std::time::Duration;

use super::{Session, SessionDriver};

/// Where the mouse is, and the monitor it just moved to.
#[derive(Debug, Default)]
pub(crate) struct MonitorCrossing {
    on: Option<String>,
    /// The monitor to focus, and when.
    waiting: Option<(String, Duration)>,
}

impl MonitorCrossing {
    /// The mouse moved. Only getting to another monitor starts the wait.
    fn moved(&mut self, output: &str, due: Duration) {
        if self.on.as_deref() == Some(output) {
            return;
        }
        let crossed = self.on.replace(output.to_string()).is_some();
        self.waiting = crossed.then(|| (output.to_string(), due));
    }

    fn due(&self, now: Duration) -> Option<&str> {
        self.waiting
            .as_ref()
            .filter(|(_, at)| *at <= now)
            .map(|(output, _)| output.as_str())
    }
}

pub(super) fn pointer_moved<D: SessionDriver>(
    session: &mut Session<D>,
    output: &smithay::output::Output,
) {
    let delay = Duration::from_millis(u64::from(session.settings.input.focus_monitor_delay_ms));
    let due = crate::frame_clock::monotonic_now() + delay;
    session
        .interactions
        .monitor_crossing
        .moved(&output.name(), due);
}

/// Focus the monitor the mouse stayed on. While something else holds the mouse
/// or the keyboard, this waits.
pub(super) fn tick<D: SessionDriver>(session: &mut Session<D>, now: Duration) {
    let Some(name) = session.interactions.monitor_crossing.due(now) else {
        return;
    };
    let target = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == name)
        .cloned();
    let there = crate::wayland::focus::selected_output(&session.wayland) == target.as_ref();
    if session.settings.input.focus_monitor_on_enter
        && !there
        && let Some(target) = target
    {
        if session.session_lock.active()
            || session.shell.overlays.confirmation_modal_active()
            || super::focus::hover_is_blocked(session)
        {
            return;
        }
        super::focus_last_on_output(session, &target);
    }
    session.interactions.monitor_crossing.waiting = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn only_staying_on_another_monitor_counts() {
        let mut crossing = MonitorCrossing::default();
        crossing.moved("left", AT(100));
        assert_eq!(crossing.due(AT(500)), None, "it was there all along");

        // Passing through the middle one.
        crossing.moved("middle", AT(600));
        crossing.moved("right", AT(650));
        assert_eq!(crossing.due(AT(620)), None);
        // Moving around there does not put it off.
        crossing.moved("right", AT(900));
        assert_eq!(crossing.due(AT(650)), Some("right"));

        // Out and straight back.
        crossing.waiting = None;
        crossing.moved("left", AT(1000));
        crossing.moved("right", AT(1050));
        assert_eq!(crossing.due(AT(1040)), None);
        assert_eq!(crossing.due(AT(1050)), Some("right"));
    }
}
