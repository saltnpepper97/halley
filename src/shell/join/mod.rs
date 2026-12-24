//! Choosing a window to join to the focused one.
//!
//! The focused window is the anchor. A letter or the pointer picks another
//! window, and an arrow key or a short drag picks the side of the anchor it
//! goes to. Letters, the pointer and arrows all work on the same choice, so
//! they can be mixed. Nothing on the desktop changes until a side is picked.

use halley_core::field::WindowId;
use halley_core::join::Side;
use smithay::utils::{Physical, Point, Rectangle};

mod hints;
pub(crate) mod spot;

/// Pointer travel, in pixels, that counts as choosing with it.
const POINTER_TRAVEL: f64 = 4.0;

/// A window that can be joined to the anchor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Candidate {
    pub id: WindowId,
    /// Where its letters go: the middle of a part that shows, in the monitor's
    /// pixels.
    pub spot: Point<i32, Physical>,
    /// The letters that pick it.
    pub hint: String,
}

/// A window as it shows on the monitor. A dialog stands for its main window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Window {
    pub id: WindowId,
    pub rect: LocalRect,
    /// Part of the choice, so not dimmed: the anchor and what can join it.
    pub light: bool,
    pub main: bool,
}

/// The monitor's windows, from front to back.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct View {
    pub screen: LocalRect,
    /// The part without panels, where letters can go.
    pub usable: LocalRect,
    pub windows: Vec<Window>,
    /// The least room letters need.
    pub room: (i32, i32),
}

impl View {
    fn at(&self, point: Point<f64, Physical>) -> Option<WindowId> {
        self.windows
            .iter()
            .find(|window| window.rect.to_f64().contains(point))
            .map(|window| window.id)
    }

    pub fn rect(&self, id: WindowId) -> Option<LocalRect> {
        self.windows
            .iter()
            .find(|window| window.id == id && window.main)
            .map(|window| window.rect)
    }
}

/// A press on a candidate, and the side it has been dragged towards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Drag {
    pub from: Point<f64, Physical>,
    pub side: Option<Side>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Choosing {
    pub output: String,
    pub anchor: WindowId,
    pub candidates: Vec<Candidate>,
    /// Letters typed so far, while they still fit several windows.
    pub typed: String,
    pub partner: Option<WindowId>,
    /// The partner was picked by its letters, so letters are done.
    pub settled: bool,
    pub drag: Option<Drag>,
    pub view: View,
    /// Where the pointer was when it last had no say.
    pointer: Point<f64, Physical>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Letter(char),
    Side(Side),
    Back,
    Cancel,
}

/// What a key or button leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Stay,
    Cancel,
    Join { partner: WindowId, side: Side },
}

#[derive(Debug, Default)]
pub(crate) struct JoinState {
    /// The window whose divider the mouse is on or drags.
    pub hovered: Option<WindowId>,
    /// Where that divider's handle is on the monitor being drawn.
    pub handle: Option<LocalRect>,
    choosing: Option<Choosing>,
}

impl JoinState {
    pub fn is_open(&self) -> bool {
        self.choosing.is_some()
    }

    pub fn choosing(&self) -> Option<&Choosing> {
        self.choosing.as_ref()
    }

    pub fn choosing_mut(&mut self) -> Option<&mut Choosing> {
        self.choosing.as_mut()
    }

    pub fn open(&mut self, choosing: Choosing) {
        self.choosing = Some(choosing);
    }

    pub fn close(&mut self) -> Option<Choosing> {
        self.choosing.take()
    }
}

impl Choosing {
    /// `windows` are the ones that can be chosen, with where each shows, from
    /// left to right.
    pub fn new(
        output: String,
        anchor: WindowId,
        windows: Vec<(WindowId, Point<i32, Physical>)>,
        letters: &str,
        without: &[char],
        pointer: Point<f64, Physical>,
        view: View,
    ) -> Self {
        let hints = hints::hints(letters, without, windows.len());
        Self {
            output,
            anchor,
            candidates: windows
                .into_iter()
                .zip(hints)
                .map(|((id, spot), hint)| Candidate { id, spot, hint })
                .collect(),
            typed: String::new(),
            partner: None,
            settled: false,
            drag: None,
            view,
            pointer,
        }
    }

    pub fn key(&mut self, key: Key) -> Step {
        match key {
            Key::Cancel => return Step::Cancel,
            Key::Back => {
                if self.typed.pop().is_none() {
                    self.partner = None;
                    self.settled = false;
                }
                self.drag = None;
            }
            Key::Side(side) => {
                if let Some(partner) = self.partner {
                    return Step::Join { partner, side };
                }
            }
            Key::Letter(letter) => self.letter(letter),
        }
        Step::Stay
    }

    fn letter(&mut self, letter: char) {
        if self.settled {
            return;
        }
        let typed = format!("{}{letter}", self.typed);
        let mut fitting = self
            .candidates
            .iter()
            .filter(|candidate| candidate.hint.starts_with(&typed));
        let Some(first) = fitting.next() else {
            return;
        };
        if first.hint == typed {
            self.partner = Some(first.id);
            self.settled = true;
            self.typed.clear();
        } else {
            self.typed = typed;
        }
    }

    /// The pointer moved. One that is only nudged leaves a choice made with
    /// the keyboard alone.
    pub fn point(&mut self, at: Point<f64, Physical>, distance: f64) -> bool {
        if let Some(drag) = &mut self.drag {
            let side = side_towards(at - drag.from, distance);
            return std::mem::replace(&mut drag.side, side) != side;
        }
        let moved = at - self.pointer;
        if moved.x.hypot(moved.y) < POINTER_TRAVEL {
            return false;
        }
        self.pointer = at;
        let over = self.view.at(at).filter(|id| self.is_candidate(*id));
        if over.is_none() && self.settled {
            return false;
        }
        self.settled = false;
        std::mem::replace(&mut self.partner, over) != over
    }

    pub fn press(&mut self, at: Point<f64, Physical>) {
        let Some(id) = self.view.at(at).filter(|id| self.is_candidate(*id)) else {
            return;
        };
        self.partner = Some(id);
        self.settled = true;
        self.typed.clear();
        self.pointer = at;
        self.drag = Some(Drag {
            from: at,
            side: None,
        });
    }

    /// Letting go in the middle only keeps the window chosen.
    pub fn release(&mut self) -> Step {
        let side = self.drag.take().and_then(|drag| drag.side);
        match (self.partner, side) {
            (Some(partner), Some(side)) => Step::Join { partner, side },
            _ => Step::Stay,
        }
    }

    pub fn is_candidate(&self, id: WindowId) -> bool {
        self.candidates.iter().any(|candidate| candidate.id == id)
    }

    pub fn look(&mut self, view: View) {
        self.view = view;
    }

    /// Whether a window stands out: the anchor, and what can still be picked
    /// or is.
    pub fn stands_out(&self, window: &Window) -> bool {
        window.light
            && (window.id == self.anchor
                || self
                    .partner
                    .is_none_or(|partner| partner == window.id || !self.settled))
    }

    /// Whether a window can still be named by what was typed.
    pub fn shows_hint(&self, candidate: &Candidate) -> bool {
        !self.settled && candidate.hint.starts_with(&self.typed)
    }

    /// Forget windows that went away. Returns whether choosing can go on.
    pub fn retain(&mut self, mut alive: impl FnMut(WindowId) -> bool) -> bool {
        self.candidates.retain(|candidate| alive(candidate.id));
        if self
            .partner
            .is_some_and(|partner| !self.is_candidate(partner))
        {
            self.partner = None;
            self.settled = false;
            self.drag = None;
        }
        !self.candidates.is_empty() && alive(self.anchor)
    }
}

/// The side a drag points to, once it is long enough.
fn side_towards(travel: Point<f64, Physical>, distance: f64) -> Option<Side> {
    if travel.x.hypot(travel.y) < distance {
        return None;
    }
    Some(if travel.x.abs() >= travel.y.abs() {
        if travel.x < 0.0 {
            Side::Left
        } else {
            Side::Right
        }
    } else if travel.y < 0.0 {
        Side::Up
    } else {
        Side::Down
    })
}

/// Rectangles in a monitor's pixels.
pub(crate) type LocalRect = Rectangle<i32, Physical>;

#[cfg(test)]
mod tests;
