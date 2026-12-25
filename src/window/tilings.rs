//! Which workspaces are tiled, and what their tiles go back to.

use std::collections::{HashMap, HashSet};

use halley_core::field::WindowId;
use halley_core::tiling::Layout;
use halley_core::workspace::WorkspaceNumber;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle, Size};

/// One workspace of one monitor.
pub type Place = (String, WorkspaceNumber);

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
    /// Where each app was last put. A tile missing here is still to be placed.
    pub placed: HashMap<WindowId, Rectangle<i32, Logical>>,
}

/// What a window was like before it became a tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Floating {
    /// `None` for a window that opened as a tile: its app decides.
    pub size: Option<Size<i32, Logical>>,
    /// Where it floated, from the monitor's top-left corner in the Field.
    pub spot: Option<(Place, Point<i32, Logical>)>,
}

#[derive(Debug, Default)]
pub struct Tilings {
    tilings: HashMap<Place, Tiling>,
    floating: HashMap<WindowId, Floating>,
    /// The layout each window was last taken out of.
    left: HashMap<WindowId, (Place, Layout)>,
    /// New windows whose app was told the size of a tile.
    pub offered: HashSet<WlSurface>,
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
                placed: HashMap::new(),
            },
        );
    }

    pub fn stop(&mut self, place: &Place) -> Option<Tiling> {
        self.left.retain(|_, (known, _)| known != place);
        self.tilings.remove(place)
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
        let before = std::mem::replace(&mut tiling.layout, next);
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_core::tiling::{Frame, Limits, Room};

    #[test]
    fn a_window_finds_its_way_back_until_something_changes() {
        let room = Room {
            area: Frame {
                x: 0,
                y: 0,
                w: 1600,
                h: 900,
            },
            ..Room::default()
        };
        let limits = Limits {
            most: 6,
            smallest: (100, 100),
        };
        let id = WindowId::new;
        let place = ("DP-1".to_string(), WorkspaceNumber::FIRST);
        let layout = (1..=3).fold(Layout::default(), |layout, new| {
            layout.with(id(new), None, &room, limits).unwrap()
        });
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
