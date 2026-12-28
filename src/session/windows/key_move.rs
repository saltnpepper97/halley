//! A window moved with the keyboard. Held down, the key makes it glide until it
//! is let go, and the view goes along once the window reaches its edge.
//!
//! `placement` makes the step of a single press. This only watches where that
//! step takes the window on screen, so that taps and glides follow one rule.

use std::time::Duration;

use halley_config::{Action, Direction, KeyMove as Config};
use halley_core::field::{Vec2, WindowId};
use smithay::output::Output;
use smithay::utils::{Logical, Rectangle};

use super::{Session, SessionDriver, placement};
use crate::window::records::WindowRecord;

/// How often a held key is checked. Its modifiers can be let go before it.
pub(crate) const CHECK: Duration = Duration::from_millis(16);
/// A frame that took longer than this counts as this long.
const LONGEST_FRAME: Duration = Duration::from_millis(50);

#[derive(Clone, Debug)]
pub(crate) struct KeyMove {
    id: WindowId,
    output: String,
    direction: Direction,
    /// Where the window was seen in the last frame.
    seen: Rectangle<i32, Logical>,
    /// The key has been down for long enough to glide.
    held: bool,
    glide: Option<Glide>,
}

/// Motion along one direction, in Field units.
#[derive(Clone, Copy, Debug)]
struct Glide {
    /// Per second.
    speed: f64,
    /// What is left of the last whole unit.
    rest: f64,
    last: Duration,
}

impl Glide {
    /// How many whole units it goes until `now`, on its way to the speed
    /// `wanted`. Going from rest to `full` speed takes `ramp`.
    fn advance(&mut self, now: Duration, wanted: f64, full: f64, ramp: Duration) -> i32 {
        let time = now
            .saturating_sub(self.last)
            .min(LONGEST_FRAME)
            .as_secs_f64();
        self.last = self.last.max(now);
        let before = self.speed;
        let change = if ramp.is_zero() {
            f64::INFINITY
        } else {
            full / ramp.as_secs_f64() * time
        };
        self.speed = if wanted > before {
            (before + change).min(wanted)
        } else {
            (before - change).max(wanted)
        };
        let way = (before + self.speed) / 2.0 * time + self.rest;
        self.rest = way.fract();
        way.trunc() as i32
    }
}

fn along(direction: Direction, x: f64, y: f64) -> f64 {
    match direction {
        Direction::Left => -x,
        Direction::Right => x,
        Direction::Up => -y,
        Direction::Down => y,
    }
}

fn towards(direction: Direction, distance: i32) -> (i32, i32) {
    match direction {
        Direction::Left => (-distance, 0),
        Direction::Right => (distance, 0),
        Direction::Up => (0, -distance),
        Direction::Down => (0, distance),
    }
}

/// How far a window reaches past the edge of the view it moves to. Negative is
/// room that is left.
fn beyond(
    direction: Direction,
    frame: Rectangle<i32, Logical>,
    view: Rectangle<i32, Logical>,
) -> i32 {
    match direction {
        Direction::Left => view.loc.x - frame.loc.x,
        Direction::Right => frame.loc.x + frame.size.w - view.loc.x - view.size.w,
        Direction::Up => view.loc.y - frame.loc.y,
        Direction::Down => frame.loc.y + frame.size.h - view.loc.y - view.size.h,
    }
}

/// How far the view goes along with a window that just moved `moved`. It never
/// jumps to a window that was already past its edge.
fn follow(moved: i32, beyond: i32) -> i32 {
    moved.min(beyond).max(0)
}

fn config<D: SessionDriver>(session: &Session<D>) -> Config {
    session.settings.field.key_move
}

/// Where a window is drawn, without its frame.
fn drawn<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    now: Duration,
) -> Option<Rectangle<i32, Logical>> {
    let resting = session.wayland.space.element_geometry(&record.window)?;
    Some(
        session
            .window_animations
            .movement_visual(&record.surface, now, resting)
            .unwrap_or(resting),
    )
}

fn framed<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    rect: Rectangle<i32, Logical>,
) -> Rectangle<i32, Logical> {
    let (left, right, top, bottom) = crate::titlebar::frame_extents(
        &record.window,
        &session.settings.decorations,
        &session.settings.font,
    );
    Rectangle::new(
        (rect.loc.x - left, rect.loc.y - top).into(),
        (rect.size.w + left + right, rect.size.h + top + bottom).into(),
    )
}

/// Move a window one step for a press of its key.
pub(super) fn step<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    direction: Direction,
    make: impl FnOnce(&mut Session<D>) -> bool,
) -> bool {
    let now = crate::frame_clock::monotonic_now();
    let before = session.windows.record(id).and_then(|record| {
        let seen = drawn(session, record, now)?;
        Some((record.output.clone(), seen))
    });
    if !make(session) {
        return false;
    }
    session.key_move =
        before
            .filter(|_| placement::moves_freely(session, id))
            .map(|(output, seen)| KeyMove {
                id,
                output,
                direction,
                seen,
                held: false,
                glide: None,
            });
    true
}

/// How long the key has to be down before the window glides, if it will.
pub(crate) fn delay<D: SessionDriver>(session: &Session<D>, action: &Action) -> Option<Duration> {
    let config = config(session);
    let Action::MoveWindow(direction) = action else {
        return None;
    };
    (config.glide
        && session
            .key_move
            .as_ref()
            .is_some_and(|moving| moving.direction == *direction))
    .then(|| Duration::from_millis(u64::from(config.delay_ms)))
}

/// The key is still down after that delay. Returns whether the window glides.
pub(crate) fn hold<D: SessionDriver>(session: &mut Session<D>, action: &Action) -> bool {
    if delay(session, action).is_none() {
        return false;
    }
    let Some(moving) = session.key_move.as_mut() else {
        return false;
    };
    if !moving.held {
        moving.held = true;
        session.request_redraw();
    }
    true
}

/// Bring the moving window and the view up to date for a frame of a monitor.
/// Returns whether they go on.
pub(crate) fn tick<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    now: Duration,
) -> bool {
    let name = output.name();
    let Some(mut moving) = session.key_move.take_if(|moving| moving.output == name) else {
        return false;
    };
    let Some(record) = session
        .windows
        .record(moving.id)
        .filter(|record| record.output == name)
        .cloned()
        .filter(|_| placement::moves_freely(session, moving.id))
    else {
        return false;
    };
    let pressed = session
        .key_repeat
        .holds(&Action::MoveWindow(moving.direction));
    if moving.held && moving.glide.is_none() && pressed {
        moving.glide = start(session, &record, moving.direction, now);
    }
    if let Some(mut glide) = moving.glide {
        let config = config(session);
        let scale = session
            .cameras
            .camera_of(&name, &record.window)
            .map_or(1.0, |camera| crate::presentation::camera::scale(&camera));
        let full = f64::from(config.speed / scale.max(0.05));
        let way = glide.advance(
            now,
            if pressed { full } else { 0.0 },
            full,
            Duration::from_millis(u64::from(config.ramp_ms)),
        );
        let way = way.min(room(session, &record, output, moving.direction, now));
        if way > 0 {
            placement::shift(session, moving.id, towards(moving.direction, way));
            // It may have left the mouse behind, or come under it.
            let time = session.start_time.elapsed().as_millis() as u32;
            super::pointer::update_client_state(session, time);
        }
        moving.held = pressed;
        moving.glide = (pressed || glide.speed > 0.0).then_some(glide);
    }
    if let Some(seen) = drawn(session, &record, now) {
        go_along(session, &record, output, &moving, seen);
        moving.seen = seen;
    }
    let moves = moving.glide.is_some() || session.window_animations.is_moving(&record.surface, now);
    // Kept while the key is down, because it may still start to glide.
    if moves || pressed {
        session.key_move = Some(moving);
    }
    moves
}

/// Take over from the step of the first press, at the speed it has.
fn start<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    direction: Direction,
    now: Duration,
) -> Option<Glide> {
    let seen = drawn(session, record, now)?;
    let speed = session
        .window_animations
        .movement_velocity(&record.surface, now)
        .map_or(0.0, |(x, y)| along(direction, x, y).max(0.0));
    super::resizing::let_go(session, &record.surface);
    session.window_animations.cancel_move(&record.surface);
    placement::put_at(session, &record.window, seen);
    Some(Glide {
        speed,
        rest: 0.0,
        last: now,
    })
}

/// How far a gliding window may go. Where the view cannot come along, it stops
/// at the edge instead of getting lost.
fn room<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
    direction: Direction,
    now: Duration,
) -> i32 {
    if follows(session, record) || !config(session).follow {
        return i32::MAX;
    }
    let (Some(seen), Some(view)) = (drawn(session, record, now), view(session, record, output))
    else {
        return 0;
    };
    (-beyond(direction, framed(session, record, seen), view)).max(0)
}

fn follows<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> bool {
    config(session).follow
        && !crate::wayland::window_pinned(&record.window)
        && session.cameras.is_pannable(&record.output)
}

fn view<D: SessionDriver>(
    session: &Session<D>,
    record: &WindowRecord,
    output: &Output,
) -> Option<Rectangle<i32, Logical>> {
    let view = session.cameras.view_of(&output.name(), &record.window)?;
    let geometry = session.wayland.space.output_geometry(output)?;
    Some(crate::presentation::camera::world_viewport(view, geometry))
}

/// Let the view go along with a window that moves past its edge.
fn go_along<D: SessionDriver>(
    session: &mut Session<D>,
    record: &WindowRecord,
    output: &Output,
    moving: &KeyMove,
    seen: Rectangle<i32, Logical>,
) {
    let Some(view) = view(session, record, output).filter(|_| follows(session, record)) else {
        return;
    };
    // One the user panned away from is not brought back into view.
    if !framed(session, record, moving.seen).overlaps(view) {
        return;
    }
    let moved = seen.loc - moving.seen.loc;
    let moved = along(moving.direction, f64::from(moved.x), f64::from(moved.y)) as i32;
    let beyond = beyond(moving.direction, framed(session, record, seen), view);
    let (x, y) = towards(moving.direction, follow(moved, beyond));
    if (x, y) != (0, 0)
        && let Some(camera) = session.cameras.get_mut_for_pan(&record.output)
    {
        camera.shift(Vec2 {
            x: x as f32,
            y: y as f32,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAMP: Duration = Duration::from_millis(100);

    fn glide(frames: u32, wanted: f64) -> (Glide, i32) {
        let mut glide = Glide {
            speed: 0.0,
            rest: 0.0,
            last: Duration::ZERO,
        };
        let way = (1..=frames)
            .map(|frame| {
                glide.advance(
                    Duration::from_secs(1) * frame / frames,
                    wanted,
                    1000.0,
                    RAMP,
                )
            })
            .sum();
        (glide, way)
    }

    #[test]
    fn a_glide_goes_as_far_at_every_refresh_rate() {
        for frames in [60, 144, 240] {
            let (glide, way) = glide(frames, 1000.0);
            assert_eq!(glide.speed, 1000.0);
            // Half as far while it gets up to speed.
            assert!((949..=951).contains(&way), "{frames}: {way}");
        }
    }

    #[test]
    fn a_glide_slows_down_to_a_stop() {
        let (mut glide, _) = glide(60, 1000.0);
        let mut way = 0;
        for frame in 1..=10 {
            let now = Duration::from_secs(1) + Duration::from_millis(10) * frame;
            way += glide.advance(now, 0.0, 1000.0, RAMP);
        }
        assert!(glide.speed < 1e-6, "{glide:?}");
        assert!((49..=51).contains(&way), "{way}");
        let at_once = glide.advance(Duration::from_secs(2), 1000.0, 1000.0, Duration::ZERO);
        assert_eq!((glide.speed, at_once), (1000.0, 25));
    }

    #[test]
    fn the_view_goes_along_only_past_its_edge_and_never_jumps() {
        let view = Rectangle::new((100, 0).into(), (1000, 800).into());
        let window = |x, y| Rectangle::new((x, y).into(), (300, 200).into());
        assert_eq!(beyond(Direction::Right, window(810, 50), view), 10);
        assert_eq!(beyond(Direction::Left, window(90, 50), view), 10);
        assert_eq!(beyond(Direction::Up, window(200, -10), view), 10);
        assert_eq!(beyond(Direction::Down, window(200, 580), view), -20);
        assert_eq!(follow(30, -20), 0, "still inside");
        assert_eq!(follow(30, 10), 10);
        assert_eq!(follow(30, 500), 30, "already half outside");
        assert_eq!(follow(-5, 500), 0, "swinging back");
    }
}
