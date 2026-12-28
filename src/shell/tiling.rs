//! What is drawn of tiling: where a dragged window goes, the handle of the gap
//! under the mouse, and the sign for windows behind the tiles.

use std::time::Duration;

use halley_core::field::WindowId;
use halley_core::tiling::Side;
use smithay::utils::{Physical, Rectangle};

type LocalRect = Rectangle<i32, Physical>;

/// A gap, by a tile beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Gap {
    pub tile: WindowId,
    pub side: Side,
}

#[derive(Debug, Default)]
pub(crate) struct TilingState {
    /// Where the dragged window goes when it is let go now, and on which
    /// monitor.
    pub outline: Option<(String, LocalRect)>,
    pub handle: Option<(String, LocalRect)>,
    /// The last press on a gap, for telling a double click.
    pub last_press: Option<(Gap, Duration)>,
    pub behind: super::behind::BehindState,
}
