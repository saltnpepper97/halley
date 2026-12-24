use std::collections::HashMap;

use crate::field::{Field, Vec2, WindowId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// True if `id` is eligible to receive focus via cycling (alt-tab-style).
pub fn is_focus_cycle_candidate(field: &Field, id: WindowId) -> bool {
    field.is_visible(id)
}

/// Build an ordered list of focus-cycle candidates: most-recently-focused
/// first (ties broken by id, descending, for determinism), with `origin`
/// (if given and still a candidate) moved to the front so cycling always
/// starts from where the user currently is.
pub fn focus_cycle_candidates(
    field: &Field,
    last_focus_ms: &HashMap<WindowId, u64>,
    origin: Option<WindowId>,
    include: impl Fn(WindowId) -> bool,
) -> Vec<WindowId> {
    let mut candidates: Vec<WindowId> = field
        .window_ids_all()
        .into_iter()
        .filter(|&id| include(id))
        .collect();

    candidates.sort_by(|a, b| {
        let a_at = last_focus_ms.get(a).copied().unwrap_or(0);
        let b_at = last_focus_ms.get(b).copied().unwrap_or(0);
        b_at.cmp(&a_at).then_with(|| b.as_u64().cmp(&a.as_u64()))
    });

    if let Some(origin) = origin
        && let Some(index) = candidates.iter().position(|&id| id == origin)
    {
        let o = candidates.remove(index);
        candidates.insert(0, o);
    }

    candidates
}

/// World-space (field) rectangle for a visible directional-focus target.
pub fn window_field_rect(field: &Field, id: WindowId) -> Option<Rect> {
    let window = field.window(id)?;
    if !field.is_visible(id) {
        return None;
    }
    let size = window.intrinsic_size;
    let w = size.x.max(1.0);
    let h = size.y.max(1.0);
    Some(Rect {
        x: window.pos.x - w * 0.5,
        y: window.pos.y - h * 0.5,
        w,
        h,
    })
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2 {
        x: rect.x + rect.w * 0.5,
        y: rect.y + rect.h * 0.5,
    }
}

fn range_gap(a0: f32, a1: f32, b0: f32, b1: f32) -> f32 {
    if a1 < b0 {
        b0 - a1
    } else if b1 < a0 {
        a0 - b1
    } else {
        0.0
    }
}

/// Directional-focus neighbor scoring: lower `(orth_gap, main_delta,
/// dist2, tie_axis)` (compared lexicographically) is a better match.
/// Returns `None` if `candidate` isn't actually positioned in `direction`
/// from `current` (`main_delta <= 0.5`).
///
/// Directions are portal directions: `N`=up, `S`=down, `E`=right, `W`=left.
pub fn directional_candidate_score(
    current: Rect,
    candidate: Rect,
    direction: Direction,
) -> Option<(f32, f32, f32, f32)> {
    let current_center = rect_center(current);
    let candidate_center = rect_center(candidate);
    let (main_delta, orth_gap, tie_axis) = match direction {
        Direction::Left => (
            current_center.x - candidate_center.x,
            range_gap(
                current.y,
                current.y + current.h,
                candidate.y,
                candidate.y + candidate.h,
            ),
            candidate_center.y,
        ),
        Direction::Right => (
            candidate_center.x - current_center.x,
            range_gap(
                current.y,
                current.y + current.h,
                candidate.y,
                candidate.y + candidate.h,
            ),
            candidate_center.y,
        ),
        Direction::Up => (
            current_center.y - candidate_center.y,
            range_gap(
                current.x,
                current.x + current.w,
                candidate.x,
                candidate.x + candidate.w,
            ),
            candidate_center.x,
        ),
        Direction::Down => (
            candidate_center.y - current_center.y,
            range_gap(
                current.x,
                current.x + current.w,
                candidate.x,
                candidate.x + candidate.w,
            ),
            candidate_center.x,
        ),
    };
    if main_delta <= 0.5 {
        return None;
    }
    let dx = candidate_center.x - current_center.x;
    let dy = candidate_center.y - current_center.y;
    Some((orth_gap, main_delta, dx * dx + dy * dy, tie_axis))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field::Vec2;

    #[test]
    fn cycle_candidate_excludes_hidden_windows() {
        let mut field = Field::new();
        let active = field.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let hidden = field.spawn_surface("B", Vec2 { x: 10.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        field.set_hidden(hidden, true);

        assert!(is_focus_cycle_candidate(&field, active));
        assert!(!is_focus_cycle_candidate(&field, hidden));
    }

    #[test]
    fn cycle_candidates_order_by_recency_then_move_origin_to_front() {
        let mut field = Field::new();
        let a = field.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let b = field.spawn_surface("B", Vec2 { x: 10.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let c = field.spawn_surface("C", Vec2 { x: 20.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        let mut last_focus_ms = HashMap::new();
        last_focus_ms.insert(a, 100);
        last_focus_ms.insert(b, 300);
        last_focus_ms.insert(c, 200);

        // No origin: strictly most-recent-first.
        let candidates = focus_cycle_candidates(&field, &last_focus_ms, None, |_| true);
        assert_eq!(candidates, vec![b, c, a]);

        // With an origin, it moves to the front even though it isn't
        // the most recent.
        let candidates = focus_cycle_candidates(&field, &last_focus_ms, Some(a), |_| true);
        assert_eq!(candidates, vec![a, b, c]);
    }

    #[test]
    fn cycle_candidates_defaults_missing_timestamps_to_zero() {
        let mut field = Field::new();
        let known = field.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });
        let unknown = field.spawn_surface("B", Vec2 { x: 10.0, y: 0.0 }, Vec2 { x: 10.0, y: 10.0 });

        let mut last_focus_ms = HashMap::new();
        last_focus_ms.insert(known, 50);

        let candidates = focus_cycle_candidates(&field, &last_focus_ms, None, |_| true);
        // known has a real timestamp and sorts before unknown (defaults to 0).
        assert_eq!(candidates, vec![known, unknown]);
    }

    #[test]
    fn window_field_rect_covers_visible_windows_only() {
        let mut field = Field::new();
        let active = field.spawn_surface("A", Vec2 { x: 0.0, y: 0.0 }, Vec2 { x: 100.0, y: 50.0 });
        let hidden =
            field.spawn_surface("D", Vec2 { x: 300.0, y: 0.0 }, Vec2 { x: 100.0, y: 50.0 });
        field.set_hidden(hidden, true);

        let rect = window_field_rect(&field, active).unwrap();
        assert_eq!(rect.x, -50.0);
        assert_eq!(rect.y, -25.0);
        assert_eq!(rect.w, 100.0);
        assert_eq!(rect.h, 50.0);

        assert!(window_field_rect(&field, hidden).is_none());
    }

    fn active_rect(field: &mut Field, x: f32, y: f32) -> Rect {
        let id = field.spawn_surface("N", Vec2 { x, y }, Vec2 { x: 100.0, y: 100.0 });
        window_field_rect(field, id).unwrap()
    }

    #[test]
    fn directional_score_picks_nearest_neighbor_per_direction() {
        // Mirrors halley-wl's directional_focus_picks_nearest_neighbor_per_direction.
        let mut field = Field::new();
        let center = active_rect(&mut field, 400.0, 300.0);
        let right = active_rect(&mut field, 700.0, 300.0);
        let up = active_rect(&mut field, 400.0, 60.0);
        let overlap = active_rect(&mut field, 460.0, 300.0);

        let best = |current: Rect, candidates: &[Rect], dir: Direction| -> Option<Rect> {
            candidates
                .iter()
                .copied()
                .filter_map(|c| directional_candidate_score(current, c, dir).map(|s| (s, c)))
                .min_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap())
                .map(|(_, c)| c)
        };

        assert_eq!(best(center, &[right, up, overlap], Direction::Up), Some(up));
        // The closely-stacked peer should win over the far-right window.
        assert_eq!(
            best(center, &[right, up, overlap], Direction::Right),
            Some(overlap)
        );
        assert_eq!(
            best(overlap, &[right, up, center], Direction::Right),
            Some(right)
        );
        // Nothing to the west of center -> no candidate scores at all.
        assert_eq!(best(center, &[right, up, overlap], Direction::Left), None);
    }
}
