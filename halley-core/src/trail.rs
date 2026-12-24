use std::collections::{HashMap, HashSet};

use crate::field::WindowId;

/// Stable id for a trail entry (not a WindowId).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrailId(u64);

#[derive(Clone, Debug)]
struct Entry {
    window: WindowId,
    prev: Option<TrailId>,
    next: Option<TrailId>,
}

/// Focus history with browser-like back/forward behavior.
/// - `record(window)` appends and moves the cursor.
/// - If cursor isn't at tail, forward history is dropped.
/// - `forget_window(id)` removes all occurrences and preserves chain.
pub struct Trail {
    next_id: u64,

    head: Option<TrailId>,
    tail: Option<TrailId>,
    cursor: Option<TrailId>,

    entries: HashMap<TrailId, Entry>,

    // Allows O(k) removal of all occurrences of a window.
    by_window: HashMap<WindowId, HashSet<TrailId>>,
}

impl Trail {
    pub fn new() -> Self {
        Self {
            next_id: 1,
            head: None,
            tail: None,
            cursor: None,
            entries: HashMap::new(),
            by_window: HashMap::new(),
        }
    }

    pub fn cursor(&self) -> Option<WindowId> {
        self.cursor
            .and_then(|id| self.entries.get(&id))
            .map(|e| e.window)
    }

    pub fn is_empty(&self) -> bool {
        self.head.is_none()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn entries(&self) -> Vec<WindowId> {
        let mut out = Vec::with_capacity(self.entries.len());
        let mut it = self.head;
        while let Some(id) = it {
            let Some(entry) = self.entries.get(&id) else {
                break;
            };
            out.push(entry.window);
            it = entry.next;
        }
        out
    }

    pub fn cursor_index(&self) -> Option<usize> {
        let cursor = self.cursor?;
        let mut index = 0usize;
        let mut it = self.head;
        while let Some(id) = it {
            if id == cursor {
                return Some(index);
            }
            let Some(entry) = self.entries.get(&id) else {
                break;
            };
            index += 1;
            it = entry.next;
        }
        None
    }

    pub fn window_at_index(&self, index: usize) -> Option<WindowId> {
        let mut current = 0usize;
        let mut it = self.head;
        while let Some(id) = it {
            let entry = self.entries.get(&id)?;
            if current == index {
                return Some(entry.window);
            }
            current += 1;
            it = entry.next;
        }
        None
    }

    pub fn seek_to_index(&mut self, index: usize) -> Option<WindowId> {
        let mut current = 0usize;
        let mut it = self.head;
        while let Some(id) = it {
            let entry = self.entries.get(&id)?;
            if current == index {
                self.cursor = Some(id);
                return Some(entry.window);
            }
            current += 1;
            it = entry.next;
        }
        None
    }

    pub fn seek_to_window(&mut self, window: WindowId) -> bool {
        let mut last_match = None;
        let mut it = self.head;
        while let Some(id) = it {
            let Some(entry) = self.entries.get(&id) else {
                break;
            };
            if entry.window == window {
                last_match = Some(id);
            }
            it = entry.next;
        }
        if let Some(id) = last_match {
            self.cursor = Some(id);
            true
        } else {
            false
        }
    }

    /// Record a focus visit.
    pub fn record(&mut self, window: WindowId) {
        // If we are not at the tail, drop everything after cursor (browser semantics).
        self.drop_forward();

        let id = TrailId(self.next_id);
        self.next_id += 1;

        let entry = Entry {
            window,
            prev: self.tail,
            next: None,
        };

        if let Some(tail_id) = self.tail {
            if let Some(tail) = self.entries.get_mut(&tail_id) {
                tail.next = Some(id);
            }
        } else {
            // first entry
            self.head = Some(id);
        }

        self.tail = Some(id);
        self.cursor = Some(id);

        self.entries.insert(id, entry);
        self.by_window.entry(window).or_default().insert(id);
    }

    /// Step back in history.
    pub fn back(&mut self) -> Option<WindowId> {
        let cur = self.cursor?;
        let prev = self.entries.get(&cur)?.prev?;
        self.cursor = Some(prev);
        self.cursor()
    }

    /// Step forward in history.
    pub fn forward(&mut self) -> Option<WindowId> {
        let cur = self.cursor?;
        let next = self.entries.get(&cur)?.next?;
        self.cursor = Some(next);
        self.cursor()
    }

    pub fn back_wrapping(&mut self) -> Option<WindowId> {
        if let Some(window) = self.back() {
            return Some(window);
        }
        let tail = self.tail?;
        self.cursor = Some(tail);
        self.cursor()
    }

    pub fn forward_wrapping(&mut self) -> Option<WindowId> {
        if let Some(window) = self.forward() {
            return Some(window);
        }
        let head = self.head?;
        self.cursor = Some(head);
        self.cursor()
    }

    pub fn truncate_to(&mut self, max_len: usize) {
        if max_len == 0 {
            self.head = None;
            self.tail = None;
            self.cursor = None;
            self.entries.clear();
            self.by_window.clear();
            return;
        }

        while self.entries.len() > max_len {
            let Some(head) = self.head else {
                break;
            };
            self.remove_entry(head);
        }
    }

    /// Remove all history entries for a given window id.
    pub fn forget_window(&mut self, window: WindowId) {
        if !self.by_window.contains_key(&window) {
            return;
        }

        // Remove occurrences in trail order so cursor repair stays stable.
        let mut ids = Vec::new();
        let mut it = self.head;
        while let Some(id) = it {
            let next = self.entries.get(&id).and_then(|e| e.next);
            if self
                .entries
                .get(&id)
                .is_some_and(|entry| entry.window == window)
            {
                ids.push(id);
            }
            it = next;
        }

        for id in ids {
            self.remove_entry(id);
        }
    }

    fn drop_forward(&mut self) {
        // If no cursor, nothing to drop.
        let Some(cur) = self.cursor else { return };

        // Find the first forward entry
        let next = match self.entries.get(&cur) {
            Some(e) => e.next,
            None => return,
        };

        // Detach forward chain from cursor
        if let Some(e) = self.entries.get_mut(&cur) {
            e.next = None;
        }
        self.tail = Some(cur);

        // Remove every window in the forward chain
        let mut it = next;
        while let Some(id) = it {
            let next_id = self.entries.get(&id).and_then(|e| e.next);
            self.remove_entry(id);
            it = next_id;
        }
    }

    fn remove_entry(&mut self, id: TrailId) {
        let Some(entry) = self.entries.remove(&id) else {
            return;
        };

        // unlink from by_window index
        if let Some(set) = self.by_window.get_mut(&entry.window) {
            set.remove(&id);
            if set.is_empty() {
                self.by_window.remove(&entry.window);
            }
        }

        // splice pointers
        match entry.prev {
            Some(p) => {
                if let Some(pe) = self.entries.get_mut(&p) {
                    pe.next = entry.next;
                }
            }
            None => {
                // removing head
                self.head = entry.next;
            }
        }

        match entry.next {
            Some(n) => {
                if let Some(ne) = self.entries.get_mut(&n) {
                    ne.prev = entry.prev;
                }
            }
            None => {
                // removing tail
                self.tail = entry.prev;
            }
        }

        // cursor policy: if cursor removed, go to prev else next else none
        if self.cursor == Some(id) {
            self.cursor = entry.prev.or(entry.next);
        }

        // if list now empty, clear cursor too
        if self.head.is_none() {
            self.cursor = None;
            self.tail = None;
        }
    }
}

impl Default for Trail {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::WindowId;

    #[test]
    fn record_sets_cursor_and_allows_back_forward() {
        let mut t = Trail::new();
        let a = WindowId::new(1);
        let b = WindowId::new(2);
        let c = WindowId::new(3);

        t.record(a);
        t.record(b);
        t.record(c);

        assert_eq!(t.cursor(), Some(c));
        assert_eq!(t.back(), Some(b));
        assert_eq!(t.back(), Some(a));
        assert_eq!(t.back(), None); // can't go past head
        assert_eq!(t.forward(), Some(b));
        assert_eq!(t.forward(), Some(c));
        assert_eq!(t.forward(), None); // can't go past tail
    }

    #[test]
    fn record_drops_forward_history() {
        let mut t = Trail::new();
        let a = WindowId::new(1);
        let b = WindowId::new(2);
        let c = WindowId::new(3);
        let d = WindowId::new(4);

        t.record(a);
        t.record(b);
        t.record(c);

        // go back to b
        assert_eq!(t.back(), Some(b));

        // record d; this should drop forward (c)
        t.record(d);

        assert_eq!(t.cursor(), Some(d));
        assert_eq!(t.forward(), None);
        assert_eq!(t.back(), Some(b));
    }

    #[test]
    fn forget_window_removes_all_occurrences_and_preserves_chain() {
        let mut t = Trail::new();
        let a = WindowId::new(1);
        let b = WindowId::new(2);
        let c = WindowId::new(3);

        // a -> b -> a -> c
        t.record(a);
        t.record(b);
        t.record(a);
        t.record(c);

        // remove 'a' entries
        t.forget_window(a);

        // history should now behave like: b -> c
        assert_eq!(t.cursor(), Some(c));
        assert_eq!(t.back(), Some(b));
        assert_eq!(t.back(), None);
        assert_eq!(t.forward(), Some(c));
    }

    #[test]
    fn forget_window_moves_cursor_safely() {
        let mut t = Trail::new();
        let a = WindowId::new(1);
        let b = WindowId::new(2);

        t.record(a);
        t.record(b);

        // cursor is b; forget b should move cursor to a
        t.forget_window(b);
        assert_eq!(t.cursor(), Some(a));

        // forget a should empty list
        t.forget_window(a);
        assert_eq!(t.cursor(), None);
        assert!(t.is_empty());
    }

    #[test]
    fn forget_window_with_multiple_occurrences_keeps_cursor_deterministic() {
        let mut t = Trail::new();
        let a = WindowId::new(1);
        let b = WindowId::new(2);
        let c = WindowId::new(3);

        t.record(a);
        t.record(b);
        t.record(a);
        t.record(c);
        t.record(a);

        t.forget_window(a);

        assert_eq!(t.cursor(), Some(c));
        assert_eq!(t.back(), Some(b));
        assert_eq!(t.forward(), Some(c));
    }
}
