//! Translate configured actions into session commands.

use std::ffi::OsStr;

use halley_config::Action;
use halley_core::camera::Camera;

use crate::session::{environment, spawn};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SessionControl {
    Continue,
    Quit,
    CloseFocusedWindow,
    Screenshot,
    ToggleFullscreen,
    ToggleFieldMaximize,
    ToggleFocusedPin,
    ZoomFit,
    FocusCycle(halley_config::FocusCycleDirection),
    Trail(halley_config::TrailDirection),
    FocusDirection(halley_config::Direction),
    MoveWindow(halley_config::Direction),
    MoveWindowBy {
        direction: halley_config::Direction,
        distance: u32,
    },
    TransferWindow(halley_config::Direction),
    PanField(halley_config::Direction),
    ResizeWindow(halley_config::Direction),
    CenterLastFocused,
    BearingsShow,
    BearingsToggle,
    DecayBounceToggle,
    Bring,
    BringBack,
    Join,
    JoinSwap,
    JoinRotate,
    JoinEqualize,
    JoinFit,
    CarryPickUp,
    CarryDrop,
    CarryScatter,
    CarryDrawer,
    MonitorFocus(halley_config::MonitorTarget),
    Workspace(halley_config::WorkspaceNumber),
    MoveToWorkspace(halley_config::WorkspaceNumber),
    Reload,
}

#[derive(Clone, Copy)]
pub(super) struct SpawnContext<'a> {
    pub(super) socket_name: &'a OsStr,
    pub(super) x11_display: Option<&'a OsStr>,
    pub(super) cursor_size: u8,
    pub(super) environment: &'a environment::LaunchEnvironment,
}

/// Interprets every configured action once for both session backends.
/// Backends provide the camera selected by their own output routing and
/// translate the returned quit request into their loop's native mechanism.
pub(super) fn dispatch_action(
    action: Action,
    terminal_command: Option<&str>,
    spawn_context: SpawnContext<'_>,
    camera: Option<&mut Camera>,
    zoom: &halley_config::Zoom,
) -> SessionControl {
    match action {
        Action::Quit => return SessionControl::Quit,
        Action::CloseFocusedWindow => return SessionControl::CloseFocusedWindow,
        Action::ToggleFullscreen => return SessionControl::ToggleFullscreen,
        Action::ToggleFieldMaximize => return SessionControl::ToggleFieldMaximize,
        Action::ToggleFocusedPin => return SessionControl::ToggleFocusedPin,
        Action::ZoomFit => return SessionControl::ZoomFit,
        Action::FocusCycle(direction) => return SessionControl::FocusCycle(direction),
        Action::Trail(direction) => return SessionControl::Trail(direction),
        Action::FocusDirection(direction) => return SessionControl::FocusDirection(direction),
        Action::TransferWindow(direction) => return SessionControl::TransferWindow(direction),
        Action::PanField(direction) => return SessionControl::PanField(direction),
        Action::MoveWindow(direction) => return SessionControl::MoveWindow(direction),
        Action::MoveWindowBy {
            direction,
            distance,
        } => {
            return SessionControl::MoveWindowBy {
                direction,
                distance,
            };
        }
        Action::ResizeWindow(direction) => return SessionControl::ResizeWindow(direction),
        Action::PointerMoveWindow
        | Action::PointerResizeWindow
        | Action::PointerPanField
        | Action::PointerPanFieldAlways
        | Action::PointerDragPan => {
            eventline::warn!("keybinds: pointer grab action used outside a pointer-button binding")
        }
        Action::CenterLastFocused => return SessionControl::CenterLastFocused,
        Action::MonitorFocus(direction) => return SessionControl::MonitorFocus(direction),
        Action::Workspace(number) => return SessionControl::Workspace(number),
        Action::MoveToWorkspace(number) => return SessionControl::MoveToWorkspace(number),
        Action::Reload => return SessionControl::Reload,
        Action::BearingsShow => return SessionControl::BearingsShow,
        Action::BearingsToggle => return SessionControl::BearingsToggle,
        Action::DecayBounceToggle => return SessionControl::DecayBounceToggle,
        Action::Bring => return SessionControl::Bring,
        Action::BringBack => return SessionControl::BringBack,
        Action::Join => return SessionControl::Join,
        Action::JoinSwap(_) => return SessionControl::JoinSwap,
        Action::JoinRotate => return SessionControl::JoinRotate,
        Action::JoinEqualize => return SessionControl::JoinEqualize,
        Action::JoinFit => return SessionControl::JoinFit,
        Action::CarryPickUp => return SessionControl::CarryPickUp,
        Action::CarryDrop => return SessionControl::CarryDrop,
        Action::CarryScatter => return SessionControl::CarryScatter,
        Action::CarryDrawer => return SessionControl::CarryDrawer,
        Action::OpenTerminal => match terminal_command {
            Some(command) => spawn::spawn_detached(
                command,
                spawn_context.socket_name,
                spawn_context.x11_display,
                spawn_context.cursor_size,
                spawn_context.environment,
            ),
            None => eventline::warn!("keybinds: no terminal configured or found on PATH"),
        },
        Action::ZoomOut => {
            if let Some(camera) = camera {
                crate::input::zoom::zoom_out(camera, zoom);
            }
        }
        Action::ZoomIn => {
            if let Some(camera) = camera {
                crate::input::zoom::zoom_in(camera, zoom);
            }
        }
        Action::ZoomReset => {
            if let Some(camera) = camera {
                camera.reset_zoom_target();
            }
        }
        Action::Screenshot => return SessionControl::Screenshot,
        Action::Spawn(command) => spawn::spawn_detached(
            &command,
            spawn_context.socket_name,
            spawn_context.x11_display,
            spawn_context.cursor_size,
            spawn_context.environment,
        ),
    }
    SessionControl::Continue
}
