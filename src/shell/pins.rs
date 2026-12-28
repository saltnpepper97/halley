//! Whether the pinned windows of a monitor are hidden, and the sign in a corner
//! that says so.

use std::collections::HashMap;

use halley_config::{Pins, ScreenCorner};
use smithay::output::Output;
use smithay::utils::{Physical, Point, Rectangle, Size};

use crate::window::records::{WindowRecord, WindowRecords};

/// Whether the pinned windows of each monitor are hidden.
#[derive(Default)]
pub(crate) struct PinState {
    monitors: HashMap<String, Monitor>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Monitor {
    /// The user's choice, for when nothing is fullscreen.
    hidden: bool,
    fullscreen: bool,
    /// Shown over the fullscreen window, until that changes.
    over: bool,
}

impl PinState {
    /// Say whether a fullscreen window covers a monitor. It hides the pins until
    /// the user asks for them, and leaves the choice from before alone. Returns
    /// whether that is new.
    pub(crate) fn set_fullscreen(&mut self, output: &str, fullscreen: bool) -> bool {
        let monitor = self.monitors.entry(output.to_string()).or_default();
        let changed = monitor.fullscreen != fullscreen;
        if changed {
            monitor.fullscreen = fullscreen;
            monitor.over = false;
        }
        changed
    }

    pub(crate) fn hidden(&self, output: &str) -> bool {
        self.monitors.get(output).is_some_and(|monitor| {
            if monitor.fullscreen {
                !monitor.over
            } else {
                monitor.hidden
            }
        })
    }

    pub(crate) fn set_hidden(&mut self, output: &str, hidden: bool) {
        let monitor = self.monitors.entry(output.to_string()).or_default();
        if monitor.fullscreen {
            monitor.over = !hidden;
        } else {
            monitor.hidden = hidden;
        }
    }

    pub(crate) fn forget_output(&mut self, output: &str) {
        self.monitors.remove(output);
    }
}

/// Around what is in it, and between the pin and the count.
pub(super) const PADDING: i32 = 4;
pub(super) const GAP: i32 = 6;
/// How wide a digit is, as a share of the text's size.
pub(super) const DIGIT: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sign {
    pub rect: Rectangle<i32, Physical>,
    /// Where the pin goes.
    pub pin: Rectangle<i32, Physical>,
    pub count: usize,
    /// One of them wants attention.
    pub urgent: bool,
    pub alpha: f32,
}

/// The sign on a monitor, in its own pixels, if anything is hidden there.
/// `strength` says how strongly each window counts, from 0 to 1.
pub(crate) fn sign(
    windows: &WindowRecords,
    pins: &Pins,
    text_size: u16,
    output: &Output,
    strength: impl Fn(&WindowRecord) -> f32,
) -> Option<Sign> {
    let name = output.name();
    let counts = |record: &&WindowRecord| record.output == name && strength(record) > 0.0;
    let alpha = windows.records().map(|record| {
        if record.output == name {
            strength(record)
        } else {
            0.0
        }
    });
    let alpha = alpha.fold(0.0, f32::max);
    // A dialog is hidden with its window and does not count.
    let count = windows
        .records()
        .filter(counts)
        .filter(|record| {
            crate::window::stacking::parent_window_from(
                windows.records().map(|record| &record.window),
                &record.window,
            )
            .is_none()
        })
        .count();
    let free = free_part(output);
    let urgent = windows
        .records()
        .any(|record| record.urgent && counts(&record));
    (count > 0).then(|| Sign {
        urgent,
        alpha,
        ..place(count, pins, text_size, free)
    })
}

/// Where the sign would be on a monitor that has none, and the free part of
/// that monitor.
pub(super) fn empty_place(
    pins: &Pins,
    text_size: u16,
    output: &Output,
) -> (Rectangle<i32, Physical>, Rectangle<i32, Physical>) {
    let free = free_part(output);
    (place(1, pins, text_size, free).rect, free)
}

pub(super) fn free_part(output: &Output) -> Rectangle<i32, Physical> {
    smithay::desktop::layer_map_for_output(output)
        .non_exclusive_zone()
        .to_physical(1)
}

/// The sign for a number of windows, in its corner.
pub(super) fn place(
    count: usize,
    pins: &Pins,
    text_size: u16,
    free: Rectangle<i32, Physical>,
) -> Sign {
    let pin = 2 * crate::render::pin::scaled_radius(pins, 12);
    let digits = count.to_string().len() as f32;
    let text = (digits * f32::from(text_size) * DIGIT).ceil() as i32;
    let size = Size::from((2 * PADDING + pin + 2 * GAP + text, 2 * PADDING + pin));
    let (right, bottom) = match pins.hidden_corner {
        ScreenCorner::TopLeft => (false, false),
        ScreenCorner::TopRight => (true, false),
        ScreenCorner::BottomLeft => (false, true),
        ScreenCorner::BottomRight => (true, true),
    };
    let margin = pins.hidden_margin;
    let at = |far: bool, start: i32, room: i32, length: i32| {
        if far {
            start + room - length - margin
        } else {
            start + margin
        }
    };
    let corner = Point::from((
        at(right, free.loc.x, free.size.w, size.w),
        at(bottom, free.loc.y, free.size.h, size.h),
    ));
    Sign {
        rect: Rectangle::new(corner, size),
        pin: Rectangle::new(corner + Point::from((PADDING, PADDING)), (pin, pin).into()),
        count,
        urgent: false,
        alpha: 1.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_hides_pins_and_gives_back_what_was_before() {
        for before in [false, true] {
            let mut pins = PinState::default();
            pins.set_hidden("one", before);
            pins.set_fullscreen("one", true);
            assert!(pins.hidden("one"));
            pins.set_hidden("one", false);
            pins.set_fullscreen("one", true);
            assert!(!pins.hidden("one"), "asked for");
            assert!(!pins.hidden("two"));
            pins.set_hidden("one", true);
            assert!(pins.hidden("one"));
            pins.set_hidden("one", false);
            pins.set_fullscreen("one", false);
            assert_eq!(pins.hidden("one"), before);
            pins.set_fullscreen("one", true);
            assert!(pins.hidden("one"), "every time");
        }
    }

    #[test]
    fn the_sign_sits_in_its_corner_clear_of_panels() {
        let free = Rectangle::new((0, 40).into(), (1920, 1040).into());
        let at = |hidden_corner| {
            let pins = Pins {
                hidden_corner,
                hidden_margin: 10,
                ..Pins::default()
            };
            place(12, &pins, 14, free).rect
        };
        assert_eq!(at(ScreenCorner::TopLeft).loc, Point::from((10, 50)));
        let far = at(ScreenCorner::BottomRight);
        assert_eq!(far.loc + far.size.to_point(), Point::from((1910, 1070)));
        let sign = place(1, &Pins::default(), 14, free);
        assert!(sign.rect.contains_rect(sign.pin));
    }
}
