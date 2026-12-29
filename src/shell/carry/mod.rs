//! The drawer: a strip of live thumbnails of carried windows on one side of the
//! monitor in use, and the handle that opens it.
//!
//! This is only what is shown. Which windows are carried is in their
//! `WindowRecord`s, and `session::carry` decides what happens to them. Before
//! every frame it tells each strip about them with [`Strip::arrange`]; every
//! thumbnail then eases from wherever it is on screen to where it belongs.

use std::collections::HashMap;
use std::time::Duration;

use halley_config::{AnimationMotion, Carry, CarrySide, Direction};
use halley_core::field::WindowId;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

use crate::animation::{MotionTimeline, RectGlide, motion, scaled};

pub(crate) mod layout;

pub(crate) use layout::Place;

const SHAKE: Duration = Duration::from_millis(340);
const SHAKE_DISTANCE: f64 = 9.0;
const SHAKE_TURNS: f64 = 3.0;
/// How much the thumbnail under the mouse or selected grows.
const EMPHASIS: f64 = 1.05;
/// What a window shrinks to as it goes back to a workspace out of sight.
const LEAVING_SCALE: f64 = 0.8;

/// There is one drawer. Every monitor has a strip to show it on, and only the
/// one the drawer is on does; the others show just the handle.
pub(crate) struct CarryState {
    strips: HashMap<String, Strip>,
    /// Whether the drawer is open. It is one choice, whatever monitor it is on,
    /// except over a fullscreen window.
    open: bool,
    /// Opened by itself, until this time.
    lingering: Option<Duration>,
    /// The monitors a fullscreen window covers, and whether the user has the
    /// drawer open over it.
    fullscreen: HashMap<String, bool>,
    /// The monitor the drawer is on.
    on: Option<String>,
    /// The monitor whose drawer the keyboard is in, and the window selected.
    pub selecting: Option<(String, WindowId)>,
    pub press: Option<Press>,
    pub dragged: Option<Dragged>,
    pub calls: Vec<Call>,
}

/// A mouse button held down on the drawer.
#[derive(Clone, Debug)]
pub(crate) struct Press {
    pub output: String,
    pub hit: Hit,
    pub button: u32,
    pub at: Point<f64, Logical>,
    /// Whether the drawer was open on this monitor before the press.
    pub shown: bool,
}

/// A window pulled out of the drawer by the mouse and not let go yet. Letting
/// go over the drawer puts it back as if it had never left.
#[derive(Clone, Debug)]
pub(crate) struct Dragged {
    pub id: WindowId,
    pub output: String,
    /// Where it was, for a drawer it was alone in.
    pub slot: Rectangle<i32, Physical>,
    pub members: Vec<(WindowId, crate::window::records::Carried)>,
    /// What it was before it became a tile, if it is that again.
    pub floating: Option<crate::window::tilings::Floating>,
}

/// Windows about to leave a drawer that was opened to show where they were.
#[derive(Clone, Debug)]
pub(crate) struct Call {
    pub what: Called,
    pub drawer: String,
    pub at: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Called {
    /// One a launcher asked for. It goes to the monitor in use.
    Unit(WindowId),
    /// The one picked up last.
    Last,
    All,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Hit {
    Handle,
    Thumbnail(WindowId),
    /// The button on a thumbnail that closes its window.
    Close(WindowId),
}

/// One carried window, with its dialogs, in the order they were picked up.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Unit {
    pub id: WindowId,
    pub size: Size<i32, Logical>,
    pub urgent: bool,
}

/// Everything a strip needs to know for one frame.
pub(crate) struct Arrangement<'a> {
    /// Whether the drawer is on this monitor.
    pub here: bool,
    /// Whether it is open on this monitor.
    pub open: bool,
    /// Whether it is hidden wherever it is, so that a handle has to say when a
    /// window in it wants attention.
    pub hidden: bool,
    pub units: &'a [Unit],
    pub place: Place,
    /// Whether a fullscreen window covers the monitor, which leaves the handle
    /// out until the mouse is near.
    pub fullscreen: bool,
    /// Browse is open here and shows the windows itself, so the drawer steps
    /// aside.
    pub browsing: bool,
    /// The mouse, when it is on this monitor and free to use the drawer.
    pub pointer: Option<Point<f64, Physical>>,
    pub selected: Option<WindowId>,
    pub config: &'a Carry,
    pub animate: bool,
    pub now: Duration,
}

struct Item {
    unit: Unit,
    glide: RectGlide,
    /// Its own frame fading in as it stops being a window.
    frame: MotionTimeline,
    slot: Rectangle<i32, Physical>,
    /// It comes back from Browse, as slowly as a window that is picked up.
    returning: bool,
}

struct Leaving {
    id: WindowId,
    glide: RectGlide,
    fade: MotionTimeline,
}

pub(crate) struct Strip {
    items: Vec<Item>,
    leaving: Vec<Leaving>,
    /// Windows just picked up and where they were on screen.
    arriving: HashMap<WindowId, Rectangle<i32, Physical>>,
    shown: bool,
    emphasised: Option<WindowId>,
    /// The size of the close button on the emphasised thumbnail, if it has one.
    close_size: Option<i32>,
    pointer: Option<Point<f64, Physical>>,
    place: Option<Place>,
    handle: Rectangle<i32, Physical>,
    handle_opacity: MotionTimeline,
    handle_wanted: bool,
    urgent_since: Option<Duration>,
    shaken_at: Option<Duration>,
}

/// One thumbnail as it looks now.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thumbnail {
    pub id: WindowId,
    pub rect: Rectangle<i32, Physical>,
    pub alpha: f32,
    /// How far its border has faded in.
    pub frame: f32,
    /// Under the mouse, selected or asking for attention.
    pub active: bool,
    /// Its app wants attention.
    pub urgent: bool,
    pub close: Option<CloseButton>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct CloseButton {
    pub rect: Rectangle<i32, Physical>,
    /// Under the mouse.
    pub hovered: bool,
}

fn resting(value: f64) -> MotionTimeline {
    MotionTimeline::between(
        AnimationMotion::IMMEDIATE,
        Duration::ZERO,
        value,
        value,
        0.0,
    )
}

impl Default for Strip {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            leaving: Vec::new(),
            arriving: HashMap::new(),
            shown: false,
            emphasised: None,
            close_size: None,
            pointer: None,
            place: None,
            handle: Rectangle::default(),
            handle_opacity: resting(0.0),
            handle_wanted: false,
            urgent_since: None,
            shaken_at: None,
        }
    }
}

impl Default for CarryState {
    fn default() -> Self {
        Self {
            strips: HashMap::new(),
            open: true,
            lingering: None,
            fullscreen: HashMap::new(),
            on: None,
            selecting: None,
            press: None,
            dragged: None,
            calls: Vec::new(),
        }
    }
}

impl CarryState {
    pub(crate) fn strip(&self, output: &str) -> Option<&Strip> {
        self.strips.get(output)
    }

    pub(crate) fn strip_mut(&mut self, output: &str) -> &mut Strip {
        self.strips.entry(output.to_string()).or_default()
    }

    /// Move the drawer to a monitor. Returns whether it was on another one.
    pub(crate) fn follow(&mut self, output: &str) -> bool {
        let moved = !self.is_on(output);
        if moved {
            self.on = Some(output.to_string());
        }
        moved
    }

    pub(crate) fn is_on(&self, output: &str) -> bool {
        self.on.as_deref() == Some(output)
    }

    /// Whether the drawer is open while it is on a monitor.
    pub(crate) fn is_open_on(&self, output: &str) -> bool {
        self.fullscreen.get(output).copied().unwrap_or(self.open)
    }

    /// Whether the drawer is hidden on the monitor it is on, so that nobody sees
    /// what is in it.
    pub(crate) fn is_hidden(&self) -> bool {
        self.on
            .as_deref()
            .map_or(!self.open, |output| !self.is_open_on(output))
    }

    /// The user opens or hides the drawer on a monitor. Over a fullscreen window
    /// that counts only there, and until it is gone.
    pub(crate) fn set_open_on(&mut self, output: &str, open: bool) {
        match self.fullscreen.get_mut(output) {
            Some(over) => *over = open,
            None => self.set_open(open),
        }
    }

    /// Open or hide the drawer on every monitor without a fullscreen window.
    pub(crate) fn set_open(&mut self, open: bool) {
        self.open = open;
        self.lingering = None;
    }

    /// Hide again at `until`, after opening by itself.
    pub(crate) fn linger(&mut self, until: Duration) {
        self.lingering = Some(until);
    }

    pub(crate) fn lingering(&self) -> bool {
        self.lingering.is_some()
    }

    /// Whether it has been open by itself for long enough.
    pub(crate) fn lingered(&self, now: Duration) -> bool {
        self.lingering.is_some_and(|until| until <= now)
    }

    /// Say whether a fullscreen window covers a monitor. It hides the drawer there
    /// until the user opens it, and leaves the choice for the others alone. Returns
    /// whether that is new.
    pub(crate) fn set_fullscreen(&mut self, output: &str, fullscreen: bool) -> bool {
        let changed = self.fullscreen.contains_key(output) != fullscreen;
        if changed && fullscreen {
            self.fullscreen.insert(output.to_string(), false);
        } else if changed {
            self.fullscreen.remove(output);
        }
        changed
    }

    /// Say no: there is no room for another window.
    pub(crate) fn shake(&mut self, now: Duration) {
        for strip in self.strips.values_mut() {
            strip.shake(now);
        }
    }

    /// A picture of a carried window at `rect` turns into its thumbnail again.
    pub(crate) fn come_back(&mut self, output: &str, id: WindowId, rect: Rectangle<i32, Physical>) {
        let items = self.strips.get_mut(output).map(|strip| &mut strip.items);
        if let Some(item) = items.and_then(|items| items.iter_mut().find(|it| it.unit.id == id)) {
            item.glide = RectGlide::resting(rect);
            item.returning = true;
        }
    }

    /// Take a thumbnail out for its window to start from: where it can be seen,
    /// or else on the monitor `near`. Returns the monitor it was on too.
    pub(crate) fn take(
        &mut self,
        id: WindowId,
        near: &str,
        now: Duration,
    ) -> Option<(String, Rectangle<i32, Physical>)> {
        self.strips
            .iter_mut()
            .filter_map(|(output, strip)| {
                let shown = strip.shown;
                let rect = strip.take(id, now)?;
                Some(((!shown, output != near), output.clone(), rect))
            })
            .min_by_key(|(order, _, _)| *order)
            .map(|(_, output, rect)| (output, rect))
    }

    /// Let a thumbnail shrink away: its window went somewhere out of sight.
    pub(crate) fn dismiss(&mut self, id: WindowId, motion: AnimationMotion, now: Duration) {
        for strip in self.strips.values_mut() {
            if strip.shown {
                strip.dismiss(id, motion, now);
            } else {
                strip.take(id, now);
            }
        }
    }

    /// The thumbnail selected with the keyboard on one monitor.
    pub(crate) fn selected_on(&self, output: &str) -> Option<WindowId> {
        self.selecting
            .as_ref()
            .filter(|(on, _)| on == output)
            .map(|(_, id)| *id)
    }

    pub(crate) fn forget_output(&mut self, output: &str) {
        self.strips.remove(output);
        self.fullscreen.remove(output);
        if self.is_on(output) {
            self.on = None;
        }
    }

    /// Whether a handle shown only for an app asking for attention has been
    /// up long enough.
    pub(crate) fn attention_ended(&self, config: &Carry, now: Duration) -> bool {
        self.strips.values().any(|strip| {
            strip.handle_wanted && strip.attention_ends(config).is_some_and(|end| end <= now)
        })
    }
}

impl Strip {
    /// Whether thumbnails are on the monitor to stay.
    pub(crate) fn shown(&self) -> bool {
        self.shown
    }

    /// Whether a hidden drawer is still on its way out.
    pub(crate) fn sliding_out(&self, now: Duration) -> bool {
        let Some(place) = self.place.filter(|_| !self.shown) else {
            return false;
        };
        let screen = Rectangle::from_size(place.screen);
        self.items
            .iter()
            .any(|item| item.glide.rect_at(now).overlaps(screen))
    }

    fn shake(&mut self, now: Duration) {
        self.shaken_at = Some(now);
    }

    /// A window was picked up from `rect`, or put back there.
    pub(crate) fn arrive(&mut self, id: WindowId, rect: Rectangle<i32, Physical>) {
        self.leaving.retain(|leaving| leaving.id != id);
        self.arriving.insert(id, rect);
    }

    fn take(&mut self, id: WindowId, now: Duration) -> Option<Rectangle<i32, Physical>> {
        if let Some(rect) = self.arriving.remove(&id) {
            return Some(rect);
        }
        let index = self.items.iter().position(|item| item.unit.id == id)?;
        Some(self.items.remove(index).glide.rect_at(now))
    }

    fn dismiss(&mut self, id: WindowId, motion: AnimationMotion, now: Duration) {
        let Some(rect) = self.take(id, now) else {
            return;
        };
        let mut glide = RectGlide::resting(rect);
        glide.go_to(scaled(rect, LEAVING_SCALE), motion, now);
        self.leaving.push(Leaving {
            id,
            glide,
            fade: MotionTimeline::between(motion, now, 1.0, 0.0, 0.0),
        });
    }

    /// Bring everything up to date with the windows there are.
    pub(crate) fn arrange(&mut self, with: Arrangement<'_>) {
        let Arrangement {
            here,
            open,
            hidden,
            units,
            place,
            fullscreen,
            browsing,
            pointer,
            selected,
            config,
            animate,
            now,
        } = with;
        let carry = motion(config.motion, animate);
        let quick = motion(config.open_motion, animate);
        self.leaving
            .retain(|leaving| !leaving.fade.is_finished_at(now));
        self.shaken_at = self.shaken_at.filter(|at| now.saturating_sub(*at) < SHAKE);

        let sizes = units.iter().map(|unit| unit.size).collect::<Vec<_>>();
        let slots = layout::slots(&sizes, place, config);
        let was_shown = self.shown;
        self.shown = here && !units.is_empty() && open && !browsing;
        let offset = if self.shown {
            Point::default()
        } else {
            layout::hidden_offset(&slots, place)
        };
        let before = self.emphasised;
        self.emphasised = selected.or_else(|| {
            pointer
                .and_then(|pointer| self.thumbnail_at(pointer, now))
                .filter(|_| self.shown)
                .map(|thumbnail| thumbnail.id)
        });

        self.close_size = (config.close_button && self.shown).then_some(config.close_button_size);
        self.pointer = pointer;

        let mut previous = std::mem::take(&mut self.items);
        let was_empty = previous.is_empty();
        for (unit, slot) in units.iter().zip(slots) {
            let mut target = slot;
            target.loc += offset;
            if self.emphasised == Some(unit.id) {
                target = layout::grown(target, scaled(target, EMPHASIS).size, place.side);
            }
            let known = previous
                .iter()
                .position(|item| item.unit.id == unit.id)
                .map(|index| previous.swap_remove(index));
            let start = self.arriving.remove(&unit.id);
            let mut item = match (known, start) {
                (Some(item), None) => item,
                // Not seen coming, such as after a monitor went away: slide in
                // from the edge.
                (_, None) => {
                    let mut from = slot;
                    from.loc += layout::hidden_offset(&[slot], place);
                    Item {
                        unit: *unit,
                        glide: RectGlide::resting(from),
                        frame: resting(1.0),
                        slot,
                        returning: false,
                    }
                }
                (_, Some(rect)) => Item {
                    unit: *unit,
                    glide: RectGlide::resting(rect),
                    frame: MotionTimeline::new(carry, now),
                    slot,
                    returning: false,
                },
            };
            let pointed =
                self.emphasised != before && [self.emphasised, before].contains(&Some(unit.id));
            let hurried = !std::mem::take(&mut item.returning)
                && item.frame.is_finished_at(now)
                && (pointed || (self.shown != was_shown && !was_empty));
            item.glide
                .go_to(target, if hurried { quick } else { carry }, now);
            item.unit = *unit;
            item.slot = slot;
            self.items.push(item);
        }
        self.arriving.clear();

        let seen = !browsing;
        self.arrange_handle(
            place,
            pointer,
            (hidden, fullscreen, seen),
            config,
            quick,
            now,
        );
    }

    fn arrange_handle(
        &mut self,
        place: Place,
        pointer: Option<Point<f64, Physical>>,
        (hidden, fullscreen, seen): (bool, bool, bool),
        config: &Carry,
        quick: AnimationMotion,
        now: Duration,
    ) {
        self.place = Some(place);
        self.handle = layout::handle(place, config);
        let urgent = self.items.iter().any(|item| item.unit.urgent);
        self.urgent_since = urgent.then(|| self.urgent_since.unwrap_or(now));
        let near =
            pointer.is_some_and(|pointer| layout::near_handle(pointer, place, config, fullscreen));
        let calling = self.urgent_since.is_some_and(|since| {
            now.saturating_sub(since) < Duration::from_secs(u64::from(config.attention_seconds))
        });
        // Thumbnails that can be seen say it themselves.
        let opacity = if self.items.is_empty() || !seen {
            0.0
        } else if fullscreen {
            if config.handle && near {
                config.handle_active_opacity
            } else {
                0.0
            }
        } else if !config.handle {
            if calling && hidden {
                config.handle_active_opacity
            } else {
                0.0
            }
        } else if near || (urgent && hidden) {
            config.handle_active_opacity
        } else {
            config.handle_opacity
        };
        self.handle_wanted = opacity > 0.0;
        if self.handle_opacity.target() != f64::from(opacity) {
            self.handle_opacity = MotionTimeline::between(
                quick,
                now,
                self.handle_opacity.value_at(now).clamp(0.0, 1.0),
                f64::from(opacity),
                0.0,
            );
        }
    }

    /// When the handle goes out by itself, if it is about to.
    pub(crate) fn attention_ends(&self, config: &Carry) -> Option<Duration> {
        self.urgent_since
            .filter(|_| !config.handle)
            .map(|since| since + Duration::from_secs(u64::from(config.attention_seconds)))
    }

    fn shake_offset(&self, now: Duration) -> i32 {
        let Some(at) = self.shaken_at else {
            return 0;
        };
        let progress = now.saturating_sub(at).as_secs_f64() / SHAKE.as_secs_f64();
        if progress >= 1.0 {
            return 0;
        }
        let wave = (progress * SHAKE_TURNS * std::f64::consts::TAU).sin();
        (wave * SHAKE_DISTANCE * (1.0 - progress)).round() as i32
    }

    /// Everything to draw, frontmost first.
    pub(crate) fn thumbnails(&self, now: Duration) -> Vec<Thumbnail> {
        let shake = self.shake_offset(now);
        let mut thumbnails = self
            .items
            .iter()
            .map(|item| {
                let mut rect = item.glide.rect_at(now);
                rect.loc.x += shake;
                let frame = item.frame.value_at(now).clamp(0.0, 1.0) as f32;
                Thumbnail {
                    id: item.unit.id,
                    rect,
                    alpha: 1.0,
                    frame,
                    active: self.emphasised == Some(item.unit.id),
                    urgent: item.unit.urgent,
                    close: self
                        .close_button(item.unit.id, rect)
                        .filter(|_| frame >= 1.0),
                }
            })
            .collect::<Vec<_>>();
        // What is still flying in, then what is pointed at, goes over the rest.
        thumbnails.sort_by_key(|thumbnail| {
            (
                thumbnail.frame >= 1.0,
                self.emphasised != Some(thumbnail.id),
            )
        });
        thumbnails.extend(self.leaving.iter().map(|leaving| Thumbnail {
            id: leaving.id,
            rect: leaving.glide.rect_at(now),
            alpha: leaving.fade.value_at(now).clamp(0.0, 1.0) as f32,
            frame: 1.0,
            active: false,
            urgent: false,
            close: None,
        }));
        thumbnails
    }

    fn close_button(&self, id: WindowId, rect: Rectangle<i32, Physical>) -> Option<CloseButton> {
        let size = self.close_size.filter(|_| self.emphasised == Some(id))?;
        let rect = layout::close_button(rect, size)?;
        let hovered = self
            .pointer
            .is_some_and(|pointer| layout::close_hit(rect).to_f64().contains(pointer));
        Some(CloseButton { rect, hovered })
    }

    /// The handle and its opacity, if it can be seen.
    pub(crate) fn handle(&self, now: Duration) -> Option<(Rectangle<i32, Physical>, f32)> {
        let opacity = self.handle_opacity.value_at(now).clamp(0.0, 1.0) as f32;
        let mut handle = self.handle;
        handle.loc.x += self.shake_offset(now);
        (opacity > 0.002).then_some((handle, opacity))
    }

    /// Whether any of it is on the monitor.
    pub(crate) fn visible(&self, now: Duration) -> bool {
        let Some(place) = self.place else {
            return false;
        };
        let screen = Rectangle::from_size(place.screen);
        self.handle(now).is_some()
            || self
                .thumbnails(now)
                .iter()
                .any(|thumbnail| thumbnail.rect.overlaps(screen))
    }

    pub(crate) fn animating(&self, now: Duration) -> bool {
        self.shaken_at.is_some()
            || !self.handle_opacity.is_finished_at(now)
            || !self.leaving.is_empty()
            || !self.arriving.is_empty()
            || self
                .items
                .iter()
                .any(|item| !item.glide.finished(now) || !item.frame.is_finished_at(now))
    }

    fn thumbnail_at(&self, point: Point<f64, Physical>, now: Duration) -> Option<Thumbnail> {
        self.thumbnails(now)
            .into_iter()
            // A window still on its way in is not a thumbnail to click yet.
            .filter(|thumbnail| thumbnail.frame >= 1.0 && thumbnail.alpha >= 1.0)
            .find(|thumbnail| thumbnail.rect.to_f64().contains(point))
    }

    pub(crate) fn hit(
        &self,
        point: Point<f64, Physical>,
        config: &Carry,
        now: Duration,
    ) -> Option<Hit> {
        if self.shown
            && let Some(thumbnail) = self.thumbnail_at(point, now)
        {
            let closes = thumbnail
                .close
                .is_some_and(|close| layout::close_hit(close.rect).to_f64().contains(point));
            return Some(if closes {
                Hit::Close(thumbnail.id)
            } else {
                Hit::Thumbnail(thumbnail.id)
            });
        }
        let place = self.place?;
        (self.handle_wanted && layout::handle_hit(place, config).to_f64().contains(point))
            .then_some(Hit::Handle)
    }

    pub(crate) fn side(&self) -> CarrySide {
        self.place
            .map_or_else(CarrySide::default, |place| place.side)
    }

    pub(crate) fn rect(&self, id: WindowId, now: Duration) -> Option<Rectangle<i32, Physical>> {
        self.items
            .iter()
            .find(|item| item.unit.id == id)
            .map(|item| item.glide.rect_at(now))
    }

    pub(crate) fn slot(&self, id: WindowId) -> Option<Rectangle<i32, Physical>> {
        self.items
            .iter()
            .find(|item| item.unit.id == id)
            .map(|item| item.slot)
    }

    /// Whether letting go of a window at `point` means putting it back.
    /// `slot` is the one it came from.
    pub(crate) fn takes_back(
        &self,
        point: Point<f64, Physical>,
        slot: Rectangle<i32, Physical>,
    ) -> bool {
        let shown = self.items.iter().filter(|_| self.shown);
        shown
            .map(|item| item.slot)
            .fold(slot, Rectangle::merge)
            .to_f64()
            .contains(point)
    }

    /// The thumbnail after `id`, or before it when it is the last.
    pub(crate) fn beside(&self, id: WindowId) -> Option<WindowId> {
        let index = self.items.iter().position(|item| item.unit.id == id)?;
        self.items
            .get(index + 1)
            .or_else(|| index.checked_sub(1).and_then(|index| self.items.get(index)))
            .map(|item| item.unit.id)
    }

    /// The nearest thumbnail in a direction.
    pub(crate) fn neighbour(&self, id: WindowId, direction: Direction) -> Option<WindowId> {
        let others = self.items.iter().filter(|item| item.unit.id != id);
        layout::neighbour(
            self.slot(id)?,
            others.map(|item| (item.unit.id, item.slot)),
            direction,
            self.side(),
        )
    }
}

/// Carried windows whose thumbnails can be seen on a monitor.
pub(crate) fn seen<'a>(
    state: &CarryState,
    windows: &'a crate::window::records::WindowRecords,
    output: &str,
    now: Duration,
) -> Vec<&'a smithay::desktop::Window> {
    let Some((strip, place)) = state
        .strip(output)
        .and_then(|strip| Some((strip, strip.place?)))
    else {
        return Vec::new();
    };
    let screen = Rectangle::from_size(place.screen);
    let seen = strip
        .thumbnails(now)
        .into_iter()
        .filter(|thumbnail| thumbnail.rect.overlaps(screen))
        .map(|thumbnail| thumbnail.id)
        .collect::<Vec<_>>();
    windows
        .records()
        .filter(|record| {
            record
                .carried
                .as_ref()
                .is_some_and(|carried| seen.contains(&carried.unit))
        })
        .map(|record| &record.window)
        .collect()
}

#[cfg(test)]
mod tests;
