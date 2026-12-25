//! The row of choices at the bottom of a monitor, shared by the screenshot
//! menu and the screencast source chooser.

use smithay::utils::{Logical, Point, Rectangle};

const HEIGHT: i32 = 80;
const BOTTOM_MARGIN: i32 = 24;
const ITEM_PADDING: i32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceBar {
    pub bar: Rectangle<i32, Logical>,
    pub items: Vec<Rectangle<i32, Logical>>,
}

impl ChoiceBar {
    pub fn new(output: Rectangle<i32, Logical>, width: i32, count: usize) -> Self {
        let count = count.max(1) as i32;
        let width = width.min(output.size.w.max(1));
        let height = HEIGHT.min(output.size.h.max(1));
        let x = output.loc.x + (output.size.w - width) / 2;
        let y = output.loc.y + (output.size.h - height - BOTTOM_MARGIN).max(0);
        let slot_width = width / count;
        let item = |index: i32| {
            let left = x + index * slot_width;
            // The last one takes what the division left over.
            let right = if index == count - 1 {
                x + width
            } else {
                left + slot_width
            };
            let horizontal_padding = ITEM_PADDING.min((right - left).max(0) / 2);
            let vertical_padding = ITEM_PADDING.min(height.max(0) / 2);
            Rectangle::new(
                (left + horizontal_padding, y + vertical_padding).into(),
                (
                    right - left - horizontal_padding * 2,
                    height - vertical_padding * 2,
                )
                    .into(),
            )
        };
        Self {
            bar: Rectangle::new((x, y).into(), (width, height).into()),
            items: (0..count).map(item).collect(),
        }
    }

    pub fn hit_test(&self, position: Point<f64, Logical>) -> Option<usize> {
        let position = position.to_i32_round();
        self.items.iter().position(|item| item.contains(position))
    }
}

/// Which choice is selected, by pointer or keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BarSelection {
    pub selected: usize,
    pub hovered: Option<usize>,
}

impl BarSelection {
    /// Follows the pointer. Returns whether what it is over changed.
    pub fn hover(&mut self, hovered: Option<usize>) -> bool {
        let changed = self.hovered != hovered;
        self.hovered = hovered;
        if let Some(index) = hovered {
            self.selected = index;
        }
        changed
    }

    /// Moves to the next choice that `enabled` accepts, wrapping around.
    pub fn step(&mut self, delta: i32, count: usize, enabled: impl Fn(usize) -> bool) -> bool {
        let direction = if delta < 0 { -1 } else { 1 };
        let mut candidate = self.selected as i32;
        for _ in 0..count {
            candidate = (candidate + direction).rem_euclid(count as i32);
            if enabled(candidate as usize) {
                self.selected = candidate as usize;
                self.hovered = Some(self.selected);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_fill_a_bar_centred_near_the_bottom_of_the_monitor() {
        let output = Rectangle::new((1920, 0).into(), (1920, 1080).into());
        for (width, count) in [(420, 3), (360, 2)] {
            let layout = ChoiceBar::new(output, width, count);
            assert_eq!(
                layout.bar,
                Rectangle::new((2880 - width / 2, 976).into(), (width, 80).into())
            );
            assert_eq!(layout.items.len(), count);
            assert!(
                layout
                    .items
                    .iter()
                    .all(|item| layout.bar.contains_rect(*item))
            );
        }
    }
}
