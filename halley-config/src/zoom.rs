/// A "zoom out" effect - visually shrinks everything toward the screen
/// center. Deliberately capped at 1.0x with no way to zoom in: there's no
/// `max` field here (callers always clamp against a hardcoded `1.0`), and no
/// `smooth` toggle (an instant jump isn't "an effect", so smoothing is
/// always on). Mirrors old halley's `zoom_step`/`zoom_min`/`zoom_smooth_rate`
/// defaults (`halley-config/src/layout/defaults.rs`); its `zoom_max`,
/// `zoom_filter`, and `zoom_sharpen` aren't ported - the first is replaced by
/// the hardcoded 1.0 ceiling, the other two only matter when zooming in past
/// native resolution, which can't happen here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zoom {
    pub enabled: bool,
    pub min: f32,
    pub step: f32,
    pub smooth_rate: f32,
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            enabled: true,
            min: 0.35,
            step: 1.10,
            smooth_rate: 12.5,
        }
    }
}
