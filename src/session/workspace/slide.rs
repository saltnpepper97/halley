//! Starting the slide between two workspaces.

use std::time::Duration;

use halley_core::workspace::Switch;
use smithay::output::Output;

use super::{Session, SessionDriver};
use crate::render::window_texture::WindowTexture;

/// Picture the windows on a monitor before its workspace leaves. `None` when
/// the slide is off or the picture could not be taken: the switch is then
/// immediate.
pub(super) fn capture<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
) -> Option<WindowTexture> {
    let animations = &session.settings.animations;
    if !animations.enabled || !animations.workspace.enabled || session.session_lock.active() {
        return None;
    }
    let geometry = session.wayland.space.output_geometry(output)?;
    let size = crate::render::output_physical_size(output);
    // One still fading away would be in the picture too.
    session.window_animations.cut_leaving();
    // Pinned windows stay while the picture slides away.
    let pinned = session
        .windows
        .records()
        .filter(|record| !record.tucked && super::pins::stays(session, record))
        .map(|record| record.window.clone())
        .collect::<Vec<_>>();
    let hide = |hidden| {
        for window in &pinned {
            crate::wayland::set_window_hidden(window, hidden);
        }
    };
    hide(true);
    let captured =
        crate::capture::with_render_request(session, false, |renderer, primary, request| {
            let elements = crate::render::scene::build_desktop_picture(
                renderer, output, primary, geometry, request,
            )?;
            crate::render::workspace_slide::picture(renderer, size, &elements)
        });
    hide(false);
    match captured {
        Ok(picture) => Some(picture),
        Err(err) => {
            tracing::warn!("workspaces: no slide, the outgoing picture failed: {err}");
            None
        }
    }
}

/// A higher number comes in from the right, a lower one from the left.
pub(super) fn start<D: SessionDriver>(
    session: &mut Session<D>,
    output: &Output,
    outgoing: WindowTexture,
    change: Switch,
    now: Duration,
) {
    let timeline =
        crate::animation::MotionTimeline::new(session.settings.animations.workspace.motion, now);
    session.render.workspace_slides.start(
        output.name(),
        outgoing,
        timeline,
        change.to > change.from,
    );
}
