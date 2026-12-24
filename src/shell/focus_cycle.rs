use std::time::Duration;

use halley_config::{AnimationMotion, FocusCycleDirection};
use halley_core::field::WindowId;

use crate::animation::MotionTimeline;

pub const VISIBLE_RADIUS: i32 = 2;

/// How long each part of the rail's motion takes; zero skips it.
#[derive(Clone, Copy, Debug)]
pub struct Timing {
    open: MotionTimeline,
    step: MotionTimeline,
    close: MotionTimeline,
}

impl Default for Timing {
    fn default() -> Self {
        let immediate = MotionTimeline::new(AnimationMotion::IMMEDIATE, Duration::ZERO);
        Self {
            open: immediate,
            step: immediate,
            close: immediate,
        }
    }
}

impl Timing {
    pub fn new(animations: &halley_config::Animations) -> Self {
        let config = animations.alt_tab;
        if !animations.enabled || !config.enabled {
            return Self::default();
        }
        let from_zero = |motion| MotionTimeline::new(motion, Duration::ZERO);
        Self {
            open: from_zero(config.open),
            step: from_zero(config.step),
            close: from_zero(config.close),
        }
    }
}

fn progress(elapsed: Duration, motion: MotionTimeline) -> f32 {
    motion.value_at(elapsed).clamp(0.0, 1.0) as f32
}

#[derive(Clone, Debug)]
pub struct Session {
    pub candidates: Vec<WindowId>,
    /// The only monitor it covers, or every one.
    pub output: Option<String>,
    pub preview_index: usize,
    pub opened_at: Duration,
    pub step_from_visual_index: f32,
    pub step_to_visual_index: f32,
    pub step_started_at: Duration,
    pub closing_started_at: Option<Duration>,
    pub origin_focus: Option<WindowId>,
    pub timing: Timing,
}

impl Session {
    pub fn preview(&self) -> Option<WindowId> {
        self.candidates.get(self.preview_index).copied()
    }

    /// Whether the rail shows on a monitor.
    pub fn covers(&self, output: &str) -> bool {
        self.output.as_deref().is_none_or(|only| only == output)
    }

    pub fn visible_slots(&self, radius: i32) -> Vec<(i32, WindowId)> {
        let len = self.candidates.len() as i32;
        if len == 0 {
            return Vec::new();
        }
        let visible_count = len.min(radius * 2 + 1).max(1);
        let left_count = (visible_count - 1) / 2;
        let right_count = visible_count - 1 - left_count;
        (-left_count..=right_count)
            .map(|offset| {
                let index = (self.preview_index as i32 + offset).rem_euclid(len) as usize;
                (offset, self.candidates[index])
            })
            .collect()
    }

    pub fn open_progress(&self, now: Duration) -> f32 {
        progress(now.saturating_sub(self.opened_at), self.timing.open)
    }

    pub fn close_progress(&self, now: Duration) -> f32 {
        self.closing_started_at
            .map(|started| progress(now.saturating_sub(started), self.timing.close))
            .unwrap_or(0.0)
    }

    /// Where on the rail the middle of the monitor is. It counts on past the last
    /// window and below the first, so that a step never has to jump.
    fn visual_index(&self, now: Duration) -> f32 {
        let elapsed = now.saturating_sub(self.step_started_at);
        if self.timing.step.is_finished_at(elapsed) {
            return self.step_to_visual_index;
        }
        // It may go past the window and back.
        let t = self.timing.step.value_at(elapsed) as f32;
        self.step_from_visual_index + (self.step_to_visual_index - self.step_from_visual_index) * t
    }

    /// How many windows from the middle one is shown, and how strongly, from 0
    /// to 1. One that goes round from an end to the other fades out and in, so
    /// that nobody sees it jump.
    pub fn place(&self, candidate_index: usize, now: Duration) -> Option<(f32, f32)> {
        let ahead = candidate_index as f32 - self.visual_index(now);
        let count = self.candidates.len();
        if count <= 2 {
            // Two windows only trade places.
            return Some((ahead, 1.0));
        }
        let shown = (count as i32).min(VISIBLE_RADIUS * 2 + 1);
        let left = ((shown - 1) / 2) as f32;
        let right = (shown - 1) as f32 - left;
        let round = count as f32;
        let first = -left - (round - left - right) / 2.0;
        let offset = (ahead - first).rem_euclid(round) + first;
        let beyond = (-left - offset).max(offset - right).max(0.0);
        let strength = 1.0 - 2.0 * beyond;
        (strength > 0.0).then_some((offset, strength))
    }

    fn step(&mut self, direction: FocusCycleDirection, now: Duration) {
        let len = self.candidates.len();
        let (to, by) = match direction {
            FocusCycleDirection::Forward => ((self.preview_index + 1) % len, 1.0),
            FocusCycleDirection::Backward => ((self.preview_index + len - 1) % len, -1.0),
        };
        // A step may come before the last one is over.
        self.step_from_visual_index = self.visual_index(now);
        self.step_to_visual_index = if len == 2 {
            to as f32
        } else {
            self.step_to_visual_index + by
        };
        self.preview_index = to;
        self.step_started_at = now;
    }

    /// Stand still at the window that is selected.
    fn rest(&mut self) {
        self.step_from_visual_index = self.preview_index as f32;
        self.step_to_visual_index = self.preview_index as f32;
    }
}

#[derive(Default)]
pub struct FocusCycleState {
    session: Option<Session>,
}

impl FocusCycleState {
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub fn is_open(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.closing_started_at.is_none())
    }

    pub fn is_active(&self) -> bool {
        self.session.is_some()
    }

    /// Whether the rail is on show on a monitor, also while it closes.
    pub fn visible(&self, output: &str) -> bool {
        self.session
            .as_ref()
            .is_some_and(|session| session.covers(output))
    }

    pub fn accepts_live_previews(&self) -> bool {
        self.is_open()
    }

    pub fn contains_preview(&self, id: WindowId) -> bool {
        self.session.as_ref().is_some_and(|session| {
            session
                .visible_slots(VISIBLE_RADIUS)
                .iter()
                .any(|(_, preview)| *preview == id)
        })
    }

    pub fn start_or_step(
        &mut self,
        windows: &crate::window::records::WindowRecords,
        direction: FocusCycleDirection,
        output: Option<String>,
        timing: Timing,
        now: Duration,
    ) -> bool {
        if self.session.is_none() {
            let candidates = halley_core::focus::focus_cycle_candidates(
                windows.field(),
                windows.last_focus_ms(),
                windows.focused(),
                |id| is_candidate(windows, id, output.as_deref()),
            );
            // Without a focused window among them, the last one used comes first.
            let on_first = candidates.first().copied() == windows.focused();
            if candidates.len() < if on_first { 2 } else { 1 } {
                return false;
            }
            self.session = Some(Session {
                candidates,
                output,
                preview_index: 0,
                opened_at: now,
                step_from_visual_index: 0.0,
                step_to_visual_index: 0.0,
                step_started_at: now,
                closing_started_at: None,
                origin_focus: windows.focused(),
                timing,
            });
            if !on_first {
                return true;
            }
        }
        self.refresh(windows);
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        if session.closing_started_at.is_some() || session.candidates.len() < 2 {
            return false;
        }
        session.step(direction, now);
        true
    }

    pub fn cancel(&mut self, now: Duration) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        if session.closing_started_at.is_some() {
            return false;
        }
        session.closing_started_at = Some(now);
        true
    }

    pub fn commit(&mut self, now: Duration) -> Option<WindowId> {
        let session = self.session.as_mut()?;
        if session.closing_started_at.is_some() {
            return None;
        }
        session.closing_started_at = Some(now);
        session.preview().or(session.origin_focus)
    }

    pub fn tick(&mut self, now: Duration) -> bool {
        let Some(session) = self.session.as_ref() else {
            return false;
        };
        if session
            .closing_started_at
            .is_some_and(|started| now.saturating_sub(started) >= session.timing.close.duration())
        {
            self.session = None;
            return false;
        }
        now.saturating_sub(session.opened_at) < session.timing.open.duration()
            || session.closing_started_at.is_some()
            || now.saturating_sub(session.step_started_at) < session.timing.step.duration()
    }

    fn refresh(&mut self, windows: &crate::window::records::WindowRecords) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let preview = session.preview();
        let before = session.candidates.len();
        let output = session.output.as_deref();
        session
            .candidates
            .retain(|id| is_candidate(windows, *id, output));
        if session.candidates.is_empty() {
            self.session = None;
            return;
        }
        session.preview_index = preview
            .and_then(|id| {
                session
                    .candidates
                    .iter()
                    .position(|candidate| *candidate == id)
            })
            .unwrap_or_else(|| session.preview_index.min(session.candidates.len() - 1));
        if session.candidates.len() != before {
            session.rest();
        }
    }
}

fn is_candidate(
    windows: &crate::window::records::WindowRecords,
    id: WindowId,
    output: Option<&str>,
) -> bool {
    windows
        .record(id)
        .filter(|record| output.is_none_or(|output| record.output == output))
        .filter(|record| record.shown() && !crate::window::closing::pending(&record.window))
        .is_some_and(|_| halley_core::focus::is_focus_cycle_candidate(windows.field(), id))
}

pub fn start_or_step<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    direction: FocusCycleDirection,
) -> bool {
    let output = if session.settings.alt_tab.all_monitors {
        None
    } else {
        crate::wayland::focus::selected_output(&session.wayland).map(|output| output.name())
    };
    let changed = session.shell.focus_cycle.start_or_step(
        &session.windows,
        direction,
        output,
        Timing::new(&session.settings.animations),
        crate::frame_clock::monotonic_now(),
    );
    if changed {
        session.request_redraw();
    }
    changed
}

pub fn send_preview_frames(
    state: &FocusCycleState,
    windows: &crate::window::records::WindowRecords,
    output: &smithay::output::Output,
    elapsed: Duration,
    sequence: u32,
) {
    let Some(session) = state.session() else {
        return;
    };
    for (_, id) in session.visible_slots(VISIBLE_RADIUS) {
        let Some(record) = windows
            .record(id)
            .filter(|record| record.shown() && record.output == output.name())
        else {
            continue;
        };
        record.window.send_frame(
            output,
            elapsed,
            crate::wayland::frame_callbacks::FALLBACK_THROTTLE,
            |surface, states| {
                crate::wayland::frame_callbacks::callback_output(
                    surface, states, output, sequence, false,
                )
            },
        );
    }
}

pub fn cancel<D: crate::session::SessionDriver>(session: &mut crate::session::Session<D>) -> bool {
    let changed = session
        .shell
        .focus_cycle
        .cancel(crate::frame_clock::monotonic_now());
    if changed {
        session.request_redraw();
    }
    changed
}

pub fn commit<D: crate::session::SessionDriver>(
    session: &mut crate::session::Session<D>,
    serial: smithay::utils::Serial,
) -> bool {
    let Some(target) = session
        .shell
        .focus_cycle
        .commit(crate::frame_clock::monotonic_now())
    else {
        return false;
    };
    // The shared focus path commits keyboard/X focus before releasing the old
    // pointer constraint, then centers the pointer on the selected output.
    let _ = crate::session::reveal::focus_cycle_window(session, target, serial);
    session.request_redraw();
    true
}

#[cfg(test)]
mod tests {
    use super::{FocusCycleDirection, FocusCycleState, Session, Timing};
    use halley_core::field::WindowId;
    use std::time::Duration;

    #[test]
    fn visible_slots_do_not_duplicate_small_candidate_sets() {
        let session = Session {
            candidates: vec![WindowId::new(1), WindowId::new(2)],
            output: None,
            preview_index: 1,
            opened_at: Duration::ZERO,
            step_from_visual_index: 1.0,
            step_to_visual_index: 1.0,
            step_started_at: Duration::ZERO,
            closing_started_at: None,
            origin_focus: Some(WindowId::new(1)),
            timing: Timing::default(),
        };
        let slots = session.visible_slots(2);
        assert_eq!(slots.len(), 2);
        assert!(slots.iter().any(|(_, id)| *id == WindowId::new(1)));
        assert!(slots.iter().any(|(_, id)| *id == WindowId::new(2)));
    }

    #[test]
    fn all_visible_cards_are_live_preview_members() {
        let state = FocusCycleState {
            session: Some(Session {
                candidates: (1..=7).map(WindowId::new).collect(),
                output: None,
                preview_index: 3,
                opened_at: Duration::ZERO,
                step_from_visual_index: 3.0,
                step_to_visual_index: 3.0,
                step_started_at: Duration::ZERO,
                closing_started_at: None,
                origin_focus: Some(WindowId::new(1)),
                timing: Timing::default(),
            }),
        };

        assert!(state.contains_preview(WindowId::new(4)));
        assert!(state.contains_preview(WindowId::new(2)));
        assert!(state.contains_preview(WindowId::new(6)));
        assert!(!state.contains_preview(WindowId::new(1)));
        assert!(!state.contains_preview(WindowId::new(7)));
    }

    #[test]
    fn turning_animations_off_opens_steps_and_closes_at_once() {
        let mut animations = halley_config::Animations::default();
        let session = |timing| Session {
            candidates: vec![WindowId::new(1), WindowId::new(2)],
            output: None,
            preview_index: 1,
            opened_at: Duration::ZERO,
            step_from_visual_index: 0.0,
            step_to_visual_index: 1.0,
            step_started_at: Duration::ZERO,
            closing_started_at: Some(Duration::ZERO),
            origin_focus: None,
            timing,
        };
        assert_eq!(
            session(Timing::new(&animations)).open_progress(Duration::ZERO),
            0.0
        );

        animations.enabled = false;
        let session = session(Timing::new(&animations));
        assert_eq!(session.open_progress(Duration::ZERO), 1.0);
        assert_eq!(session.visual_index(Duration::ZERO), 1.0);
        assert_eq!(session.close_progress(Duration::ZERO), 1.0);
    }

    /// Steps on, sometimes before the last step is over, and checks that no card
    /// is ever seen to jump.
    #[test]
    fn cards_never_jump_from_one_side_to_the_other() {
        let animations = halley_config::Animations::default();
        for count in 2..=8_u64 {
            for direction in [FocusCycleDirection::Forward, FocusCycleDirection::Backward] {
                let mut session = Session {
                    candidates: (1..=count).map(WindowId::new).collect(),
                    output: None,
                    preview_index: 0,
                    opened_at: Duration::ZERO,
                    step_from_visual_index: 0.0,
                    step_to_visual_index: 0.0,
                    step_started_at: Duration::ZERO,
                    closing_started_at: None,
                    origin_focus: None,
                    timing: Timing::new(&animations),
                };
                let places = |session: &Session, now| {
                    (0..session.candidates.len())
                        .map(|index| session.place(index, now))
                        .collect::<Vec<_>>()
                };
                let mut before = places(&session, Duration::ZERO);
                for ms in 1..6000 {
                    let now = Duration::from_millis(ms);
                    if ms < 4000 && ms % if ms < 2000 { 400 } else { 70 } == 0 {
                        session.step(direction, now);
                    }
                    let after = places(&session, now);
                    for (then, now) in before.iter().zip(&after) {
                        let (Some((from, was)), Some((to, is))) = (then, now) else {
                            // It comes and goes unseen.
                            let strength = then.or(*now).map_or(0.0, |(_, strength)| strength);
                            assert!(strength < 0.25, "{count} windows, {ms} ms: {strength}");
                            continue;
                        };
                        assert!((was - is).abs() < 0.25, "{count} windows, {ms} ms");
                        assert!(
                            (from - to).abs() < 0.15 || was.max(*is) < 0.25,
                            "{count} windows, {ms} ms: {from} to {to}"
                        );
                    }
                    before = after;
                }
                // The selected one ends in the middle, and as many as fit show.
                let (offset, strength) = before[session.preview_index].unwrap();
                assert_eq!((offset, strength), (0.0, 1.0));
                let shown = before
                    .iter()
                    .flatten()
                    .filter(|(_, strength)| *strength == 1.0);
                assert_eq!(shown.count(), session.visible_slots(2).len());
            }
        }
    }
}
