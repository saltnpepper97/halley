//! The mosaic of windows that are out of sight, to choose some to bring here or
//! one to go to. Carried ones are chosen where they are, in the drawer.
//!
//! This is only what is shown and chosen. `session::browse` decides which
//! windows are in it and what happens to the chosen ones. Before every frame it
//! calls [`BrowseState::arrange`]; every picture then eases from wherever it is
//! on screen to where it belongs.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use halley_config::{AnimationMotion, Direction};
use halley_core::field::WindowId;
use smithay::utils::{Logical, Physical, Point, Rectangle, Size};

use crate::animation::{MotionTimeline, RectGlide, scaled};
use field::{Edit, Field, Reach};

pub(crate) mod field;
pub(crate) mod layout;
pub(crate) mod search;

type Rect = Rectangle<i32, Physical>;

/// How much the selected picture grows.
const EMPHASIS: f64 = 1.04;

/// A window that can be chosen, with its dialogs.
#[derive(Clone, Debug)]
pub(crate) struct Candidate {
    pub id: WindowId,
    /// Every window of the unit, from front to back.
    pub members: Vec<WindowId>,
    pub title: String,
    pub app: Option<String>,
    /// Where it is, when that is not simply out of view here.
    pub place: Option<String>,
    /// It stays where it is, so it can only be gone to.
    pub pinned: bool,
    /// It is with the user already, so there is nowhere to go to. The drawer
    /// shows it, not the mosaic.
    pub carried: bool,
    pub size: Size<i32, Logical>,
    /// Where it comes in from, and goes back to when it is not chosen.
    pub from: Rect,
}

impl Candidate {
    /// Whether what was typed is in the title or the app's name. Spaces do not
    /// count.
    fn matches(&self, query: &str) -> bool {
        search::find(&self.title, query).is_some()
            || self
                .app
                .as_deref()
                .is_some_and(|app| search::find(app, query).is_some())
    }
}

/// Where the drawer shows a carried window.
#[derive(Clone, Copy, Debug)]
pub(crate) struct InDrawer {
    pub id: WindowId,
    /// Where it belongs, and where it is now.
    pub slot: Rect,
    pub rect: Rect,
}

/// How the drawer shows a window while it can be chosen there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DrawerLook {
    /// From 0 to 1, how far it is one of those that match.
    pub matches: f32,
    pub marked: bool,
    /// As in [`Picture`], if it is the selected one.
    pub stepped_back: f32,
}

/// A strength from 0 to 1 that eases to wherever it was last told to go.
#[derive(Clone, Copy, Debug)]
struct Fade {
    timeline: MotionTimeline,
    target: f64,
}

impl Fade {
    fn new() -> Self {
        Self {
            timeline: MotionTimeline::between(
                AnimationMotion::IMMEDIATE,
                Duration::ZERO,
                0.0,
                0.0,
                0.0,
            ),
            target: 0.0,
        }
    }

    fn go_to(&mut self, target: f64, motion: AnimationMotion, now: Duration) {
        if target != self.target {
            let from = self.timeline.value_at(now);
            self.timeline = MotionTimeline::between(motion, now, from, target, 0.0);
            self.target = target;
        }
    }

    fn at(&self, now: Duration) -> f32 {
        self.unbounded(now).clamp(0.0, 1.0)
    }

    /// Also past its ends, where a bouncy motion takes it.
    fn unbounded(&self, now: Duration) -> f32 {
        self.timeline.value_at(now) as f32
    }

    fn finished(&self, now: Duration) -> bool {
        self.timeline.is_finished_at(now)
    }
}

#[derive(Clone, Debug)]
struct Card {
    window: Candidate,
    glide: RectGlide,
    fade: Fade,
    /// Position in the order things were marked.
    marked: Option<u32>,
}

impl Card {
    fn picture(&self, selected: bool, now: Duration) -> Picture<'_> {
        Picture {
            window: &self.window,
            rect: self.glide.rect_at(now),
            alpha: self.fade.at(now),
            selected,
            marked: self.marked.is_some(),
            stepped_back: 0.0,
        }
    }
}

/// A picture on its way out, on the monitor it is shown on.
struct Leaving {
    output: String,
    card: Card,
    /// It turns into the window itself, so it stays in front.
    landing: bool,
}

/// What covers the desktop behind the mosaic, and the line above it.
struct Shade {
    fade: Fade,
    search: Field,
    choice: Choice,
    found: usize,
    total: usize,
    /// How far the selected picture has stepped back for the search.
    stepped_back: Fade,
    bar: RefCell<Bar>,
    /// How far the search field has swelled because of typing.
    swell: Fade,
    typed_at: Duration,
    /// The free part of the monitor.
    area: Rect,
    /// The note that nothing was found, and what for.
    nothing: Fade,
    missed: String,
}

/// Where the search field and its letters are on the monitor, which only drawing
/// the text can tell.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Bar {
    pub rect: Rect,
    /// Places in the search, and how far to the right each is.
    pub letters: Vec<(usize, f64)>,
}

impl Bar {
    /// The place in the search nearest to a point.
    fn nearest(&self, x: f64) -> usize {
        self.letters
            .iter()
            .min_by(|(_, one), (_, other)| (one - x).abs().total_cmp(&(other - x).abs()))
            .map_or(0, |(at, _)| *at)
    }
}

struct Mosaic {
    output: String,
    cards: Vec<Card>,
    search: Field,
    /// The keys are for the search, not for the windows.
    in_bar: bool,
    /// The mouse is selecting text.
    dragging: bool,
    selected: Option<WindowId>,
    /// The selected one was just unmarked, so it does not go with the others.
    passed_over: bool,
    marks: u32,
    /// Where the pictures that match belong, in order: those in the mosaic, and
    /// then those in the drawer.
    slots: Vec<(WindowId, Rect)>,
    /// How many of them are in the mosaic.
    in_mosaic: usize,
}

impl Mosaic {
    fn matching(&self) -> impl Iterator<Item = &Card> {
        self.cards
            .iter()
            .filter(|card| card.window.matches(self.search.text()))
    }

    /// The windows to act on: the marked ones and then the selected one, unless
    /// it was just unmarked.
    fn chosen(&self) -> Vec<&Card> {
        let mut marked = self
            .cards
            .iter()
            .filter(|card| card.marked.is_some())
            .collect::<Vec<_>>();
        marked.sort_unstable_by_key(|card| card.marked);
        let passed_over = self.passed_over && !marked.is_empty();
        marked.extend(
            self.cards
                .iter()
                .find(|card| card.marked.is_none() && Some(card.window.id) == self.selected)
                .filter(|_| !passed_over),
        );
        marked
    }

    fn choice(&self) -> Choice {
        let chosen = self.chosen();
        let one = chosen.len() == 1;
        Choice {
            marked: self
                .cards
                .iter()
                .filter(|card| card.marked.is_some())
                .count(),
            brings: chosen.iter().filter(|card| !card.window.pinned).count(),
            goes: one && !chosen[0].window.carried,
            in_bar: self.in_bar,
            here: self
                .cards
                .iter()
                .find(|card| Some(card.window.id) == self.selected)
                .map(|card| card.marked.is_some()),
        }
    }

    fn select_first(&mut self) {
        let first = self.matching().next().map(|card| card.window.id);
        self.selected = first;
        self.passed_over = false;
    }
}

#[derive(Default)]
pub(crate) struct BrowseState {
    open: Option<Mosaic>,
    leaving: Vec<Leaving>,
    shades: HashMap<String, Shade>,
}

/// One picture to draw.
#[derive(Clone, Debug)]
pub(crate) struct Picture<'a> {
    pub window: &'a Candidate,
    pub rect: Rect,
    pub alpha: f32,
    pub selected: bool,
    pub marked: bool,
    /// How far the selected one steps back while the keys are for the search,
    /// from 0 to 1.
    pub stepped_back: f32,
}

/// What the keys would do now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Choice {
    /// How many windows are marked.
    pub marked: usize,
    /// How many would be brought here.
    pub brings: usize,
    /// Whether there is one window to go to.
    pub goes: bool,
    /// Whether the keys are for the search.
    pub in_bar: bool,
    /// Whether the selected window is marked, if there is one.
    pub here: Option<bool>,
}

/// The line above the mosaic, and what the keys below it do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line<'a> {
    /// The part of the monitor the line and the keys are in.
    pub area: Rect,
    pub query: &'a str,
    pub search: &'a Field,
    /// To be filled in when it is drawn.
    pub bar: &'a RefCell<Bar>,
    pub choice: Choice,
    /// How many windows match, of how many.
    pub found: usize,
    pub total: usize,
    /// How far the field has swelled because of typing, usually from 0 to 1.
    pub swell: f32,
    /// How strongly to say that nothing was found, and for what.
    pub nothing: f32,
    pub missed: &'a str,
}

impl BrowseState {
    pub(crate) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The monitor the mosaic is on.
    pub(crate) fn output(&self) -> Option<&str> {
        self.open.as_ref().map(|mosaic| mosaic.output.as_str())
    }

    pub(crate) fn open(
        &mut self,
        output: String,
        windows: Vec<Candidate>,
        motion: AnimationMotion,
        now: Duration,
    ) {
        let cards = windows
            .into_iter()
            .map(|window| {
                // One still on its way out turns round where it is.
                let returning = self
                    .leaving
                    .iter()
                    .position(|leaving| {
                        leaving.card.window.id == window.id && leaving.output == output
                    })
                    .map(|index| self.leaving.swap_remove(index).card);
                let (glide, fade) = returning
                    .map(|card| (card.glide, card.fade))
                    .unwrap_or_else(|| {
                        let mut fade = Fade::new();
                        if window.carried {
                            // It is there already.
                            fade.go_to(1.0, AnimationMotion::IMMEDIATE, now);
                        }
                        (RectGlide::resting(window.from), fade)
                    });
                Card {
                    window,
                    glide,
                    fade,
                    marked: None,
                }
            })
            .collect::<Vec<_>>();
        let shade = self.shades.entry(output.clone()).or_insert_with(|| Shade {
            fade: Fade::new(),
            search: Field::default(),
            choice: Choice::default(),
            found: 0,
            total: 0,
            stepped_back: Fade::new(),
            bar: RefCell::default(),
            swell: Fade::new(),
            typed_at: now,
            area: Rect::default(),
            nothing: Fade::new(),
            missed: String::new(),
        });
        shade.search.clear();
        shade.fade.go_to(1.0, motion, now);
        let mut mosaic = Mosaic {
            output,
            cards,
            search: Field::default(),
            in_bar: false,
            dragging: false,
            selected: None,
            passed_over: false,
            marks: 0,
            slots: Vec::new(),
            in_mosaic: 0,
        };
        mosaic.select_first();
        self.open = Some(mosaic);
    }

    /// Put the mosaic away. The windows go back to where they came in from,
    /// except those that are about to [`land`](Self::land).
    pub(crate) fn close(&mut self, landing: &[WindowId], motion: AnimationMotion, now: Duration) {
        let Some(mosaic) = self.open.take() else {
            return;
        };
        if let Some(shade) = self.shades.get_mut(&mosaic.output) {
            shade.fade.go_to(0.0, motion, now);
        }
        for mut card in mosaic.cards {
            let landing = landing.contains(&card.window.id);
            // The drawer keeps what is not chosen, as strong as ever.
            let stays = card.window.carried && !landing;
            card.fade.go_to(if stays { 1.0 } else { 0.0 }, motion, now);
            if !landing {
                card.glide.go_to(card.window.from, motion, now);
            }
            self.leaving.push(Leaving {
                output: mosaic.output.clone(),
                card,
                landing,
            });
        }
    }

    /// Let a chosen picture follow its window down to `to`.
    pub(crate) fn land(&mut self, id: WindowId, to: Rect, motion: AnimationMotion, now: Duration) {
        for leaving in &mut self.leaving {
            if leaving.landing && leaving.card.window.id == id {
                leaving.card.glide.go_to(to, motion, now);
            }
        }
    }

    /// Show a window going out of sight from where it was on a monitor.
    pub(crate) fn send_off(
        &mut self,
        output: String,
        window: Candidate,
        from: Rect,
        motion: AnimationMotion,
        now: Duration,
    ) {
        let mut glide = RectGlide::resting(from);
        glide.go_to(window.from, motion, now);
        let fade = Fade {
            timeline: MotionTimeline::between(motion, now, 1.0, 0.0, 0.0),
            target: 0.0,
        };
        self.leaving.push(Leaving {
            output,
            card: Card {
                window,
                glide,
                fade,
                marked: None,
            },
            landing: false,
        });
    }

    /// Follow what the windows are called now, and drop those that are gone.
    pub(crate) fn update(&mut self, mut now_called: impl FnMut(&mut Candidate) -> bool) {
        self.leaving
            .retain_mut(|leaving| now_called(&mut leaving.card.window));
        let Some(mosaic) = self.open.as_mut() else {
            return;
        };
        mosaic.cards.retain_mut(|card| now_called(&mut card.window));
        if !mosaic
            .matching()
            .any(|card| Some(card.window.id) == mosaic.selected)
        {
            mosaic.select_first();
        }
    }

    /// Put every picture where it belongs.
    ///
    /// The search field stays large for `swelled` after the last letter.
    pub(crate) fn arrange(
        &mut self,
        room: layout::Room,
        drawer: &[InDrawer],
        motion: AnimationMotion,
        swelled: Duration,
        now: Duration,
    ) {
        let Some(mosaic) = self.open.as_mut() else {
            return;
        };
        let (ids, sizes): (Vec<_>, Vec<_>) = mosaic
            .matching()
            .filter(|card| !card.window.carried)
            .map(|card| (card.window.id, card.window.size))
            .unzip();
        let mut slots = ids
            .into_iter()
            .zip(layout::mosaic(&sizes, room))
            .collect::<Vec<_>>();
        mosaic.in_mosaic = slots.len();
        slots.extend(
            drawer
                .iter()
                .filter(|thumbnail| mosaic.matching().any(|card| card.window.id == thumbnail.id))
                .map(|thumbnail| (thumbnail.id, thumbnail.slot)),
        );
        mosaic.slots = slots;
        for card in &mut mosaic.cards {
            let slot = mosaic
                .slots
                .iter()
                .find(|(id, _)| *id == card.window.id)
                .map(|(_, slot)| *slot);
            card.fade
                .go_to(if slot.is_some() { 1.0 } else { 0.0 }, motion, now);
            if card.window.carried {
                let at = drawer.iter().find(|at| at.id == card.window.id);
                if let Some(at) = at {
                    card.glide = RectGlide::resting(at.rect);
                }
            } else if let Some(slot) = slot {
                let grown = mosaic.selected == Some(card.window.id);
                card.glide.go_to(
                    if grown { scaled(slot, EMPHASIS) } else { slot },
                    motion,
                    now,
                );
            }
        }
        if let Some(shade) = self.shades.get_mut(&mosaic.output) {
            shade.choice = mosaic.choice();
            shade.area = room.area;
            let back = if mosaic.in_bar { 1.0 } else { 0.0 };
            shade.stepped_back.go_to(back, motion, now);
            let typed = shade.search.text() != mosaic.search.text();
            shade.search.clone_from(&mosaic.search);
            if typed {
                shade.typed_at = now;
                shade.swell.go_to(1.0, motion, now);
            } else if now.saturating_sub(shade.typed_at) >= swelled {
                shade.swell.go_to(0.0, motion, now);
            }
            shade.found = mosaic.slots.len();
            shade.total = mosaic.cards.len();
            if shade.found == 0 {
                shade.missed = mosaic.search.text().to_string();
            }
            let nothing = if shade.found == 0 { 1.0 } else { 0.0 };
            shade.nothing.go_to(nothing, motion, now);
        }
    }

    /// Whether anything still moves. Drops what is done.
    pub(crate) fn tick(&mut self, output: &str, now: Duration) -> bool {
        let moving = |card: &Card| !card.glide.finished(now) || !card.fade.finished(now);
        let animating = self.leaving.iter().any(|leaving| leaving.output == output)
            || self.shades.get(output).is_some_and(|shade| {
                !shade.fade.finished(now)
                    || shade.fade.target == 0.0
                    || !shade.nothing.finished(now)
                    || !shade.stepped_back.finished(now)
                    || !shade.swell.finished(now)
                    || shade.swell.target > 0.0
            })
            || self
                .open
                .as_ref()
                .is_some_and(|mosaic| mosaic.output == output && mosaic.cards.iter().any(moving));
        self.leaving.retain(|leaving| moving(&leaving.card));
        self.shades
            .retain(|_, shade| shade.fade.target > 0.0 || !shade.fade.finished(now));
        animating
    }

    pub(crate) fn forget_output(&mut self, output: &str) {
        if self.output() == Some(output) {
            self.open = None;
        }
        self.leaving.retain(|leaving| leaving.output != output);
        self.shades.remove(output);
    }

    /// Whether any of it is on a monitor.
    pub(crate) fn visible(&self, output: &str) -> bool {
        self.shades.contains_key(output)
            || self.leaving.iter().any(|leaving| leaving.output == output)
    }

    /// How strongly the desktop is covered, and the line above the mosaic.
    pub(crate) fn shade(&self, output: &str, now: Duration) -> Option<(f32, Line<'_>)> {
        let shade = self.shades.get(output)?;
        Some((
            shade.fade.at(now),
            Line {
                area: shade.area,
                query: shade.search.text(),
                search: &shade.search,
                bar: &shade.bar,
                choice: shade.choice,
                found: shade.found,
                total: shade.total,
                swell: shade.swell.unbounded(now),
                nothing: shade.nothing.at(now),
                missed: &shade.missed,
            },
        ))
    }

    /// What to draw on a monitor, front to back.
    pub(crate) fn pictures(&self, output: &str, now: Duration) -> Vec<Picture<'_>> {
        let selected = self.selected();
        let picture = |card, selected| Card::picture(card, selected, now);
        let mut pictures = Vec::new();
        let leaving = |landing: bool| {
            self.leaving
                .iter()
                .filter(move |leaving| leaving.output == output && leaving.landing == landing)
        };
        pictures.extend(leaving(true).map(|leaving| picture(&leaving.card, false)));
        if let Some(mosaic) = self.open.as_ref().filter(|mosaic| mosaic.output == output) {
            let is_selected = |card: &&Card| Some(card.window.id) == selected;
            pictures.extend(
                mosaic
                    .cards
                    .iter()
                    .filter(is_selected)
                    .filter(|card| !card.window.carried)
                    .map(|card| Picture {
                        stepped_back: self.stepped_back(now),
                        ..picture(card, true)
                    }),
            );
            pictures.extend(
                mosaic
                    .cards
                    .iter()
                    .filter(|card| !is_selected(card) && !card.window.carried)
                    .map(|card| picture(card, false)),
            );
        }
        pictures.extend(
            leaving(false)
                .filter(|leaving| !leaving.card.window.carried)
                .map(|leaving| picture(&leaving.card, false)),
        );
        pictures.retain(|picture| picture.alpha > 0.0);
        pictures
    }

    /// How the drawer shows one of its windows now, if that is any different.
    pub(crate) fn in_drawer(&self, id: WindowId, now: Duration) -> Option<DrawerLook> {
        let open = self.open.iter().flat_map(|mosaic| &mosaic.cards);
        let leaving = self
            .leaving
            .iter()
            .filter(|leaving| !leaving.landing)
            .map(|leaving| &leaving.card);
        let card = open
            .chain(leaving)
            .find(|card| card.window.carried && card.window.id == id)?;
        Some(DrawerLook {
            matches: card.fade.at(now),
            marked: self.is_open() && card.marked.is_some(),
            stepped_back: self.stepped_back(now),
        })
    }

    pub(crate) fn rect(&self, id: WindowId, now: Duration) -> Option<Rect> {
        let mosaic = self.open.as_ref()?;
        mosaic
            .cards
            .iter()
            .find(|card| card.window.id == id)
            .map(|card| card.glide.rect_at(now))
    }

    /// Whether the keys are for the search instead of the windows.
    #[cfg(test)]
    pub(crate) fn in_bar(&self) -> bool {
        self.open.as_ref().is_some_and(|mosaic| mosaic.in_bar)
    }

    pub(crate) fn selected(&self) -> Option<WindowId> {
        self.open.as_ref()?.selected
    }

    pub(crate) fn selected_title(&self) -> Option<&str> {
        let mosaic = self.open.as_ref()?;
        mosaic
            .cards
            .iter()
            .find(|card| Some(card.window.id) == mosaic.selected)
            .map(|card| card.window.title.as_str())
    }

    /// The picture at a place on the mosaic's monitor.
    pub(crate) fn hit(&self, point: Point<f64, Physical>) -> Option<WindowId> {
        let mosaic = self.open.as_ref()?;
        let point = point.to_i32_floor();
        mosaic
            .slots
            .iter()
            .find(|(_, slot)| slot.contains(point))
            .map(|(id, _)| *id)
    }

    pub(crate) fn select(&mut self, id: WindowId) -> bool {
        let Some(mosaic) = self.open.as_mut() else {
            return false;
        };
        let changed = mosaic.selected != Some(id);
        mosaic.passed_over &= !changed;
        mosaic.selected = Some(id);
        changed
    }

    /// The windows to act on: the marked ones in that order, and then the
    /// selected one, unless it was just unmarked.
    pub(crate) fn chosen(&self) -> Vec<WindowId> {
        let chosen = self.open.iter().flat_map(Mosaic::chosen);
        chosen.map(|card| card.window.id).collect()
    }

    pub(crate) fn edit(&mut self, edit: Edit) {
        if let Some(mosaic) = self.open.as_mut() {
            let before = mosaic.search.text().to_string();
            mosaic.search.edit(edit);
            if mosaic.search.text() != before {
                mosaic.select_first();
            }
            // Without text there is nothing to edit, so the keys go back to the
            // windows.
            mosaic.in_bar = !mosaic.search.text().is_empty();
        }
    }

    /// Space types in the search, and marks among the windows.
    pub(crate) fn space(&mut self) {
        if self.open.as_ref().is_some_and(|mosaic| mosaic.in_bar) {
            self.edit(Edit::Insert(" ".into()));
        } else {
            self.mark();
        }
    }

    fn stepped_back(&self, now: Duration) -> f32 {
        let shade = self.output().and_then(|output| self.shades.get(output));
        shade.map_or(0.0, |shade| shade.stepped_back.at(now))
    }

    /// The mouse was pressed at a place on the mosaic's monitor. Returns whether
    /// that was on the search, where it moves the caret and starts selecting.
    pub(crate) fn press_bar(&mut self, point: Point<f64, Physical>) -> bool {
        let Some(at) = self.bar_at(point, true) else {
            return false;
        };
        if let Some(mosaic) = self.open.as_mut() {
            mosaic.search.edit(Edit::Move(Reach::At(at), false));
            mosaic.in_bar = true;
            mosaic.dragging = true;
        }
        true
    }

    /// Select up to the mouse. Returns whether it is selecting text.
    pub(crate) fn drag_bar(&mut self, point: Point<f64, Physical>) -> bool {
        let at = self.bar_at(point, false);
        let Some(mosaic) = self.open.as_mut().filter(|mosaic| mosaic.dragging) else {
            return false;
        };
        if let Some(at) = at {
            mosaic.search.edit(Edit::Move(Reach::At(at), true));
        }
        true
    }

    pub(crate) fn release_bar(&mut self) {
        if let Some(mosaic) = self.open.as_mut() {
            mosaic.dragging = false;
        }
    }

    /// The place in the search at a point, or only if the point is on the field.
    fn bar_at(&self, point: Point<f64, Physical>, inside: bool) -> Option<usize> {
        let bar = self.shades.get(self.output()?)?.bar.borrow();
        (!inside || bar.rect.to_f64().contains(point)).then(|| bar.nearest(point.x))
    }

    /// An arrow key. In the search it moves the caret, and down leads to the
    /// windows. There it selects, and up from the top leads to the search.
    pub(crate) fn go(&mut self, direction: Direction) {
        let Some(mosaic) = self.open.as_mut() else {
            return;
        };
        if mosaic.in_bar {
            let reach = match direction {
                Direction::Up => return,
                Direction::Down => None,
                _ if mosaic.search.text().is_empty() => None,
                Direction::Left => Some(Reach::Back),
                Direction::Right => Some(Reach::Forward),
            };
            if let Some(reach) = reach {
                mosaic.search.edit(Edit::Move(reach, false));
                return;
            }
            // With no window to go to, it stays where it can be changed.
            mosaic.in_bar = mosaic.selected.is_none();
            if direction == Direction::Down {
                return;
            }
        }
        let rects = mosaic
            .slots
            .iter()
            .map(|(_, slot)| *slot)
            .collect::<Vec<_>>();
        let (pictures, drawer) = rects.split_at(mosaic.in_mosaic);
        // A drawer beside the pictures is reached sideways only. Up leads to the
        // search there.
        let left = pictures.iter().map(|rect| rect.loc.x).min();
        let right = pictures.iter().map(|rect| rect.loc.x + rect.size.w).max();
        let above = drawer.iter().all(|slot| {
            left.is_none_or(|left| slot.loc.x + slot.size.w > left)
                && right.is_none_or(|right| slot.loc.x < right)
        });
        let across = direction != Direction::Up || above;
        let next = mosaic
            .slots
            .iter()
            .position(|(id, _)| Some(*id) == mosaic.selected)
            .and_then(|from| {
                let near = |among: &[Rect]| layout::beyond(rects[from], among, direction);
                let in_drawer = || near(drawer).map(|index| index + pictures.len());
                if from >= pictures.len() {
                    // Along the drawer, or out of it.
                    in_drawer().or_else(|| near(pictures).filter(|_| across))
                } else if near(pictures).is_none() {
                    // The drawer comes after the last picture on its side.
                    in_drawer()
                        .filter(|_| across)
                        .or_else(|| layout::neighbour(pictures, from, direction))
                } else {
                    layout::neighbour(pictures, from, direction)
                }
            });
        if let Some(next) = next {
            mosaic.selected = Some(mosaic.slots[next].0);
            mosaic.passed_over = false;
        } else if direction == Direction::Up {
            mosaic.in_bar = true;
        }
    }

    /// Mark the selected window to come with others, or take the mark off.
    /// What was typed stays, but typing on starts a new search.
    pub(crate) fn mark(&mut self) {
        let Some(mosaic) = self.open.as_mut() else {
            return;
        };
        let order = mosaic.marks;
        let Some(card) = mosaic
            .cards
            .iter_mut()
            .find(|card| Some(card.window.id) == mosaic.selected)
        else {
            return;
        };
        card.marked = match card.marked {
            Some(_) => None,
            None => Some(order),
        };
        mosaic.passed_over = card.marked.is_none();
        mosaic.marks += 1;
        mosaic.search.edit(Edit::SelectAll);
    }
}

/// Windows whose pictures are on a monitor.
pub(crate) fn seen<'a>(
    state: &BrowseState,
    windows: &'a crate::window::records::WindowRecords,
    output: &str,
    now: Duration,
) -> Vec<&'a smithay::desktop::Window> {
    state
        .pictures(output, now)
        .iter()
        .flat_map(|picture| &picture.window.members)
        .filter_map(|id| Some(&windows.record(*id)?.window))
        .collect()
}

#[cfg(test)]
mod tests;
