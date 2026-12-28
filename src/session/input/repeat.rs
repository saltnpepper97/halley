use std::time::Duration;

use calloop::timer::{TimeoutAction, Timer};
use calloop::{LoopHandle, RegistrationToken};
use smithay::backend::input::Keycode;
use smithay::input::keyboard::ModifiersState;
use smithay::output::Output;

use super::{Session, SessionDriver};
use crate::input::keybinds::ResolvedBind;
use crate::session::{browse, key_move};

/// What a held key does again and again.
#[derive(Clone)]
pub(crate) enum Held {
    Bind(ResolvedBind),
    /// Typing and moving about in Browse, with Shift and Ctrl as they were.
    Browse(browse::Key, (bool, bool)),
}

#[derive(Clone)]
struct ActiveRepeat {
    generation: u64,
    keycode: Keycode,
    held: Held,
    interval: Duration,
}

#[derive(Default)]
struct Tracker {
    generation: u64,
    active: Option<ActiveRepeat>,
}

impl Tracker {
    fn start(
        &mut self,
        keycode: Keycode,
        held: Held,
        delay_ms: i32,
        rate: i32,
    ) -> Option<(u64, Duration)> {
        self.cancel();
        let repeats = match &held {
            Held::Bind(bind) => bind.repeat,
            Held::Browse(key, _) => key.repeats(),
        };
        if !repeats || rate <= 0 {
            return None;
        }
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        self.active = Some(ActiveRepeat {
            generation,
            keycode,
            held,
            interval: repeat_interval(rate),
        });
        Some((generation, Duration::from_millis(delay_ms.max(0) as u64)))
    }

    /// Whether the key of this action is still down.
    fn holds(&self, action: &halley_config::Action) -> bool {
        self.active.as_ref().is_some_and(
            |active| matches!(&active.held, Held::Bind(bind) if bind.action == *action),
        )
    }

    fn cancel(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.active = None;
    }

    fn release(&mut self, keycode: Keycode) -> bool {
        if self
            .active
            .as_ref()
            .is_some_and(|active| active.keycode == keycode)
        {
            self.cancel();
            true
        } else {
            false
        }
    }

    fn tick(
        &mut self,
        generation: u64,
        modifiers: &ModifiersState,
        sides: crate::input::SideModifiers,
        context: crate::input::BindingContext,
    ) -> Option<(Held, Duration)> {
        let active = self
            .active
            .as_ref()
            .filter(|active| active.generation == generation)?;
        let still_held = match &active.held {
            Held::Bind(bind) => {
                context.allows(bind.scope)
                    && crate::input::keyboard_modifiers_match(
                        modifiers,
                        sides,
                        bind.modifiers,
                        bind.trigger,
                        active.keycode,
                    )
            }
            Held::Browse(_, with) => *with == (modifiers.shift, modifiers.ctrl),
        };
        if !still_held {
            self.cancel();
            return None;
        }
        Some((active.held.clone(), active.interval))
    }
}

fn repeat_interval(rate: i32) -> Duration {
    Duration::from_secs_f64(1.0 / f64::from(rate.max(1)))
}

/// Owns the single compositor key-repeat timer for a seat.
pub(crate) struct Policy<D: SessionDriver> {
    tracker: Tracker,
    loop_handle: LoopHandle<'static, Session<D>>,
    timer: Option<RegistrationToken>,
}

impl<D: SessionDriver> Policy<D> {
    pub fn new(loop_handle: LoopHandle<'static, Session<D>>) -> Self {
        Self {
            tracker: Tracker::default(),
            loop_handle,
            timer: None,
        }
    }

    pub fn start(&mut self, keycode: Keycode, held: Held, delay_ms: i32, rate: i32) {
        self.cancel_timer();
        let Some((generation, delay)) = self.tracker.start(keycode, held, delay_ms, rate) else {
            return;
        };
        match self.loop_handle.insert_source(
            Timer::from_duration(delay.max(Duration::from_millis(1))),
            move |_, _, session| repeat_tick(session, generation),
        ) {
            Ok(token) => self.timer = Some(token),
            Err(error) => {
                self.tracker.cancel();
                tracing::warn!("keybinds: failed to arm repeat timer: {error}");
            }
        }
    }

    pub fn release(&mut self, keycode: Keycode) {
        if self.tracker.release(keycode) {
            self.cancel_timer();
        }
    }

    pub fn cancel(&mut self) {
        self.tracker.cancel();
        self.cancel_timer();
    }

    pub fn holds(&self, action: &halley_config::Action) -> bool {
        self.tracker.holds(action)
    }

    fn cancel_timer(&mut self) {
        if let Some(token) = self.timer.take() {
            self.loop_handle.remove(token);
        }
    }
}

fn repeat_tick<D: SessionDriver>(session: &mut Session<D>, generation: u64) -> TimeoutAction {
    let modifiers = session.keyboard_handle().modifier_state();
    let sides = session.keyboard.side_modifiers;
    let context = super::keyboard_binding_context(session);
    let Some((held, interval)) = session
        .key_repeat
        .tracker
        .tick(generation, &modifiers, sides, context)
    else {
        session.key_repeat.timer = None;
        return TimeoutAction::Drop;
    };
    let allowed = match &held {
        Held::Bind(bind) => repeat_allowed(session, &bind.action),
        Held::Browse(..) => session.shell.browse.is_open() && !session.session_lock.active(),
    };
    if !allowed {
        session.key_repeat.tracker.cancel();
        session.key_repeat.timer = None;
        return TimeoutAction::Drop;
    }
    let action = match held {
        Held::Bind(bind) => bind.action,
        Held::Browse(key, _) => {
            browse::key(session, key);
            return TimeoutAction::ToDuration(interval);
        }
    };
    if key_move::hold(session, &action) {
        return TimeoutAction::ToDuration(key_move::CHECK);
    }
    let Some(socket_name) = session.wayland_display.clone() else {
        session.key_repeat.tracker.cancel();
        session.key_repeat.timer = None;
        return TimeoutAction::Drop;
    };
    let pointer_output = session
        .wayland
        .space
        .output_under(session.pointer.position())
        .next()
        .map(Output::name);
    super::actions::dispatch(
        session,
        action,
        &socket_name,
        pointer_output.as_deref(),
        super::actions::DispatchOrigin::Keyboard,
    );
    TimeoutAction::ToDuration(interval)
}

fn repeat_allowed<D: SessionDriver>(session: &Session<D>, action: &halley_config::Action) -> bool {
    // A held key must not empty the drawer.
    if *action == halley_config::Action::CloseFocusedWindow
        && session.shell.carry.selecting.is_some()
    {
        return false;
    }
    // An immediate visual handoff must not let the original held shortcut
    // repeat onto the successor while the first client is still closing.
    if *action == halley_config::Action::CloseFocusedWindow
        && session
            .windows
            .records()
            .any(|record| crate::window::closing::pending(&record.window))
    {
        return false;
    }
    if session.session_lock.active() || !super::bindings_enabled(session) {
        return false;
    }
    if session.shell.focus_cycle.is_open() {
        return matches!(action, halley_config::Action::FocusCycle(_));
    }
    !session.shell.overlays.confirmation_modal_active()
        && !session.capture.is_active()
        && !session.shell.browse.is_open()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::keybinds::ResolvedTrigger;
    use halley_config::{Action, Modifiers};
    use smithay::input::keyboard::Keysym;

    fn bind(repeat: bool) -> Held {
        Held::Bind(ResolvedBind {
            scope: halley_config::BindingScope::Field,
            modifiers: Modifiers {
                super_key: true,
                ..Modifiers::default()
            },
            trigger: ResolvedTrigger::Keysym(Keysym::Left),
            action: Action::MoveWindow(halley_config::Direction::Left),
            repeat,
        })
    }

    #[test]
    fn repeat_waits_for_delay_then_uses_configured_rate() {
        let mut tracker = Tracker::default();
        let (generation, delay) = tracker
            .start(Keycode::new(113), bind(true), 500, 20)
            .unwrap();
        assert_eq!(delay, Duration::from_millis(500));
        let modifiers = ModifiersState {
            logo: true,
            ..ModifiersState::default()
        };
        let (_, interval) = tracker
            .tick(
                generation,
                &modifiers,
                crate::input::SideModifiers {
                    left_super: true,
                    ..Default::default()
                },
                crate::input::BindingContext::field(),
            )
            .unwrap();
        assert_eq!(interval, Duration::from_millis(50));
    }

    #[test]
    fn disabled_or_non_repeating_bind_never_arms() {
        let mut tracker = Tracker::default();
        assert!(
            tracker
                .start(Keycode::new(113), bind(false), 500, 30)
                .is_none()
        );
        assert!(
            tracker
                .start(Keycode::new(113), bind(true), 500, 0)
                .is_none()
        );
    }

    #[test]
    fn release_modifier_change_and_replacement_retire_repeat() {
        let mut tracker = Tracker::default();
        let (first, _) = tracker
            .start(Keycode::new(113), bind(true), 500, 30)
            .unwrap();
        let no_modifiers = ModifiersState::default();
        assert!(
            tracker
                .tick(
                    first,
                    &no_modifiers,
                    Default::default(),
                    crate::input::BindingContext::field(),
                )
                .is_none()
        );

        let (second, _) = tracker
            .start(Keycode::new(113), bind(true), 500, 30)
            .unwrap();
        let action = |direction| Action::MoveWindow(direction);
        assert!(tracker.holds(&action(halley_config::Direction::Left)));
        assert!(!tracker.holds(&action(halley_config::Direction::Right)));
        assert!(!tracker.release(Keycode::new(114)));
        assert!(tracker.release(Keycode::new(113)));
        assert!(!tracker.holds(&action(halley_config::Direction::Left)));
        assert!(
            tracker
                .tick(
                    second,
                    &no_modifiers,
                    Default::default(),
                    crate::input::BindingContext::field(),
                )
                .is_none()
        );

        let (third, _) = tracker
            .start(Keycode::new(113), bind(true), 500, 30)
            .unwrap();
        let (fourth, _) = tracker
            .start(Keycode::new(114), bind(true), 500, 30)
            .unwrap();
        let modifiers = ModifiersState {
            logo: true,
            ..ModifiersState::default()
        };
        assert!(
            tracker
                .tick(
                    third,
                    &modifiers,
                    Default::default(),
                    crate::input::BindingContext::field(),
                )
                .is_none()
        );
        assert!(
            tracker
                .tick(
                    fourth,
                    &modifiers,
                    Default::default(),
                    crate::input::BindingContext::field(),
                )
                .is_some()
        );
    }
}
