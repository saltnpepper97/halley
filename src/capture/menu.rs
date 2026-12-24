use smithay::utils::{Logical, Point, Rectangle};

use super::choice_bar::{BarSelection, ChoiceBar};

const BAR_WIDTH: i32 = 420;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotMode {
    Region,
    Screen,
    Window,
}

impl ScreenshotMode {
    pub const ALL: [Self; 3] = [Self::Region, Self::Screen, Self::Window];
}

#[derive(Clone, Debug)]
pub struct ScreenshotMenu {
    output_name: String,
    output_geometry: Rectangle<i32, Logical>,
    selection: BarSelection,
    window_available: bool,
}

impl ScreenshotMenu {
    pub fn new(
        output_name: String,
        output_geometry: Rectangle<i32, Logical>,
        window_available: bool,
    ) -> Self {
        Self {
            output_name,
            output_geometry,
            selection: BarSelection::default(),
            window_available,
        }
    }

    pub fn output_name(&self) -> &str {
        &self.output_name
    }

    pub fn output_geometry(&self) -> Rectangle<i32, Logical> {
        self.output_geometry
    }

    pub fn selection(&self) -> BarSelection {
        self.selection
    }

    pub fn window_available(&self) -> bool {
        self.window_available
    }

    pub fn selected_mode(&self) -> ScreenshotMode {
        ScreenshotMode::ALL[self.selection.selected]
    }

    pub fn hit_test(&self, position: Point<f64, Logical>) -> Option<usize> {
        layout(self.output_geometry)
            .hit_test(position)
            .filter(|index| self.is_enabled(*index))
    }

    pub fn hover(&mut self, position: Point<f64, Logical>) -> bool {
        let hovered = self.hit_test(position);
        self.selection.hover(hovered)
    }

    pub fn move_selection(&mut self, delta: i32) -> bool {
        let mut selection = self.selection;
        let moved = selection.step(delta, ScreenshotMode::ALL.len(), |index| {
            self.is_enabled(index)
        });
        self.selection = selection;
        moved
    }

    fn is_enabled(&self, index: usize) -> bool {
        ScreenshotMode::ALL
            .get(index)
            .is_some_and(|mode| *mode != ScreenshotMode::Window || self.window_available)
    }
}

pub fn layout(output: Rectangle<i32, Logical>) -> ChoiceBar {
    ChoiceBar::new(output, BAR_WIDTH, ScreenshotMode::ALL.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn output() -> Rectangle<i32, Logical> {
        Rectangle::new((1920, 0).into(), (1920, 1080).into())
    }

    fn center(rectangle: Rectangle<i32, Logical>) -> Point<f64, Logical> {
        Point::from((
            f64::from(rectangle.loc.x) + f64::from(rectangle.size.w) / 2.0,
            f64::from(rectangle.loc.y) + f64::from(rectangle.size.h) / 2.0,
        ))
    }

    #[test]
    fn hit_testing_uses_the_same_layout_as_rendering() {
        let menu = ScreenshotMenu::new("DP-2".to_string(), output(), true);
        let layout = layout(output());
        for (index, item) in layout.items.into_iter().enumerate() {
            assert_eq!(menu.hit_test(center(item)), Some(index), "item {index}");
        }
        assert_eq!(menu.hit_test((2000.0, 200.0).into()), None);
    }

    #[test]
    fn keyboard_navigation_wraps_and_skips_an_unavailable_window() {
        let mut menu = ScreenshotMenu::new("DP-2".to_string(), output(), false);
        assert!(menu.move_selection(-1));
        assert_eq!(menu.selected_mode(), ScreenshotMode::Screen);
        assert!(menu.move_selection(1));
        assert_eq!(menu.selected_mode(), ScreenshotMode::Region);
    }

    #[test]
    fn unavailable_window_does_not_hover() {
        let mut menu = ScreenshotMenu::new("DP-2".to_string(), output(), false);
        let window = center(layout(output()).items[2]);
        assert!(!menu.hover(window));
        assert_eq!(menu.selection().hovered, None);
        assert_eq!(menu.selected_mode(), ScreenshotMode::Region);
    }
}
