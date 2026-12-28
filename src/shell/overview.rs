//! The overview: the desktop shrinks into a frame, and a shell puts its cards
//! around it. Only there while a shell asks for it.
//!
//! The frame is a transform of the finished picture. Windows, cameras and clients
//! know nothing of it.

use std::collections::HashMap;
use std::sync::mpsc::SyncSender;
use std::time::Duration;

use halley_config::AnimationMotion;
use halley_ipc::{Margins, OverviewRoom, OverviewState as Phase};
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

use crate::animation::MotionTimeline;

/// A shell that wants the frame. Dropping `_hold` ends its connection.
struct Asker {
    client: u64,
    room: OverviewRoom,
    _hold: SyncSender<halley_ipc::Response>,
}

/// How the desktop of a monitor is drawn: shrunk to `scale`, with its top left corner
/// at `at`, in logical pixels of the monitor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shrunk {
    pub at: Point<f64, Physical>,
    pub scale: f64,
    /// How far along the way it is, from all of the monitor to the frame.
    pub progress: f64,
}

impl Shrunk {
    pub(crate) fn rect(&self, rect: Rectangle<i32, Physical>) -> Rectangle<i32, Physical> {
        let place = |start: f64, value: i32| (start + f64::from(value) * self.scale).round() as i32;
        let (x, y) = (place(self.at.x, rect.loc.x), place(self.at.y, rect.loc.y));
        let right = place(self.at.x, rect.loc.x + rect.size.w);
        let bottom = place(self.at.y, rect.loc.y + rect.size.h);
        Rectangle::new((x, y).into(), (right - x, bottom - y).into())
    }

    /// The place on the desktop that shows at `point` of the monitor.
    pub(crate) fn on_desktop(&self, point: Point<f64, Logical>) -> Point<f64, Logical> {
        Point::from((
            (point.x - self.at.x) / self.scale,
            (point.y - self.at.y) / self.scale,
        ))
    }
}

struct Frame {
    x: MotionTimeline,
    y: MotionTimeline,
    scale: MotionTimeline,
    target: Rectangle<i32, Logical>,
    motion: AnimationMotion,
    open: bool,
    /// Whether the last frame drawn had it at rest. Frames are drawn ahead of time, so the
    /// clock alone would say so too late for anyone to be told.
    settled: bool,
    /// The scale it has when open, which says how far along it is.
    open_scale: f64,
}

impl Frame {
    fn finished(&self, now: Duration) -> bool {
        [self.x, self.y, self.scale]
            .iter()
            .all(|timeline| timeline.is_finished_at(now))
    }

    fn duration(&self) -> Duration {
        self.x
            .duration()
            .max(self.y.duration())
            .max(self.scale.duration())
    }
}

#[derive(Default)]
pub(crate) struct OverviewState {
    askers: Vec<Asker>,
    /// The monitors that shrink while it is open, or `None` for all of them.
    open_on: Option<Vec<String>>,
    open: bool,
    frames: HashMap<String, Frame>,
}

impl OverviewState {
    pub(crate) fn ask(
        &mut self,
        client: u64,
        room: OverviewRoom,
        hold: SyncSender<halley_ipc::Response>,
    ) {
        self.askers.push(Asker {
            client,
            room,
            _hold: hold,
        });
    }

    /// A connection ended.
    pub(crate) fn forget(&mut self, client: u64) {
        self.askers.retain(|asker| asker.client != client);
    }

    /// Whether a shell wants the frame.
    pub(crate) fn wanted(&self) -> bool {
        !self.askers.is_empty()
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn open(&mut self, on: Option<Vec<String>>) {
        self.open = true;
        self.open_on = on;
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    /// Whether a monitor is, or should be, in a frame.
    pub(crate) fn open_on(&self, output: &str) -> bool {
        self.open
            && self
                .open_on
                .as_ref()
                .is_none_or(|names| names.iter().any(|name| name == output))
    }

    /// Whether the desktop of a monitor is anywhere but in its usual place.
    pub(crate) fn covers(&self, output: &str) -> bool {
        self.frames.contains_key(output)
    }

    fn margins(&self, output: &str) -> Margins {
        self.askers.last().map_or_else(Margins::default, |asker| {
            asker
                .room
                .outputs
                .iter()
                .find(|(name, _)| name == output)
                .map_or(asker.room.margins, |(_, margins)| *margins)
        })
    }

    /// Set the desktop of a monitor off to where it should be, unless it is there or on
    /// its way already.
    pub(crate) fn steer(
        &mut self,
        output: &str,
        screen: Size<i32, Logical>,
        min_scale: f64,
        motion: AnimationMotion,
        now: Duration,
    ) {
        let open = self.open_on(output);
        let target = if open {
            place(screen, self.margins(output), min_scale)
        } else {
            Rectangle::from_size(screen)
        };
        let before = self.frames.get(output);
        if before.map_or(!open, |frame| frame.target == target && frame.open == open) {
            return;
        }
        let end = f64::from(target.size.w) / f64::from(screen.w.max(1));
        let start = |timeline: Option<MotionTimeline>, rest: f64| {
            timeline.map_or((rest, 0.0), |timeline| {
                (timeline.value_at(now), timeline.velocity_at(now))
            })
        };
        let (x, x_speed) = start(before.map(|frame| frame.x), 0.0);
        let (y, y_speed) = start(before.map(|frame| frame.y), 0.0);
        let (scale, scale_speed) = start(before.map(|frame| frame.scale), 1.0);
        let open_scale = if open {
            end
        } else {
            before.map_or(end, |frame| frame.open_scale)
        };
        let to = |start, end, speed| MotionTimeline::between(motion, now, start, end, speed);
        self.frames.insert(
            output.to_string(),
            Frame {
                x: to(x, f64::from(target.loc.x), x_speed),
                y: to(y, f64::from(target.loc.y), y_speed),
                scale: to(scale, end, scale_speed),
                target,
                motion,
                open,
                settled: false,
                open_scale,
            },
        );
    }

    /// Whether a monitor needs another frame, and whether its desktop is back in its
    /// usual place just now.
    pub(crate) fn tick(&mut self, output: &str, now: Duration) -> (bool, bool) {
        let Some(frame) = self.frames.get_mut(output) else {
            return (false, false);
        };
        let finished = frame.finished(now);
        frame.settled = finished;
        let back = finished && !frame.open;
        if back {
            self.frames.remove(output);
        }
        (!finished || back, back)
    }

    pub(crate) fn shrunk(&self, output: &str, now: Duration) -> Option<Shrunk> {
        let frame = self.frames.get(output)?;
        let scale = frame.scale.value_at(now).clamp(0.01, 1.0);
        let way = 1.0 - frame.open_scale;
        Some(Shrunk {
            at: (frame.x.value_at(now), frame.y.value_at(now)).into(),
            scale,
            progress: if way > f64::EPSILON {
                ((1.0 - scale) / way).clamp(0.0, 1.0)
            } else {
                1.0
            },
        })
    }

    pub(crate) fn info(
        &self,
        output: String,
        screen: Size<i32, Logical>,
    ) -> halley_ipc::OverviewInfo {
        let frame = self.frames.get(&output);
        let target = frame.map_or(Rectangle::from_size(screen), |frame| frame.target);
        halley_ipc::OverviewInfo {
            output,
            state: frame.map_or(Phase::Closed, |frame| match (frame.open, frame.settled) {
                (true, true) => Phase::Open,
                (true, false) => Phase::Opening,
                (false, _) => Phase::Closing,
            }),
            frame: halley_ipc::ScreenRect {
                x: target.loc.x,
                y: target.loc.y,
                width: target.size.w,
                height: target.size.h,
            },
            duration_ms: frame.map_or(0, |frame| frame.duration().as_millis() as u32),
            curve: frame
                .and_then(|frame| frame.motion.control_points())
                .map(|curve| [curve.0, curve.1, curve.2, curve.3]),
        }
    }
}

/// The desktop in its own proportions, in the middle of what the margins leave.
fn place(screen: Size<i32, Logical>, margins: Margins, min_scale: f64) -> Rectangle<i32, Logical> {
    let (width, height) = (f64::from(screen.w.max(1)), f64::from(screen.h.max(1)));
    let [top, right, bottom, left] =
        [margins.top, margins.right, margins.bottom, margins.left].map(f64::from);
    let scale = ((width - left - right) / width)
        .min((height - top - bottom) / height)
        .clamp(min_scale.min(1.0), 1.0);
    let size = (width * scale, height * scale);
    // Margins that leave too little still keep all of it on the monitor.
    let along = |before: f64, after: f64, all: f64, size: f64| {
        ((before + (all - after)) / 2.0 - size / 2.0).clamp(0.0, all - size)
    };
    Rectangle::new(
        (
            along(left, right, width, size.0).round() as i32,
            along(top, bottom, height, size.1).round() as i32,
        )
            .into(),
        (size.0.round() as i32, size.1.round() as i32).into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_config::AnimationCurve;

    fn screen() -> Size<i32, Logical> {
        (2560, 1440).into()
    }
    const MOTION: AnimationMotion = AnimationMotion::easing(300, AnimationCurve::EaseOutCubic);

    fn margins(top: u32, right: u32, bottom: u32, left: u32) -> Margins {
        Margins {
            top,
            right,
            bottom,
            left,
        }
    }

    fn asked(state: &mut OverviewState, client: u64, margins: Margins) {
        let room = OverviewRoom {
            margins,
            outputs: Vec::new(),
        };
        state.ask(client, room, std::sync::mpsc::sync_channel(1).0);
    }

    fn steer(state: &mut OverviewState, ms: u64) {
        state.steer("DP-1", screen(), 0.3, MOTION, Duration::from_millis(ms));
    }

    #[test]
    fn the_frame_keeps_its_proportions_in_the_middle_of_the_free_room() {
        let frame = place(screen(), margins(96, 408, 96, 408), 0.3);
        assert_eq!(frame, Rectangle::new((408, 230).into(), (1744, 981).into()));
        let uneven = place(screen(), margins(0, 0, 0, 1280), 0.3);
        assert_eq!(
            uneven,
            Rectangle::new((1280, 360).into(), (1280, 720).into())
        );
    }

    #[test]
    fn margins_that_leave_nothing_still_leave_a_desktop_on_the_monitor() {
        let frame = place(screen(), margins(9000, 9000, 0, 0), 0.5);
        assert_eq!(frame.size, (1280, 720).into());
        assert!(Rectangle::from_size(screen()).contains_rect(frame));
    }

    #[test]
    fn it_opens_turns_back_midway_without_a_jump_and_is_gone_at_the_end() {
        let mut state = OverviewState::default();
        asked(&mut state, 1, margins(96, 408, 96, 408));
        steer(&mut state, 0);
        assert!(!state.covers("DP-1"), "closed and staying so");

        state.open(None);
        steer(&mut state, 0);
        let halfway = Duration::from_millis(100);
        let shrunk = state.shrunk("DP-1", halfway).unwrap();
        assert!(shrunk.scale < 1.0 && shrunk.progress < 1.0);
        assert_eq!(state.info("DP-1".into(), screen()).state, Phase::Opening);

        steer(&mut state, 100);
        assert_eq!(state.tick("DP-1", halfway), (true, false));
        let end = Duration::from_millis(300);
        let mut rested = state.shrunk("DP-1", end).unwrap();
        rested.at = (rested.at.x.round(), rested.at.y.round()).into();
        assert_eq!(rested.at, (408.0, 230.0).into(), "it kept to its first way");

        state.close();
        steer(&mut state, 100);
        assert!((state.shrunk("DP-1", halfway).unwrap().scale - shrunk.scale).abs() < 1e-9);
        let info = state.info("DP-1".into(), screen());
        assert_eq!((info.state, info.frame.width), (Phase::Closing, 2560));
        assert_eq!(state.tick("DP-1", halfway), (true, false));
        assert_eq!(state.tick("DP-1", Duration::from_millis(500)), (true, true));
        assert_eq!(
            state.tick("DP-1", Duration::from_millis(501)),
            (false, false)
        );
    }

    #[test]
    fn the_newest_shell_counts_and_the_old_one_may_leave_after_it() {
        let mut state = OverviewState::default();
        asked(&mut state, 1, margins(1, 1, 1, 1));
        asked(&mut state, 2, margins(2, 2, 2, 2));
        assert_eq!(state.margins("DP-1"), margins(2, 2, 2, 2));
        state.forget(1);
        assert!(state.wanted());
        state.forget(2);
        assert!(!state.wanted());
    }

    #[test]
    fn a_place_in_the_frame_leads_back_to_the_desktop() {
        let shrunk = Shrunk {
            at: (400.0, 200.0).into(),
            scale: 0.5,
            progress: 1.0,
        };
        let shown = shrunk.rect(Rectangle::new((100, 100).into(), (200, 50).into()));
        assert_eq!(shown, Rectangle::new((450, 250).into(), (100, 25).into()));
        assert_eq!(
            shrunk.on_desktop((450.0, 250.0).into()),
            (100.0, 100.0).into()
        );
    }
}
