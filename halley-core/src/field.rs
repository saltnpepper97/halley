use std::collections::HashMap;

/// A stable identity for a window on the Field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

impl WindowId {
    pub fn new(raw: u64) -> Self {
        Self(raw)
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for WindowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 2D point / vector in Field coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

/// Axis-aligned rectangle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub fn width(self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn contains(self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    pub fn intersects(self, other: Rect) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
    }
}

/// Semantic visibility flags.
/// This is NOT rendering; it's "experience-layer existence":
/// - hidden windows should be skipped by focus/nav/bearings/in_view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visibility(u8);

impl Visibility {
    pub const NONE: Self = Self(0);

    /// Hidden because user/system explicitly hid it.
    pub const HIDDEN_EXPLICIT: Self = Self(1 << 0);

    /// Window exists in storage, but is currently detached from the experience layer.
    pub const DETACHED: Self = Self(1 << 1);

    pub fn is_hidden(self) -> bool {
        (self.0 & (Self::HIDDEN_EXPLICIT.0 | Self::DETACHED.0)) != 0
    }

    pub fn has(self, flag: Self) -> bool {
        (self.0 & flag.0) != 0
    }

    pub fn set(&mut self, flag: Self, on: bool) {
        if on {
            self.0 |= flag.0;
        } else {
            self.0 &= !flag.0;
        }
    }

    pub fn clear(&mut self, flag: Self) {
        self.0 &= !flag.0;
    }
}

/// A window as the Field sees it: where it is and how it takes part.
#[derive(Clone, Debug)]
pub struct FieldWindow {
    pub id: WindowId,

    pub label: String,

    /// Center position in Field coordinates.
    pub pos: Vec2,

    pub intrinsic_size: Vec2,

    /// Pinned in place (movement constraint). This was previously called `anchored`.
    pub pinned: bool,

    /// Routing marker: important window that should always be surfaced in navigation
    /// (Bearings/Lift). Does NOT bypass visibility rules.
    pub anchor: bool,

    /// Semantic visibility / participation flags.
    pub visibility: Visibility,
}

/// The infinite 2D space containing every window.
pub struct Field {
    next_window: u64,
    windows: HashMap<WindowId, FieldWindow>,
}

impl Field {
    fn make_surface_window(id: WindowId, label: String, pos: Vec2, size: Vec2) -> FieldWindow {
        FieldWindow {
            id,
            label,
            pos,
            intrinsic_size: size,
            pinned: false,
            anchor: false,
            visibility: Visibility::NONE,
        }
    }

    pub fn new() -> Self {
        Self {
            next_window: 1,
            windows: HashMap::new(),
        }
    }

    pub fn windows(&self) -> &HashMap<WindowId, FieldWindow> {
        &self.windows
    }

    pub fn window(&self, id: WindowId) -> Option<&FieldWindow> {
        self.windows.get(&id)
    }

    pub fn window_mut(&mut self, id: WindowId) -> Option<&mut FieldWindow> {
        self.windows.get_mut(&id)
    }

    /// Spawn a basic Surface window.
    pub fn spawn_surface(&mut self, label: impl Into<String>, pos: Vec2, size: Vec2) -> WindowId {
        let id = WindowId(self.next_window);
        self.next_window += 1;

        let window = Self::make_surface_window(id, label.into(), pos, size);

        self.windows.insert(id, window);
        id
    }

    /// Remove a window from the Field.
    pub fn remove(&mut self, id: WindowId) -> Option<FieldWindow> {
        self.windows.remove(&id)
    }

    pub fn window_ids_all(&self) -> Vec<WindowId> {
        self.windows.keys().copied().collect()
    }

    /// Set/unset movement pinning.
    pub fn set_pinned(&mut self, id: WindowId, on: bool) -> bool {
        let Some(n) = self.window_mut(id) else {
            return false;
        };
        n.pinned = on;
        true
    }

    /// Back-compat alias: previously `anchor()` meant "pinned in place".
    /// Prefer `set_pinned()`. (We keep this to avoid churn in other modules.)
    pub fn anchor(&mut self, id: WindowId, on: bool) -> bool {
        self.set_pinned(id, on)
    }

    /// Set/unset routing anchor marker.
    pub fn set_anchor(&mut self, id: WindowId, on: bool) -> bool {
        let Some(n) = self.window_mut(id) else {
            return false;
        };
        n.anchor = on;
        true
    }

    pub fn is_anchor(&self, id: WindowId) -> bool {
        self.window(id).is_some_and(|n| n.anchor)
    }

    /// Return all experience-visible anchors (stable order).
    pub fn anchors(&self) -> Vec<WindowId> {
        let mut out: Vec<WindowId> = self
            .windows
            .iter()
            .filter_map(|(&id, n)| (self.is_visible(id) && n.anchor).then_some(id))
            .collect();
        out.sort_by_key(|id| id.as_u64());
        out
    }

    /// Carry a window to a new position (respects pinning).
    pub fn carry(&mut self, id: WindowId, to: Vec2) -> bool {
        let Some(n) = self.window_mut(id) else {
            return false;
        };
        if n.pinned {
            return false;
        }
        n.pos = to;
        true
    }

    /// Axis-aligned bounds in Field space.
    pub fn bounds(&self, id: WindowId) -> Option<Rect> {
        let n = self.window(id)?;
        Some(Self::bounds_for_window(n))
    }

    fn bounds_for_window(n: &FieldWindow) -> Rect {
        let half = Vec2 {
            x: n.intrinsic_size.x * 0.5,
            y: n.intrinsic_size.y * 0.5,
        };
        Rect {
            min: Vec2 {
                x: n.pos.x - half.x,
                y: n.pos.y - half.y,
            },
            max: Vec2 {
                x: n.pos.x + half.x,
                y: n.pos.y + half.y,
            },
        }
    }

    /// Return windows that intersect the view rect AND are experience-visible.
    pub fn in_view(&self, view: Rect) -> Vec<WindowId> {
        self.windows
            .keys()
            .copied()
            .filter(|&id| self.is_visible(id))
            .filter(|&id| self.bounds(id).is_some_and(|b| b.intersects(view)))
            .collect()
    }

    /// Return all windows that intersect the view rect (includes hidden windows).
    pub fn in_view_all(&self, view: Rect) -> Vec<WindowId> {
        self.windows
            .keys()
            .copied()
            .filter(|&id| self.bounds(id).is_some_and(|b| b.intersects(view)))
            .collect()
    }

    /// True iff the window exists and is not hidden by any visibility reason.
    pub fn is_visible(&self, id: WindowId) -> bool {
        self.window(id).is_some_and(|n| !n.visibility.is_hidden())
    }

    /// Explicit hide/show (does not touch detachment).
    pub fn set_hidden(&mut self, id: WindowId, on: bool) -> bool {
        let Some(n) = self.window_mut(id) else {
            return false;
        };
        n.visibility.set(Visibility::HIDDEN_EXPLICIT, on);
        true
    }

    /// Detach/attach.
    pub fn set_detached(&mut self, id: WindowId, on: bool) -> bool {
        let Some(n) = self.window_mut(id) else {
            return false;
        };
        n.visibility.set(Visibility::DETACHED, on);
        true
    }

    pub fn insert_existing(&mut self, window: FieldWindow) {
        // keep ids stable; bump next_window if needed so future spawns don't collide
        self.next_window = self.next_window.max(window.id.as_u64() + 1);
        self.windows.insert(window.id, window);
    }
}

impl Default for Field {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carry_respects_pinned() {
        let mut f = Field::new();
        let id = f.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        assert!(f.carry(id, Vec2 { x: 5.0, y: 5.0 }));
        assert_eq!(f.window(id).unwrap().pos, Vec2 { x: 5.0, y: 5.0 });

        assert!(f.set_pinned(id, true));
        assert!(!f.carry(id, Vec2 { x: 9.0, y: 9.0 }));
        assert_eq!(f.window(id).unwrap().pos, Vec2 { x: 5.0, y: 5.0 });
    }

    #[test]
    fn in_view_finds_intersections() {
        let mut f = Field::new();
        let a = f.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let _b = f.spawn_surface("B", Vec2 { x: 100.0, y: 100.0 }, Vec2 { x: 10.0, y: 10.0 });

        let view = Rect {
            min: Vec2 { x: -20.0, y: -20.0 },
            max: Vec2 { x: 20.0, y: 20.0 },
        };

        let ids = f.in_view_all(view);
        assert_eq!(ids, vec![a]);
    }

    #[test]
    fn in_view_skips_hidden_windows() {
        let mut f = Field::new();
        let a = f.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        assert!(f.set_hidden(a, true));

        let view = Rect {
            min: Vec2 { x: -20.0, y: -20.0 },
            max: Vec2 { x: 20.0, y: 20.0 },
        };

        let ids = f.in_view(view);
        assert!(ids.is_empty());
        assert!(!f.is_visible(a));
    }
}
