//! Decides when windows decay, which ones, and when they come back.
//!
//! The wait starts with the first key typed into a window after the mouse was
//! last used. Once it is over and a few keys were typed, the windows not in use
//! become icon cards on the monitor being worked on. Using the mouse or doing
//! anything else with the desktop brings them back.
//!
//! How that looks is in `animation::decay`; this only asks for it.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::Duration;

use halley_core::field::Vec2;
use halley_core::workspace::WorkspaceNumber;
use smithay::desktop::Window;
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Physical, Point, Rectangle};
use smithay::wayland::seat::WaylandFocus;

use super::{Session, SessionDriver};
use crate::animation::{DecayReturn, DecayTarget};
use crate::presentation::window::{WindowVisualContext, WindowVisualState, window_visual_state};

/// Pointer travel, in logical pixels, that counts as using the mouse. Less is
/// a bumped desk or a restless sensor.
const POINTER_TRAVEL: f64 = 2.0;
/// Contents fainter than this cannot be aimed at.
const TOO_FAINT_TO_CLICK: f64 = 0.5;

/// What the user is working on. Decay belongs to one of these and ends as soon
/// as any part of it changes.
#[derive(Clone, Debug, PartialEq)]
struct Scene {
    output: String,
    workspace: WorkspaceNumber,
    focused: WlSurface,
    geometry: Rectangle<i32, Logical>,
    /// Where the camera is going, as a centre and a size.
    view: (Vec2, Vec2),
}

/// Typing into one window since the mouse was last used.
#[derive(Debug)]
struct Typing<S> {
    scene: S,
    since: Duration,
    keys: u32,
}

impl<S: PartialEq> Typing<S> {
    /// Count a key, starting over when the user is working on something else.
    fn count(typing: &mut Option<Self>, scene: S, now: Duration) {
        match typing {
            Some(typing) if typing.scene == scene => typing.keys = typing.keys.saturating_add(1),
            _ => {
                *typing = Some(Self {
                    scene,
                    since: now,
                    keys: 1,
                });
            }
        }
    }

    fn is_due(&self, now: Duration, config: &halley_config::Decay) -> bool {
        self.keys >= config.min_keys
            && now.saturating_sub(self.since) >= Duration::from_secs(config.delay_seconds.into())
    }
}

#[derive(Default)]
pub(crate) struct DecayState {
    typing: Option<Typing<Scene>>,
    /// Set while windows are decayed.
    decayed: Option<Scene>,
    travel: Point<f64, Logical>,
}

/// A key reached a window.
pub(super) fn key_typed<D: SessionDriver>(session: &mut Session<D>, now: Duration) {
    if !session.settings.decay.enabled || session.decay.decayed.is_some() {
        return;
    }
    match scene(session, now) {
        Some(scene) => Typing::count(&mut session.decay.typing, scene, now),
        None => session.decay.typing = None,
    }
}

pub(super) fn pointer_moved<D: SessionDriver>(
    session: &mut Session<D>,
    delta: Point<f64, Logical>,
) {
    session.decay.travel += delta;
    if session.decay.travel.x.hypot(session.decay.travel.y) >= POINTER_TRAVEL {
        wake(session);
    }
}

/// Bring every window back and start waiting afresh.
pub(super) fn wake<D: SessionDriver>(session: &mut Session<D>) {
    session.decay.travel = Point::default();
    session.decay.typing = None;
    if session.decay.decayed.take().is_none() {
        return;
    }
    let config = &session.settings.decay;
    session.window_animations.restore_decayed(
        crate::frame_clock::monotonic_now(),
        DecayReturn {
            duration: Duration::from_millis(config.restore_duration_ms.into()),
            bounce: config
                .bounce
                .then(|| Duration::from_millis(config.bounce_duration_ms.into())),
        },
    );
    session.request_redraw();
}

/// Decay windows whose wait is over, and bring them back when the user has
/// moved on to something else.
pub(super) fn tick<D: SessionDriver>(session: &mut Session<D>, now: Duration) {
    if session.decay.decayed.is_some() {
        if !session.settings.decay.enabled || scene(session, now) != session.decay.decayed {
            wake(session);
        }
        return;
    }
    if !session
        .decay
        .typing
        .as_ref()
        .is_some_and(|typing| typing.is_due(now, &session.settings.decay))
    {
        return;
    }
    let Some(typing) = session.decay.typing.take() else {
        return;
    };
    if session.settings.decay.enabled && scene(session, now).as_ref() == Some(&typing.scene) {
        settle(session, &typing.scene, now);
        session.decay.decayed = Some(typing.scene);
    }
}

/// Whether a window is too faint for a click to be meant for its contents.
pub(super) fn is_faint<D: SessionDriver>(session: &Session<D>, window: &Window) -> bool {
    window.wl_surface().is_some_and(|surface| {
        session
            .window_animations
            .decay_visual(surface.as_ref(), crate::frame_clock::monotonic_now())
            .content
            < TOO_FAINT_TO_CLICK
    })
}

/// What the user is working on, or nothing when Decay should keep out of it.
fn scene<D: SessionDriver>(session: &Session<D>, now: Duration) -> Option<Scene> {
    let busy = session.session_lock.active()
        || session.capture.is_active()
        || session.shell.choosing_window()
        || session.shell.overlays.confirmation_modal_active()
        || session.interactions.has_grab();
    if busy {
        return None;
    }
    let crate::wayland::focus::KeyboardFocus::Window(focused) =
        crate::wayland::focus::current(&session.wayland, &session.fullscreen, now)?
    else {
        return None;
    };
    // Neither leaves another window to look at.
    if session.fullscreen.is_fullscreen_or_pending(&focused) || session.maximize.contains(&focused)
    {
        return None;
    }
    let record = session
        .windows
        .record(session.windows.id_for_surface(&focused)?)
        .filter(|record| record.shown())?;
    let output = crate::wayland::focus::selected_output(&session.wayland)?.name();
    if record.output != output {
        return None;
    }
    let camera = session.cameras.get(&output)?;
    Some(Scene {
        workspace: session.workspaces.showing(&output),
        geometry: session.wayland.space.element_geometry(&record.window)?,
        view: (camera.target_center, camera.target_view_size),
        output,
        focused,
    })
}

/// A window that could decay.
struct Candidate<G> {
    /// Windows that belong together count as one: a window with its dialogs.
    group: G,
    focused: bool,
    last_focus: Option<u64>,
    /// Left as it is, without taking the place of another window.
    exempt: bool,
}

/// Which candidates become cards when the `keep` most recently used groups
/// stay as they are.
fn cards<G: Copy + Eq + Hash>(candidates: &[Candidate<G>], keep: usize) -> Vec<bool> {
    let mut recent = HashMap::<G, (bool, Option<u64>)>::new();
    for candidate in candidates {
        if !candidate.exempt || candidate.focused {
            let used = (candidate.focused, candidate.last_focus);
            let latest = recent.entry(candidate.group).or_insert(used);
            *latest = used.max(*latest);
        }
    }
    let mut order = recent.into_iter().collect::<Vec<_>>();
    order.sort_by_key(|(_, used)| std::cmp::Reverse(*used));
    order.truncate(keep);
    candidates
        .iter()
        .map(|candidate| {
            !candidate.exempt
                && !candidate.focused
                && order.iter().all(|(group, _)| *group != candidate.group)
        })
        .collect()
}

/// The window at the top of a chain of dialogs.
fn root_window<D: SessionDriver>(session: &Session<D>, window: &Window) -> Window {
    let space = &session.wayland.space;
    let mut root = window.clone();
    // Clients can make a loop of parents, so never follow it for longer than
    // there are windows.
    for _ in 0..space.elements().count() {
        match crate::window::stacking::parent_window(space, &root) {
            Some(parent) => root = parent,
            None => break,
        }
    }
    root
}

fn settle<D: SessionDriver>(session: &mut Session<D>, scene: &Scene, now: Duration) {
    let Some(output) = session
        .wayland
        .space
        .outputs()
        .find(|output| output.name() == scene.output)
        .cloned()
    else {
        return;
    };
    let config = session.settings.decay;
    let mut windows = Vec::new();
    let mut candidates = Vec::new();
    for record in session.windows.records() {
        if !record.shown() || record.output != scene.output {
            continue;
        }
        let Some(visual) = visible_on(session, &record.window, &output, now) else {
            continue;
        };
        let pinned = session
            .windows
            .field()
            .window(record.id)
            .is_some_and(|field_window| field_window.pinned);
        let group = root_window(session, &record.window)
            .wl_surface()
            .and_then(|surface| session.windows.id_for_surface(surface.as_ref()))
            .unwrap_or(record.id);
        let group = session
            .joins
            .of(group)
            .map_or(group, |join| join.members()[0]);
        candidates.push(Candidate {
            group,
            focused: record.surface == scene.focused,
            last_focus: session.windows.last_focus_ms().get(&record.id).copied(),
            exempt: (pinned && !config.pinned)
                || session.fullscreen.is_fullscreen_or_pending(&record.surface),
        });
        windows.push((record.id, record.window.clone(), visual));
    }
    let cards = cards(&candidates, config.keep_windows as usize);
    // Alone or in a pair there is nothing to quieten.
    if !cards.contains(&true) {
        return;
    }
    let duration = Duration::from_millis(config.duration_ms.into());
    let in_use = session.windows.id_for_surface(&scene.focused);
    let frames = windows
        .iter()
        .map(|(id, window, visual)| (*id, Frame::around(session, window).on_screen(visual)))
        .collect::<HashMap<_, _>>();
    for ((id, window, visual), card) in windows.iter().zip(cards) {
        let Some(surface) = window.wl_surface().map(|surface| surface.into_owned()) else {
            continue;
        };
        // Joined windows change as one, around the middle of both.
        let partner = session.joins.partner(*id);
        let frame = partner
            .and_then(|partner| frames.get(&partner))
            .map_or(frames[id], |partner| frames[id].merge(*partner));
        let focused = in_use.is_some() && (Some(*id) == in_use || partner == in_use);
        let target = if card {
            DecayTarget::Card {
                scale: f64::from(config.decayed_scale),
            }
        } else if focused {
            let usable = smithay::desktop::layer_map_for_output(&output).non_exclusive_zone();
            let largest = f64::from(config.focused_scale);
            DecayTarget::Focused {
                scale: room_to_grow(frame, usable.to_physical(1), largest),
            }
        } else {
            continue;
        };
        session
            .window_animations
            .decay(surface, target, pivot(frame, visual), now, duration);
    }
    session.request_redraw();
}

fn visible_on<D: SessionDriver>(
    session: &Session<D>,
    window: &Window,
    output: &Output,
    now: Duration,
) -> Option<WindowVisualState> {
    let size = session.wayland.space.output_geometry(output)?.size;
    window_visual_state(
        WindowVisualContext {
            space: &session.wayland.space,
            cameras: &session.cameras,
            output,
            window_animations: &session.window_animations,
            fullscreen: &session.fullscreen,
            maximize: &session.maximize,
            now,
        },
        window,
    )
    .filter(|visual| {
        visual
            .resting_rect
            .overlaps(Rectangle::from_size(size.to_physical(1)))
    })
}

/// The border and title bar around a window's contents, at 100% zoom.
struct Frame {
    border: f64,
    titlebar: Option<f64>,
}

impl Frame {
    fn around<D: SessionDriver>(session: &Session<D>, window: &Window) -> Self {
        if session.fullscreen.suppresses_window_chrome(window) {
            return Self {
                border: 0.0,
                titlebar: None,
            };
        }
        let chrome = crate::titlebar::WindowChrome::for_window(
            window,
            &session.settings.decorations,
            &session.settings.font,
        );
        Self {
            border: f64::from(chrome.border_width.max(0)),
            titlebar: chrome.titlebar_height.map(f64::from),
        }
    }

    fn above(&self) -> f64 {
        self.titlebar.unwrap_or(self.border)
    }

    fn on_screen(&self, visual: &WindowVisualState) -> Rectangle<f64, Physical> {
        let zoom = f64::from(visual.zoom_scale);
        let contents = visual.resting_rect.to_f64();
        let (side, above) = (self.border * zoom, self.above() * zoom);
        Rectangle::new(
            (contents.loc.x - side, contents.loc.y - above).into(),
            (contents.size.w + side * 2.0, contents.size.h + above + side).into(),
        )
    }
}

/// From the middle of a window's contents to the middle of `frame`, at 100%
/// zoom.
fn pivot(frame: Rectangle<f64, Physical>, visual: &WindowVisualState) -> Point<f64, Logical> {
    let middle = |rect: Rectangle<f64, Physical>| rect.loc + rect.size.downscale(2.0).to_point();
    let offset = middle(frame) - middle(visual.resting_rect.to_f64());
    offset.to_logical(f64::from(visual.zoom_scale).max(f64::EPSILON))
}

/// How large a frame can get about its own centre, up to `largest`, without
/// leaving the usable part of the monitor.
fn room_to_grow(
    frame: Rectangle<f64, Physical>,
    usable: Rectangle<i32, Physical>,
    largest: f64,
) -> f64 {
    let usable = usable.to_f64();
    let room = |start: f64, length: f64, usable_start: f64, usable_length: f64| {
        let before = start - usable_start;
        let after = usable_start + usable_length - (start + length);
        2.0 * before.min(after) / length.max(1.0)
    };
    let across = room(frame.loc.x, frame.size.w, usable.loc.x, usable.size.w);
    let down = room(frame.loc.y, frame.size.h, usable.loc.y, usable.size.h);
    1.0 + across.min(down).clamp(0.0, (largest - 1.0).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    fn type_keys(typing: &mut Option<Typing<&'static str>>, scene: &'static str, at: &[u64]) {
        for at in at {
            Typing::count(typing, scene, seconds(*at));
        }
    }

    #[test]
    fn a_quick_search_is_not_enough() {
        let config = halley_config::Decay::default();
        let mut typing = None;
        type_keys(&mut typing, "browser", &[100, 101, 102, 103, 104]);
        let typing = typing.unwrap();
        assert!(!typing.is_due(seconds(110), &config));
        // The wait goes on after the typing stops, such as while an answer is
        // being written.
        assert!(!typing.is_due(seconds(144), &config));
        assert!(typing.is_due(seconds(145), &config));
    }

    #[test]
    fn a_stray_key_is_not_work() {
        let config = halley_config::Decay::default();
        let mut typing = None;
        type_keys(&mut typing, "browser", &[0, 1, 2]);
        assert!(!typing.unwrap().is_due(seconds(3600), &config));
    }

    #[test]
    fn working_on_something_else_starts_the_wait_again() {
        let config = halley_config::Decay::default();
        let mut typing = None;
        type_keys(&mut typing, "editor", &[0, 1, 2, 3, 4]);
        type_keys(&mut typing, "terminal", &[40, 41, 42, 43]);
        let typing = typing.unwrap();
        assert!(!typing.is_due(seconds(60), &config));
        assert!(typing.is_due(seconds(85), &config));
    }

    fn window(group: u32, last_focus: u64) -> Candidate<u32> {
        Candidate {
            group,
            focused: false,
            last_focus: Some(last_focus),
            exempt: false,
        }
    }

    fn focused(group: u32) -> Candidate<u32> {
        Candidate {
            focused: true,
            ..window(group, 0)
        }
    }

    #[test]
    fn the_focused_and_previous_windows_stay() {
        let never_used = Candidate {
            last_focus: None,
            ..window(4, 0)
        };
        let windows = [window(1, 50), focused(2), window(3, 40), never_used];
        assert_eq!(cards(&windows, 2), [false, false, true, true]);
        assert_eq!(cards(&windows, 1), [true, false, true, true]);
        assert_eq!(cards(&windows, 9), [false; 4]);
    }

    /// Paired windows will share a group in the same way.
    #[test]
    fn a_window_and_its_dialog_count_once() {
        let windows = [focused(1), window(1, 10), window(2, 90), window(3, 80)];
        assert_eq!(cards(&windows, 2), [false, false, false, true]);
    }

    #[test]
    fn an_exempt_window_stays_without_taking_a_place() {
        let pinned = Candidate {
            exempt: true,
            ..window(2, 99)
        };
        let windows = [focused(1), pinned, window(3, 50), window(4, 40)];
        assert_eq!(cards(&windows, 2), [false, false, false, true]);
    }

    fn frame(x: f64, y: f64, w: f64, h: f64) -> Rectangle<f64, Physical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn the_focused_window_grows_only_into_free_space() {
        let usable = Rectangle::new((0, 40).into(), (1920, 1040).into());
        let roomy = room_to_grow(frame(400.0, 300.0, 800.0, 600.0), usable, 1.03);
        assert!((roomy - 1.03).abs() < 1e-9);
        // Eight pixels below a panel leave room for 16 px over 800.
        let tight = room_to_grow(frame(400.0, 48.0, 800.0, 800.0), usable, 1.03);
        assert!((tight - 1.02).abs() < 1e-9);
        // Touching an edge, or already past it, leaves none.
        for x in [0.0, -50.0, 1120.0, 1500.0] {
            let scale = room_to_grow(frame(x, 300.0, 800.0, 600.0), usable, 1.03);
            assert_eq!(scale, 1.0, "at {x}");
        }
    }
}
