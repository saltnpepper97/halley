//! Which windows are joined, and where.

use halley_core::field::WindowId;
use halley_core::join::{Frame, Join};
use smithay::utils::{Logical, Size};

/// Windows with the size each had before it was joined.
pub type SizesBefore = Vec<(WindowId, Size<i32, Logical>)>;

#[derive(Debug)]
struct Pair {
    join: Join,
    /// Where the pair goes back to, while it is maximized.
    floating: Option<Frame>,
    /// Each window's own size from before it was joined.
    before: SizesBefore,
}

#[derive(Debug, Default)]
pub struct Joins {
    pairs: Vec<Pair>,
}

impl Joins {
    fn pair(&self, id: WindowId) -> Option<&Pair> {
        self.pairs.iter().find(|pair| pair.join.contains(id))
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    pub fn of(&self, id: WindowId) -> Option<Join> {
        self.pair(id).map(|pair| pair.join)
    }

    pub fn partner(&self, id: WindowId) -> Option<WindowId> {
        self.of(id)?.partner(id)
    }

    /// The rectangle a maximized pair goes back to.
    pub fn floating(&self, id: WindowId) -> Option<Frame> {
        self.pair(id)?.floating
    }

    pub fn set_floating(&mut self, id: WindowId, floating: Option<Frame>) {
        if let Some(pair) = self.pairs.iter_mut().find(|pair| pair.join.contains(id)) {
            pair.floating = floating;
        }
    }

    /// Join two windows. A window is only ever in one join, so any other join
    /// of either ends.
    pub fn add(&mut self, join: Join, before: SizesBefore) {
        for member in join.members() {
            self.remove(member);
        }
        self.pairs.push(Pair {
            join,
            floating: None,
            before,
        });
    }

    /// Change how two joined windows are placed.
    pub fn set(&mut self, join: Join) {
        let [first, second] = join.members();
        if let Some(pair) = self
            .pairs
            .iter_mut()
            .find(|pair| pair.join.contains(first) && pair.join.contains(second))
        {
            pair.join = join;
        }
    }

    /// End a join. Returns it with the sizes its windows had before.
    pub fn remove(&mut self, id: WindowId) -> Option<(Join, SizesBefore)> {
        let index = self.pairs.iter().position(|pair| pair.join.contains(id))?;
        let pair = self.pairs.swap_remove(index);
        Some((pair.join, pair.before))
    }

    pub fn first_members(&self) -> Vec<WindowId> {
        self.pairs
            .iter()
            .map(|pair| pair.join.members()[0])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use halley_core::join::{Frame, Limits, Side};

    fn join(a: u64, b: u64) -> Join {
        let frame = Frame {
            x: 0,
            y: 0,
            w: 100,
            h: 100,
        };
        Join::attach(
            (WindowId::new(a), frame),
            (WindowId::new(b), frame),
            Side::Right,
            8,
            [Limits::default(); 2],
        )
        .unwrap()
    }

    #[test]
    fn a_window_is_only_in_one_join() {
        let id = WindowId::new;
        let mut joins = Joins::default();
        joins.add(join(1, 2), Vec::new());
        joins.add(join(3, 4), Vec::new());
        assert_eq!(joins.partner(id(1)), Some(id(2)));
        joins.set(join(2, 3));
        assert_eq!(joins.partner(id(1)), Some(id(2)), "not a join yet");
        joins.add(join(2, 3), Vec::new());
        assert_eq!(joins.of(id(1)), None);
        assert_eq!(joins.of(id(4)), None);
        assert_eq!(joins.partner(id(3)), Some(id(2)));
        assert!(joins.remove(id(2)).is_some());
        assert!(joins.pairs.is_empty());
    }
}
