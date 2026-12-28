use std::path::PathBuf;

use serde::{Deserialize, Serialize};

macro_rules! id_type {
    ($name:ident) => {
        #[derive(
            Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(u64);

        impl $name {
            pub const fn new(value: u64) -> Self {
                Self(value)
            }
            pub const fn get(self) -> u64 {
                self.0
            }
        }

        impl From<u64> for $name {
            fn from(value: u64) -> Self {
                Self(value)
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id_type!(WindowId);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub compositor_version: String,
    pub api_version: u32,
    pub capabilities: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DpmsCommand {
    Off,
    On,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowMoveDirection {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowSelector {
    Focused,
    Latest,
    Id(WindowId),
    Title(String),
    App(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorTarget {
    Direction(Direction),
    Output(String),
}

/// Rectangle relative to an output's top-left, measured in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Options for local screenshots. Saved-image notifications are enabled by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureOptions {
    /// Suppress the saved-image notification, including its preview and Copy/Open actions.
    /// Interactive selection is still required when the target is incomplete.
    pub silent: bool,
}

/// Fully specified targets capture without selection UI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureTarget {
    Menu {
        output: Option<String>,
    },
    Screen {
        output: Option<String>,
    },
    Window {
        window_id: WindowId,
    },
    Region {
        output: Option<String>,
        rect: Option<CaptureRect>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureOutcome {
    Saved(PathBuf),
    Cancelled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowKind {
    Surface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowRole {
    NormalToplevel,
    Dialog,
    Popup,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowProtocolFamily {
    XdgToplevel,
    XdgPopup,
    Xwayland,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: WindowId,
    pub title: String,
    pub app_id: Option<String>,
    pub output: Option<String>,
    /// The number of its workspace on that output.
    pub workspace: u8,
    pub kind: WindowKind,
    pub visible: bool,
    pub focused: bool,
    pub latest: bool,
    /// When it last got the focus, only for comparing: more is more recent.
    /// `None` if it never had it.
    #[serde(default)]
    pub last_focus: Option<u64>,
    pub pinned: bool,
    pub role: WindowRole,
    pub protocol_family: WindowProtocolFamily,
    pub modal: bool,
    pub parent: Option<WindowId>,
    pub transient_for: Option<WindowId>,
    pub child_popup_count: usize,
    /// Whether it is a tile.
    pub tiled: bool,
    /// Its middle in the Field, and its size there without a titlebar.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    /// Where all of it is on its monitor, or `None` while no part of it is there.
    pub screen: Option<ScreenRect>,
}

/// Where something is on its monitor, from the top-left corner in logical
/// pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// What a monitor shows: a part of the Field, and windows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ScreenInfo {
    pub output: String,
    pub workspace: u8,
    pub view: ViewInfo,
    /// The windows on screen, from the bottom one to the top one.
    pub windows: Vec<ScreenWindow>,
}

/// The part of the Field a monitor shows. A place in the Field is on screen at
/// its distance from the top-left corner here, times the zoom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewInfo {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenWindow {
    pub id: WindowId,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverviewState {
    Closed,
    Opening,
    Open,
    Closing,
}

/// Where the desktop of a monitor is in the overview, or is going.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverviewInfo {
    pub output: String,
    pub state: OverviewState,
    /// Where the desktop will be once it is at rest.
    pub frame: ScreenRect,
    pub duration_ms: u32,
    /// The control points of the curve it moves along, as in CSS.
    pub curve: Option<[f64; 4]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModeInfo {
    pub width: i32,
    pub height: i32,
    pub refresh_millihz: i32,
    pub preferred: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputInfo {
    pub name: String,
    pub modes: Vec<ModeInfo>,
    pub current_mode: Option<usize>,
    pub offset_x: i32,
    pub offset_y: i32,
    /// Physical pixels per logical desktop unit.
    #[serde(default = "default_output_scale")]
    pub scale: f64,
    pub vrr: String,
    pub vrr_supported: bool,
    pub vrr_active: bool,
    /// Whether it is the one in use, where new windows open.
    #[serde(default)]
    pub focused: bool,
}

fn default_output_scale() -> f64 {
    1.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    pub sequence: u64,
    pub outputs: Vec<OutputInfo>,
    pub windows: Vec<WindowInfo>,
    pub workspaces: Vec<WorkspaceInfo>,
    pub config_path: Option<PathBuf>,
    pub screens: Vec<ScreenInfo>,
}

/// A workspace of an output, by its number from 1 or by its name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceTarget {
    Number(u8),
    Name(String),
}

impl From<u8> for WorkspaceTarget {
    fn from(number: u8) -> Self {
        Self::Number(number)
    }
}

impl From<&str> for WorkspaceTarget {
    fn from(name: &str) -> Self {
        Self::Name(name.to_string())
    }
}

impl From<WorkspaceTarget> for halley_ipc::WorkspaceTarget {
    fn from(v: WorkspaceTarget) -> Self {
        match v {
            WorkspaceTarget::Number(number) => Self::Number(number),
            WorkspaceTarget::Name(name) => Self::Name(name),
        }
    }
}

/// One of the numbered workspaces of an output.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub output: String,
    /// From 1, in the order of the output's workspaces.
    pub number: u8,
    /// Its name in the config, if it has one.
    pub name: Option<String>,
    /// Whether the output shows it now.
    pub showing: bool,
    pub windows: usize,
    /// An app on it asked for attention while it was hidden.
    pub urgent: bool,
}

impl From<halley_ipc::WorkspaceInfo> for WorkspaceInfo {
    fn from(v: halley_ipc::WorkspaceInfo) -> Self {
        Self {
            output: v.output,
            number: v.number,
            name: v.name,
            showing: v.showing,
            windows: v.windows,
            urgent: v.urgent,
        }
    }
}

impl From<halley_ipc::ModeInfo> for ModeInfo {
    fn from(v: halley_ipc::ModeInfo) -> Self {
        Self {
            width: v.width,
            height: v.height,
            refresh_millihz: v.refresh_millihz,
            preferred: v.preferred,
        }
    }
}

impl From<halley_ipc::OutputInfo> for OutputInfo {
    fn from(v: halley_ipc::OutputInfo) -> Self {
        Self {
            name: v.name,
            modes: v.modes.into_iter().map(Into::into).collect(),
            current_mode: v.current_mode,
            offset_x: v.offset_x,
            offset_y: v.offset_y,
            scale: v.scale,
            vrr: v.vrr,
            vrr_supported: v.vrr_supported,
            vrr_active: v.vrr_active,
            focused: v.focused,
        }
    }
}

impl From<halley_ipc::WindowInfo> for WindowInfo {
    fn from(v: halley_ipc::WindowInfo) -> Self {
        Self {
            id: WindowId(v.id),
            title: v.title,
            app_id: v.app_id,
            output: v.output,
            workspace: v.workspace,
            kind: match v.kind {
                halley_ipc::WindowKind::Surface => WindowKind::Surface,
            },
            visible: v.visible,
            focused: v.focused,
            latest: v.latest,
            last_focus: v.last_focus,
            pinned: v.pinned,
            role: match v.role {
                halley_ipc::WindowRole::NormalToplevel => WindowRole::NormalToplevel,
                halley_ipc::WindowRole::Dialog => WindowRole::Dialog,
                halley_ipc::WindowRole::Popup => WindowRole::Popup,
                halley_ipc::WindowRole::Unknown => WindowRole::Unknown,
            },
            protocol_family: match v.protocol_family {
                halley_ipc::WindowProtocolFamily::XdgToplevel => WindowProtocolFamily::XdgToplevel,
                halley_ipc::WindowProtocolFamily::XdgPopup => WindowProtocolFamily::XdgPopup,
                halley_ipc::WindowProtocolFamily::Xwayland => WindowProtocolFamily::Xwayland,
                halley_ipc::WindowProtocolFamily::Unknown => WindowProtocolFamily::Unknown,
            },
            modal: v.modal,
            parent: v.parent.and_then(|r| r.window_id).map(WindowId),
            transient_for: v.transient_for.and_then(|r| r.window_id).map(WindowId),
            child_popup_count: v.child_popup_count,
            tiled: v.tiled,
            x: v.pos_x,
            y: v.pos_y,
            width: v.width,
            height: v.height,
            screen: v.screen.map(|rect| ScreenRect {
                x: rect.x,
                y: rect.y,
                width: rect.width,
                height: rect.height,
            }),
        }
    }
}

impl From<halley_ipc::OverviewInfo> for OverviewInfo {
    fn from(v: halley_ipc::OverviewInfo) -> Self {
        Self {
            output: v.output,
            state: match v.state {
                halley_ipc::OverviewState::Closed => OverviewState::Closed,
                halley_ipc::OverviewState::Opening => OverviewState::Opening,
                halley_ipc::OverviewState::Open => OverviewState::Open,
                halley_ipc::OverviewState::Closing => OverviewState::Closing,
            },
            frame: ScreenRect {
                x: v.frame.x,
                y: v.frame.y,
                width: v.frame.width,
                height: v.frame.height,
            },
            duration_ms: v.duration_ms,
            curve: v.curve,
        }
    }
}

impl From<halley_ipc::ScreenInfo> for ScreenInfo {
    fn from(v: halley_ipc::ScreenInfo) -> Self {
        Self {
            output: v.output,
            workspace: v.workspace,
            view: ViewInfo {
                x: v.view.x,
                y: v.view.y,
                width: v.view.width,
                height: v.view.height,
                zoom: v.view.zoom,
            },
            windows: v
                .windows
                .into_iter()
                .map(|window| ScreenWindow {
                    id: WindowId(window.id),
                    x: window.rect.x,
                    y: window.rect.y,
                    width: window.rect.width,
                    height: window.rect.height,
                })
                .collect(),
        }
    }
}

impl From<halley_ipc::StateSnapshot> for Snapshot {
    fn from(v: halley_ipc::StateSnapshot) -> Self {
        Self {
            sequence: v.sequence,
            outputs: v.outputs.into_iter().map(Into::into).collect(),
            windows: v.windows.into_iter().map(Into::into).collect(),
            workspaces: v.workspaces.into_iter().map(Into::into).collect(),
            config_path: v.config_path.map(PathBuf::from),
            screens: v.screens.into_iter().map(Into::into).collect(),
        }
    }
}
