//! Which workspaces are tiled, and what their tiles go back to.

use std::collections::{HashMap, HashSet};

use halley_core::field::WindowId;
use halley_core::tiling::Layout;
use halley_core::workspace::WorkspaceNumber;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle, Size};

use super::records::Behind;

/// One workspace of one monitor.
pub type Place = (String, WorkspaceNumber);

/// How many changes to the tiles of a workspace can be undone.
const MOST_UNDONE: usize = 50;

/// What brought a new layout about.
#[derive(Clone, Debug)]
pub enum Change {
    /// A window came or went. What was before does not fit the windows any more.
    Windows,
    /// The user moved tiles about.
    Moved,
    /// The user resized a tile a step. Steps in a row are undone together.
    Resized(WindowId),
    /// The user is dragging a gap, and this was before.
    Dragged(Layout),
}

/// The layouts the user can go back to.
#[derive(Clone, Debug, Default)]
struct Past {
    layouts: Vec<Layout>,
    /// The tile that was resized last, if nothing else changed since.
    resized: Option<WindowId>,
}

impl Past {
    fn add(&mut self, now: &Layout, change: Change) {
        let resized = match change {
            Change::Resized(id) => Some(id),
            _ => None,
        };
        let again = resized.is_some() && self.resized == resized;
        self.resized = resized;
        let before = match change {
            Change::Windows => {
                self.layouts.clear();
                return;
            }
            Change::Dragged(before) => before,
            Change::Moved | Change::Resized(_) => now.clone(),
        };
        if again || self.layouts.last() == Some(&before) {
            return;
        }
        if self.layouts.len() == MOST_UNDONE {
            self.layouts.remove(0);
        }
        self.layouts.push(before);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Tiling {
    /// The middle of the monitor's part of the Field that the tiles fill, from
    /// its top-left corner.
    pub middle: Point<f64, Logical>,
    /// How far the view was zoomed in before.
    pub zoom: f32,
    /// Whether there was a window here since tiling was turned on.
    pub used: bool,
    pub layout: Layout,
    past: Past,
    /// Where each app was last put. A tile missing here is still to be placed.
    pub placed: HashMap<WindowId, Rectangle<i32, Logical>>,
}

impl Tiling {
    pub fn change(&mut self, layout: Layout, change: Change) {
        self.past.add(&self.layout, change);
        self.layout = layout;
    }

    /// Go back to how the tiles were before the last change. Returns whether
    /// there was one.
    pub fn undo(&mut self) -> bool {
        self.past.resized = None;
        while let Some(before) = self.past.layouts.pop() {
            // A gap can be dragged back to where it was.
            if before != self.layout {
                self.layout = before;
                return true;
            }
        }
        false
    }
}

/// How far a window may be from where it was put and still count as there.
const SAME_SPOT: i32 = 2;

/// The tiles of a workspace whose tiling was turned off, for when it is turned on
/// again.
#[derive(Clone, Debug)]
pub struct Kept {
    pub tiling: Tiling,
    /// Every window that was there, tile or not.
    pub windows: HashSet<WindowId>,
    /// Those behind the tiles, the last one last.
    pub behind: Vec<(WindowId, Behind)>,
    /// Where the tiles went to float.
    pub spots: HashMap<WindowId, Point<i32, Logical>>,
}

impl Kept {
    /// Whether the same windows are there and the user has not moved one that was
    /// a tile.
    pub fn still_holds(
        &self,
        windows: &HashSet<WindowId>,
        spot: impl Fn(WindowId) -> Option<Point<i32, Logical>>,
    ) -> bool {
        *windows == self.windows
            && self.spots.iter().all(|(id, was)| {
                spot(*id).is_some_and(|now| {
                    (now.x - was.x).abs() <= SAME_SPOT && (now.y - was.y).abs() <= SAME_SPOT
                })
            })
    }
}

/// What a window was like before it became a tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Floating {
    pub size: Size<i32, Logical>,
    /// Where it floated, from the monitor's top-left corner in the Field.
    /// `None` for a window that opened as a tile.
    pub spot: Option<(Place, Point<i32, Logical>)>,
}

/// The frame a window that opened as a tile gets once it floats: a share of the
/// monitor, but no smaller than its app accepts.
pub fn first_frame(
    monitor: Size<i32, Logical>,
    share: f32,
    least: (i32, i32),
) -> Size<i32, Logical> {
    let length = |whole: i32, least: i32| ((whole as f32 * share).round() as i32).max(least);
    (length(monitor.w, least.0), length(monitor.h, least.1)).into()
}

/// Where a frame goes that takes the place of a tile: around the same middle,
/// but inside `area`, its top left corner first if it does not fit.
pub fn in_place_of(
    tile: Rectangle<i32, Logical>,
    size: Size<i32, Logical>,
    area: Rectangle<i32, Logical>,
) -> Rectangle<i32, Logical> {
    let along = |tile: i32, length: i32, size: i32, start: i32, room: i32| {
        (tile + (length - size) / 2)
            .min(start + room - size)
            .max(start)
    };
    let loc = (
        along(tile.loc.x, tile.size.w, size.w, area.loc.x, area.size.w),
        along(tile.loc.y, tile.size.h, size.h, area.loc.y, area.size.h),
    );
    Rectangle::new(loc.into(), size)
}

#[derive(Debug, Default)]
pub struct Tilings {
    tilings: HashMap<Place, Tiling>,
    floating: HashMap<WindowId, Floating>,
    /// The layout each window was last taken out of.
    left: HashMap<WindowId, (Place, Layout)>,
    kept: HashMap<Place, Kept>,
    /// New windows whose app was told the size of a tile.
    pub offered: HashSet<WlSurface>,
    /// Windows that opened as tiles and whose app still draws them bigger.
    pub too_big: HashSet<WindowId>,
}

impl Tilings {
    pub fn is_empty(&self) -> bool {
        self.tilings.is_empty()
    }

    /// Whether no window is a tile or still to become what it was before.
    pub fn at_rest(&self) -> bool {
        self.tilings.is_empty() && self.floating.is_empty()
    }

    /// The place whose tiles include a window, wherever the window is.
    pub fn holding(&self, id: WindowId) -> Option<Place> {
        self.tilings
            .iter()
            .find_map(|(place, tiling)| tiling.layout.contains(id).then(|| place.clone()))
    }

    pub fn get(&self, place: &Place) -> Option<&Tiling> {
        self.tilings.get(place)
    }

    pub fn get_mut(&mut self, place: &Place) -> Option<&mut Tiling> {
        self.tilings.get_mut(place)
    }

    pub fn start(&mut self, place: Place, middle: Point<f64, Logical>, zoom: f32, layout: Layout) {
        self.tilings.insert(
            place,
            Tiling {
                middle,
                zoom,
                used: false,
                layout,
                past: Past::default(),
                placed: HashMap::new(),
            },
        );
    }

    pub fn stop(&mut self, place: &Place) -> Option<Tiling> {
        self.left.retain(|_, (known, _)| known != place);
        self.tilings.remove(place)
    }

    pub fn keep(&mut self, place: Place, kept: Kept) {
        self.kept.insert(place, kept);
    }

    pub fn take_kept(&mut self, place: &Place) -> Option<Kept> {
        self.kept.remove(place)
    }

    /// Start with the tiles that were there before, and what can be undone.
    pub fn resume(&mut self, place: Place, middle: Point<f64, Logical>, zoom: f32, was: Tiling) {
        self.tilings.insert(
            place,
            Tiling {
                middle,
                zoom,
                used: false,
                placed: HashMap::new(),
                ..was
            },
        );
    }

    /// Take a tile out, remembering the layout it was in.
    pub fn take_out(&mut self, place: &Place, id: WindowId) {
        let Some(tiling) = self.tilings.get_mut(place) else {
            return;
        };
        if !tiling.layout.contains(id) {
            return;
        }
        let next = tiling.layout.without(id);
        let before = tiling.layout.clone();
        tiling.change(next, Change::Windows);
        tiling.placed.remove(&id);
        self.left.insert(id, (place.clone(), before));
    }

    /// The layout a window left, if nothing else there has changed since.
    pub fn way_back(&self, place: &Place, id: WindowId) -> Option<Layout> {
        let (from, before) = self.left.get(&id)?;
        let now = &self.tilings.get(place)?.layout;
        (from == place && before.without(id) == *now).then(|| before.clone())
    }

    /// Remember what a window was like, unless it is known from before.
    pub fn remember(&mut self, id: WindowId, floating: Floating) {
        self.floating.entry(id).or_insert(floating);
    }

    pub fn floating(&self, id: WindowId) -> Option<&Floating> {
        self.floating.get(&id)
    }

    pub fn take_floating(&mut self, id: WindowId) -> Option<Floating> {
        self.floating.remove(&id)
    }

    pub fn forget(&mut self, id: WindowId) {
        self.floating.remove(&id);
        self.left.remove(&id);
        self.too_big.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_core::tiling::{Frame, Room, Side};

    #[test]
    fn a_window_that_opened_as_a_tile_floats_at_a_share_of_the_monitor() {
        let monitor = Size::from((2000, 1000));
        assert_eq!(first_frame(monitor, 0.6, (100, 100)), (1200, 600).into());
        assert_eq!(first_frame(monitor, 0.6, (100, 700)), (1200, 700).into());
    }

    #[test]
    fn a_floating_window_takes_the_place_of_its_tile_in_view() {
        let area = Rectangle::new((10, 40).into(), (1980, 950).into());
        let size = Size::from((1200, 600));
        let at = |tile: Rectangle<i32, Logical>| in_place_of(tile, size, area).loc;
        assert_eq!(at(area), (400, 215).into());
        // A small tile in a corner would leave the titlebar out of view.
        let corner = Rectangle::new((1500, 40).into(), (490, 300).into());
        assert_eq!(at(corner), (790, 40).into());
        let huge = in_place_of(area, (3000, 2000).into(), area);
        assert_eq!(huge.loc, area.loc);
    }

    fn three_tiles() -> (Room, Layout) {
        let room = Room {
            area: Frame {
                x: 0,
                y: 0,
                w: 1600,
                h: 900,
            },
            smallest: (100, 100),
            ..Room::default()
        };
        let layout = (1..=3).fold(Layout::default(), |layout, new| {
            layout.with(WindowId::new(new), None, &room, 6).unwrap()
        });
        (room, layout)
    }

    #[test]
    fn changes_are_undone_one_by_one_until_a_window_comes_or_goes() {
        let id = WindowId::new;
        let (room, start) = three_tiles();
        let place = ("DP-1".to_string(), WorkspaceNumber::FIRST);
        let mut tilings = Tilings::default();
        tilings.start(place.clone(), Point::default(), 1.0, start.clone());
        let tiling = tilings.get_mut(&place).unwrap();
        assert!(!tiling.undo());

        let swapped = start.swapped(id(1), id(2));
        tiling.change(swapped.clone(), Change::Moved);
        // Steps in a row are one change.
        let mut wider = swapped.clone();
        for _ in 0..3 {
            wider = wider.gap_moved(id(2), Side::Right, 20, &room);
            tiling.change(wider.clone(), Change::Resized(id(2)));
        }
        // So is a whole drag.
        for travel in [10, 30, 60] {
            let dragged = wider.gap_moved(id(2), Side::Right, travel, &room);
            tiling.change(dragged, Change::Dragged(wider.clone()));
        }
        for before in [&wider, &swapped, &start] {
            assert!(tiling.undo());
            assert_eq!(tiling.layout, *before);
        }
        assert!(!tiling.undo());

        // A gap that ended up where it was is nothing to undo.
        tiling.change(swapped.clone(), Change::Moved);
        tiling.change(swapped.clone(), Change::Dragged(swapped));
        assert!(tiling.undo());
        assert_eq!(tiling.layout, start);

        tiling.change(start.swapped(id(1), id(3)), Change::Moved);
        tilings.take_out(&place, id(1));
        assert!(!tilings.get_mut(&place).unwrap().undo());
    }

    #[test]
    fn a_layout_is_kept_until_a_window_comes_goes_or_moves() {
        let id = WindowId::new;
        let (_, layout) = three_tiles();
        let windows = HashSet::from([1, 2, 3, 4].map(id));
        let at = |x| Point::from((x, 50));
        let kept = Kept {
            tiling: Tiling {
                layout,
                ..Tiling::default()
            },
            windows: windows.clone(),
            behind: Vec::new(),
            spots: HashMap::from([(id(1), at(10)), (id(2), at(400))]),
        };
        let spots = |second| move |tile| Some(at(if tile == id(1) { 10 } else { second }));
        assert!(kept.still_holds(&windows, spots(400)));
        assert!(!kept.still_holds(&windows, spots(440)), "one was moved");
        assert!(!kept.still_holds(&windows, |_| None));
        let fewer = HashSet::from([1, 2, 3].map(id));
        assert!(!kept.still_holds(&fewer, spots(400)));
        let more = HashSet::from([1, 2, 3, 4, 5].map(id));
        assert!(!kept.still_holds(&more, spots(400)));
    }

    #[test]
    fn a_window_finds_its_way_back_until_something_changes() {
        let id = WindowId::new;
        let place = ("DP-1".to_string(), WorkspaceNumber::FIRST);
        let (_, layout) = three_tiles();
        let mut tilings = Tilings::default();
        tilings.start(place.clone(), Point::default(), 1.0, layout.clone());

        tilings.take_out(&place, id(1));
        assert_eq!(tilings.way_back(&place, id(1)), Some(layout));
        tilings.take_out(&place, id(2));
        assert_eq!(tilings.way_back(&place, id(1)), None);
        assert!(tilings.way_back(&place, id(2)).is_some());
        let elsewhere = ("DP-2".to_string(), WorkspaceNumber::FIRST);
        assert_eq!(tilings.way_back(&elsewhere, id(2)), None);
        tilings.stop(&place);
        assert_eq!(tilings.way_back(&place, id(2)), None);
    }
}
