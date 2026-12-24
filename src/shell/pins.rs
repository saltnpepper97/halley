//! The sign in a corner of a monitor that its pinned windows are hidden.

use halley_config::{Pins, ScreenCorner};
use smithay::output::Output;
use smithay::utils::{Physical, Point, Rectangle, Size};

use crate::window::records::WindowRecords;

/// Around what is in it, and between the pin and the count.
const PADDING: i32 = 4;
const GAP: i32 = 6;
/// How wide a digit is, as a share of the text's size.
const DIGIT: f32 = 0.62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sign {
    pub rect: Rectangle<i32, Physical>,
    /// Where the pin goes.
    pub pin: Rectangle<i32, Physical>,
    pub count: usize,
    /// One of them wants attention.
    pub urgent: bool,
}

/// The sign on a monitor, in its own pixels, if anything is hidden there.
pub(crate) fn sign(
    windows: &WindowRecords,
    pins: &Pins,
    text_size: u16,
    output: &Output,
) -> Option<Sign> {
    let name = output.name();
    // A dialog is hidden with its window and does not count.
    let count = windows
        .records()
        .filter(|record| record.tucked && record.output == name)
        .filter(|record| {
            crate::window::stacking::parent_window_from(
                windows.records().map(|record| &record.window),
                &record.window,
            )
            .is_none()
        })
        .count();
    let free = smithay::desktop::layer_map_for_output(output)
        .non_exclusive_zone()
        .to_physical(1);
    let urgent = windows
        .records()
        .any(|record| record.tucked && record.urgent && record.output == name);
    (count > 0).then(|| Sign {
        urgent,
        ..place(count, pins, text_size, free)
    })
}

fn place(count: usize, pins: &Pins, text_size: u16, free: Rectangle<i32, Physical>) -> Sign {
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
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
