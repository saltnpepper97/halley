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
    TogglePinsHidden,
    ZoomFit,
    FocusCycle(halley_config::FocusCycleDirection),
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
    DecayBounceToggle,
    Browse,
    BringBack,
    Tiling,
    TileToggle,
    DropBehind,
    FetchBehind,
    TileFlip,
    TileEven,
    TileUndo,
    TileMove(halley_config::Direction),
    TileTrade(halley_config::Direction),
    CarryPickUp,
    CarryDrop,
    CarryScatter,
    CarryDrawer,
    MonitorFocus(halley_config::MonitorTarget),
    Workspace(halley_config::WorkspaceTarget),
    MoveToWorkspace(halley_config::WorkspaceTarget),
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
        Action::TogglePinsHidden => return SessionControl::TogglePinsHidden,
        Action::ZoomFit => return SessionControl::ZoomFit,
        Action::FocusCycle(direction) => return SessionControl::FocusCycle(direction),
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
            tracing::warn!("keybinds: pointer grab action used outside a pointer-button binding")
        }
        Action::CenterLastFocused => return SessionControl::CenterLastFocused,
        Action::MonitorFocus(direction) => return SessionControl::MonitorFocus(direction),
        Action::Workspace(target) => return SessionControl::Workspace(target),
        Action::MoveToWorkspace(target) => return SessionControl::MoveToWorkspace(target),
        Action::Reload => return SessionControl::Reload,
        Action::DecayBounceToggle => return SessionControl::DecayBounceToggle,
        Action::Browse => return SessionControl::Browse,
        Action::BringBack => return SessionControl::BringBack,
        Action::Tiling => return SessionControl::Tiling,
        Action::TileToggle => return SessionControl::TileToggle,
        Action::DropBehind => return SessionControl::DropBehind,
        Action::FetchBehind => return SessionControl::FetchBehind,
        Action::TileFlip => return SessionControl::TileFlip,
        Action::TileEven => return SessionControl::TileEven,
        Action::TileUndo => return SessionControl::TileUndo,
        Action::TileMove(direction) => return SessionControl::TileMove(direction),
        Action::TileTrade(direction) => return SessionControl::TileTrade(direction),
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
            None => tracing::warn!("keybinds: no terminal configured or found on PATH"),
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
