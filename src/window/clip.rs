//! Windows that show only a part of what their app draws.
//!
//! An app may refuse to be as small as its tile. What sticks out is then
//! neither drawn nor there to be clicked.

use std::sync::Mutex;

use smithay::desktop::Window;
use smithay::utils::{Logical, Rectangle, Size};

struct Clip(Mutex<Option<Size<i32, Logical>>>);

/// Show no more of a window than `size`, from its top left corner.
pub(crate) fn set(window: &Window, size: Option<Size<i32, Logical>>) {
    if size.is_none() && window.user_data().get::<Clip>().is_none() {
        return;
    }
    let clip = window
        .user_data()
        .get_or_insert_threadsafe(|| Clip(Mutex::new(None)));
    *clip.0.lock().expect("window clip lock poisoned") = size;
}

pub(crate) fn of(window: &Window) -> Option<Size<i32, Logical>> {
    let clip = window.user_data().get::<Clip>()?;
    *clip.0.lock().expect("window clip lock poisoned")
}

/// The size a window has for everyone but its app.
pub(crate) fn shown_size(window: &Window) -> Size<i32, Logical> {
    let own = window.geometry().size;
    of(window).map_or(own, |clip| smaller(own, clip))
}

/// The part of a window that shows. On its way to its tile, `now` is how big it
/// is on screen, so that its contents keep their scale while the edges close in.
pub(crate) fn shown_part(
    own: Rectangle<i32, Logical>,
    clip: Size<i32, Logical>,
    now: Option<Size<i32, Logical>>,
) -> Rectangle<i32, Logical> {
    let room = now.map_or(clip, |now| (now.w.max(clip.w), now.h.max(clip.h)).into());
    Rectangle::new(own.loc, smaller(own.size, room))
}

fn smaller(a: Size<i32, Logical>, b: Size<i32, Logical>) -> Size<i32, Logical> {
    (a.w.min(b.w), a.h.min(b.h)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_shows_no_more_than_its_tile() {
        let own = Rectangle::new((40, 50).into(), (1010, 600).into());
        let tile = Size::from((800, 900));
        let shown = |now| shown_part(own, tile, now);
        assert_eq!(shown(None), Rectangle::new(own.loc, (800, 600).into()));
        // The edges close in on it.
        assert_eq!(shown(Some((900, 700).into())).size, (900, 600).into());
        assert_eq!(shown(Some((2000, 2000).into())), own);
    }
}
