//! Launchers, menus and other panels coming and going.
//!
//! Only those that take the keyboard are animated. Bars, docks and anything else
//! that keeps space for itself stay still, and so do notifications and
//! tooltips, which come and go beside what the user is doing.

use smithay::desktop::layer_map_for_output;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::wayland::shell::wlr_layer::{
    ExclusiveZone, KeyboardInteractivity, Layer, LayerSurfaceCachedState,
};

use super::{Session, SessionDriver};
use crate::render::panel::PanelPicture;
use crate::wayland::layer_shell::layer_for_root;

pub(super) fn opened<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let Some((output, layer)) = layer_for_root(&session.wayland, surface) else {
        return;
    };
    if animated(&layer.cached_state()) && !session.session_lock.active() {
        session.render.panel_animations.opened(
            surface.clone(),
            output.name(),
            crate::frame_clock::monotonic_now(),
        );
    }
}

/// Take a picture of a panel while its app still shows it.
pub(super) fn leaving<D: SessionDriver>(session: &mut Session<D>, surface: &WlSurface) {
    let now = crate::frame_clock::monotonic_now();
    let Some(timeline) = session.render.panel_animations.leaving(surface, now) else {
        return;
    };
    let Some((output, layer)) = layer_for_root(&session.wayland, surface) else {
        return;
    };
    let Some(geometry) = layer_map_for_output(&output).layer_geometry(&layer) else {
        return;
    };
    let scale = output.current_scale().fractional_scale();
    let captured = session.driver.with_renderer(|renderer| {
        crate::render::window_texture::capture_panel(renderer, surface, geometry.size, scale)
    });
    match captured {
        Ok(texture) => session.render.panel_animations.closed(
            PanelPicture {
                texture,
                output: output.name(),
                namespace: layer.namespace().to_string(),
                layer: layer.layer(),
                geometry,
                blur: crate::wayland::background_effect::blur_rects(surface, geometry.size),
            },
            timeline,
        ),
        Err(err) => tracing::debug!("panel closes without its animation: {err}"),
    }
    session.request_redraw();
}

fn animated(state: &LayerSurfaceCachedState) -> bool {
    matches!(state.layer, Layer::Top | Layer::Overlay)
        && state.keyboard_interactivity != KeyboardInteractivity::None
        && !matches!(state.exclusive_zone, ExclusiveZone::Exclusive(_))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launchers_are_animated_and_bars_and_notifications_are_not() {
        let launcher = LayerSurfaceCachedState {
            layer: Layer::Overlay,
            keyboard_interactivity: KeyboardInteractivity::Exclusive,
            ..Default::default()
        };
        assert!(animated(&launcher));
        assert!(!animated(&LayerSurfaceCachedState {
            keyboard_interactivity: KeyboardInteractivity::None,
            ..launcher
        }));
        assert!(!animated(&LayerSurfaceCachedState {
            exclusive_zone: ExclusiveZone::Exclusive(30),
            ..launcher
        }));
        assert!(!animated(&LayerSurfaceCachedState {
            layer: Layer::Bottom,
            ..launcher
        }));
    }
}
