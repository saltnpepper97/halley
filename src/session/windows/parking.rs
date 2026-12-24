//! Taking windows off screen with their workspace, and bringing them back.
//!
//! A parked window stays mapped as far as its app is concerned. It leaves the
//! `Space`, so nothing draws it or sends it input, and its `WindowRecord` keeps
//! its place, stacking and pending presentation until its workspace shows.

use halley_core::field::WindowId;
use halley_core::workspace::WorkspaceNumber;
use smithay::desktop::Window;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{IsAlive, Logical, Point};

use super::{Session, SessionDriver};
use crate::window::records::{FullscreenWant, Parked, PresentationWants, WindowRecord};

/// An X11 menu or tooltip that left with the window it belongs to.
pub(crate) struct ParkedPopup {
    owner: u32,
    window: Window,
    location: Point<i32, Logical>,
}

/// Bottom-to-top position of every window in the `Space`.
fn stack_index<D: SessionDriver>(session: &Session<D>, record: &WindowRecord) -> usize {
    session
        .wayland
        .space
        .elements()
        .position(|window| window == &record.window)
        .unwrap_or(0)
}

pub(super) fn park<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    workspace: WorkspaceNumber,
) {
    let Some(record) = session.windows.record(id).cloned() else {
        return;
    };
    if record.parked.is_some() {
        return;
    }
    let stack_index = stack_index(session, &record);
    if record.attached {
        take_off_screen(session, id, &record);
    }
    session.windows.park(
        id,
        Parked {
            workspace,
            stack_index,
            wants: PresentationWants::default(),
        },
    );
}

fn take_off_screen<D: SessionDriver>(
    session: &mut Session<D>,
    id: WindowId,
    record: &WindowRecord,
) {
    let surface = &record.surface;
    // Nothing is left to animate, so any transition is over.
    session.finish_x11_fullscreen_presentation(surface);
    session.window_animations.remove(surface);
    // One put down somewhere else is no tile there, and must not go below the
    // windows it lands on.
    session.wayland.managed_windows.leave_layer(surface);
    session.render.fullscreen_textures.remove(surface);
    super::cancel_grab_for_surface(session, surface);
    super::touch::cancel_surface(session, surface);
    super::gesture::cancel_surface(session, surface);
    super::pointer::prepare_unmap(session, surface);
    session.fullscreen.set_offstage(surface, true);
    if let Some(geometry) = session.wayland.space.element_geometry(&record.window)
        && let Some(record) = session.windows.record_mut(id)
    {
        record.geometry = geometry;
    }
    if record.window.set_activated(false)
        && let Some(toplevel) = record.window.toplevel()
        && toplevel.is_initial_configure_sent()
    {
        toplevel.send_pending_configure();
    }
    park_popups(session, &record.window);
    session.wayland.space.unmap_elem(&record.window);
    if record.window.toplevel().is_some() {
        session
            .wayland
            .offstage
            .insert(surface.clone(), record.window.clone());
    }
    if session.wayland.focused_window.as_ref() == Some(surface) {
        session.wayland.focused_window = None;
    }
}

fn park_popups<D: SessionDriver>(session: &mut Session<D>, owner: &Window) {
    let Some(owner) = crate::xwayland::window_xid(owner) else {
        return;
    };
    session
        .workspaces
        .popups
        .retain(|popup| popup.window.alive());
    let popups = session
        .wayland
        .space
        .elements()
        .filter(|window| crate::wayland::window_presentation_owner(window) == Some(owner))
        .cloned()
        .collect::<Vec<_>>();
    for window in popups {
        if let Some(location) = session.wayland.space.element_location(&window) {
            session.wayland.space.unmap_elem(&window);
            session.workspaces.popups.push(ParkedPopup {
                owner,
                window,
                location,
            });
        }
    }
}

/// Bring parked windows back, lowest first, and return what was asked of them
/// meanwhile. The caller applies those with [`apply_wants`] once the camera
/// belongs to the workspace again.
pub(super) fn unpark<D: SessionDriver>(
    session: &mut Session<D>,
    mut ids: Vec<WindowId>,
) -> Vec<(WindowId, PresentationWants)> {
    ids.sort_by_key(|id| {
        session
            .windows
            .record(*id)
            .and_then(|record| record.parked)
            .map_or(0, |parked| parked.stack_index)
    });
    let mut wanted = Vec::new();
    for id in ids {
        let Some(parked) = session.windows.unpark(id) else {
            continue;
        };
        let Some(record) = session.windows.record(id).cloned() else {
            continue;
        };
        if !record.attached {
            continue;
        }
        put_on_screen(session, &record);
        if parked.wants != PresentationWants::default() {
            wanted.push((id, parked.wants));
        }
    }
    wanted
}

fn put_on_screen<D: SessionDriver>(session: &mut Session<D>, record: &WindowRecord) {
    session
        .wayland
        .space
        .map_element(record.window.clone(), record.geometry.loc, false);
    session.wayland.offstage.remove(&record.surface);
    // A decoration reload only reaches X11 windows in the `Space`.
    session.xwayland.sync_frame_extents(
        &record.window,
        &session.settings.decorations,
        &session.settings.font,
    );
    session.fullscreen.set_offstage(&record.surface, false);
    // The app may have finished a fullscreen change while nobody looked.
    session.retry_native_fullscreen_commit(
        &record.surface,
        &record.window,
        crate::frame_clock::monotonic_now(),
    );
    crate::xwayland::sync_position(session, &record.window);
    if let Some(owner) = crate::xwayland::window_xid(&record.window) {
        let (mine, others) = std::mem::take(&mut session.workspaces.popups)
            .into_iter()
            .partition::<Vec<_>, _>(|popup| popup.owner == owner);
        session.workspaces.popups = others;
        for popup in mine {
            if popup.window.alive()
                && crate::xwayland::is_mapped(&popup.window)
                && session
                    .wayland
                    .space
                    .element_location(&popup.window)
                    .is_none()
            {
                session
                    .wayland
                    .space
                    .map_element(popup.window, popup.location, false);
            }
        }
    }
}

pub(super) fn apply_wants<D: SessionDriver>(
    session: &mut Session<D>,
    wanted: Vec<(WindowId, PresentationWants)>,
) {
    for (id, wants) in wanted {
        let Some(record) = session.windows.record(id).cloned() else {
            continue;
        };
        if let Some(maximized) = wants.maximized {
            super::set_surface_field_maximized(session, &record.surface, maximized);
        }
        match wants.fullscreen {
            Some(FullscreenWant {
                entering,
                by_client: true,
            }) => super::protocol::client_fullscreen(session, &record.window, entering),
            Some(FullscreenWant {
                entering,
                by_client: false,
            }) if entering != session.fullscreen.is_fullscreen_or_pending(&record.surface) => {
                super::set_record_fullscreen(session, record, entering);
            }
            _ => {}
        }
    }
}

/// Remember a presentation change for a window whose workspace is not showing.
/// Returns whether it was remembered: `false` means the caller applies it now.
pub(crate) fn defer_fullscreen<D: SessionDriver>(
    session: &mut Session<D>,
    surface: &WlSurface,
    want: FullscreenWant,
) -> bool {
    defer(session, surface, |wants| wants.fullscreen = Some(want))
}

pub(crate) fn defer_maximized<D: SessionDriver>(
    session: &mut Session<D>,
    surface: &WlSurface,
    maximized: bool,
) -> bool {
    defer(session, surface, |wants| wants.maximized = Some(maximized))
}

fn defer<D: SessionDriver>(
    session: &mut Session<D>,
    surface: &WlSurface,
    change: impl FnOnce(&mut PresentationWants),
) -> bool {
    let Some(parked) = session
        .windows
        .id_for_surface(surface)
        .and_then(|id| session.windows.record_mut(id))
        .and_then(|record| record.parked.as_mut())
    else {
        return false;
    };
    change(&mut parked.wants);
    true
}
