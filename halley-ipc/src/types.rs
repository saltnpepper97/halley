use serde::{Deserialize, Serialize};

/// Bumped whenever `Request`/`Response` change shape. `postcard` encodes
/// enum variants positionally (by index, not by name), so unlike the tidy
/// config parsers elsewhere in this project, adding a variant anywhere but
/// the end of `Request`/`Response` silently breaks wire-compatibility with
/// a differently-versioned build - worth remembering as this grows, not
/// solved here (this first pass has nothing to negotiate against yet).
/// Variants added at the end leave it alone; `ServerInfo::capabilities` tells a
/// newer client whether the compositor knows them.
pub const HALLEY_IPC_VERSION: u32 = 31;
pub const HALLEY_API_VERSION: u32 = 2;

/// A request from `halleyctl`, the portal backend, or another local client.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Request {
    Outputs,
    Version,
    Screenshot(ScreenshotRequest),
    CancelScreenshot {
        request_handle: String,
    },
    ChooseSource(SourceChooserRequest),
    CancelSourceChooser {
        request_handle: String,
    },
    RegisterDmabuf(RegisterDmabufRequest),
    RemoveDmabuf {
        stream_handle: String,
        buffer_id: u64,
    },
    CaptureFrame(CaptureFrameRequest),
    Window(WindowRequest),
    Workspace(WorkspaceRequest),
    Quit,
    ConfigPath,
    Dpms {
        command: DpmsCommand,
        output: Option<String>,
    },
    BeginWindowCast {
        window_id: u64,
    },
    CaptureCapabilities,
    /// Negotiate the external SDK contract before issuing API requests. Its
    /// position must never change, so a client of any version can be answered.
    Hello(HelloRequest),
    /// Turn this connection into a dedicated event stream.
    Subscribe(SubscribeRequest),
    ConfigReload,
    /// Free position, kept so the ones below do not move.
    Unused,
    LocalCapture(LocalCaptureRequest),
    Control(ControlRequest),
    Capture(CaptureRequest),
    CaptureWithOptions {
        target: CaptureRequest,
        silent: bool,
    },
    Tiling(TilingRequest),
    Browse(BrowseRequest),
    Carry(CarryRequest),
    Overview(OverviewRequest),
}

/// The compositor's reply to a `Request`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Response {
    Outputs(OutputsResponse),
    Version(VersionInfo),
    Screenshot(ScreenshotResponse),
    Source(SourceChooserResponse),
    Frame(CaptureFrameResponse),
    Ack,
    Error(String),
    WindowList(WindowListResponse),
    WindowInfo(WindowInfo),
    Workspaces(Vec<WorkspaceInfo>),
    ConfigPath(Option<String>),
    /// Free positions, kept so the ones below do not move.
    Unused,
    AlsoUnused,
    CaptureCapabilities(CaptureCapabilities),
    Hello(ServerInfo),
    Subscribed(StateSnapshot),
    Event(ApiEvent),
    /// Answers a mismatched `Hello`, so its position must never change either.
    ApiError(ServerError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerErrorKind {
    InvalidRequest,
    NotFound,
    Ambiguous,
    Unsupported,
    VersionMismatch,
    Busy,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerError {
    pub kind: ServerErrorKind,
    pub message: String,
}

impl ServerError {
    pub fn new(kind: ServerErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelloRequest {
    pub api_version: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub compositor_version: String,
    pub api_version: u32,
    pub ipc_protocol: u32,
    pub capabilities: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EventTopic {
    Outputs,
    Windows,
    WindowGeometry,
    Config,
    Workspaces,
    Screen,
    Overview,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscribeRequest {
    pub api_version: u32,
    pub topics: Vec<EventTopic>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StateSnapshot {
    pub sequence: u64,
    pub outputs: Vec<OutputInfo>,
    pub windows: Vec<WindowInfo>,
    pub workspaces: Vec<WorkspaceInfo>,
    pub config_path: Option<String>,
    pub screens: Vec<ScreenInfo>,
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
    /// 1 at rest, and less when zoomed out.
    pub zoom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenWindow {
    pub id: u64,
    pub rect: ScreenRect,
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ApiEvent {
    OutputAdded {
        sequence: u64,
        output: OutputInfo,
    },
    OutputChanged {
        sequence: u64,
        output: OutputInfo,
    },
    OutputRemoved {
        sequence: u64,
        name: String,
    },
    WindowAdded {
        sequence: u64,
        window: WindowInfo,
    },
    WindowChanged {
        sequence: u64,
        window: WindowInfo,
    },
    WindowGeometryChanged {
        sequence: u64,
        id: u64,
        pos_x: f32,
        pos_y: f32,
        width: f32,
        height: f32,
    },
    WindowRemoved {
        sequence: u64,
        id: u64,
    },
    ConfigReloaded {
        sequence: u64,
        accepted: bool,
    },
    /// Every workspace after a switch, or after a window came, went, or asked
    /// for attention.
    WorkspacesChanged {
        sequence: u64,
        workspaces: Vec<WorkspaceInfo>,
    },
    /// The view of a monitor or a window on it moved, as one.
    ScreenChanged {
        sequence: u64,
        screen: ScreenInfo,
    },
    /// The overview of a monitor set off somewhere or came to rest.
    OverviewChanged {
        sequence: u64,
        overview: OverviewInfo,
    },
}

impl ApiEvent {
    pub fn sequence(&self) -> u64 {
        match self {
            Self::OutputAdded { sequence, .. }
            | Self::OutputChanged { sequence, .. }
            | Self::OutputRemoved { sequence, .. }
            | Self::WindowAdded { sequence, .. }
            | Self::WindowChanged { sequence, .. }
            | Self::WindowGeometryChanged { sequence, .. }
            | Self::WindowRemoved { sequence, .. }
            | Self::ConfigReloaded { sequence, .. }
            | Self::WorkspacesChanged { sequence, .. }
            | Self::ScreenChanged { sequence, .. }
            | Self::OverviewChanged { sequence, .. } => *sequence,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmabufFormat {
    pub fourcc: u32,
    pub modifier: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureCapabilities {
    pub main_device: Option<u64>,
    pub dmabuf_formats: Vec<DmabufFormat>,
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
    Id(u64),
    Title(String),
    App(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowRequest {
    List {
        output: Option<String>,
    },
    Info {
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    Focus {
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    Move {
        direction: WindowMoveDirection,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    Close {
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    /// Directional movement by a chosen distance.
    MoveBy {
        direction: WindowMoveDirection,
        distance: u32,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    /// Exact Field placement of the client's top-left corner.
    MoveTo {
        x: i32,
        y: i32,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    /// Put a window in a state or take it out, or whichever it is not.
    SetState {
        state: WindowState,
        on: Option<bool>,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    /// Make a window a step wider, narrower, taller or shorter, or move the gap
    /// beside a tile.
    Resize {
        direction: ControlDirection,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WindowState {
    Fullscreen,
    Maximized,
    Pinned,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowKind {
    Surface,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowRole {
    NormalToplevel,
    Dialog,
    Popup,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WindowProtocolFamily {
    XdgToplevel,
    XdgPopup,
    Xwayland,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowRelationInfo {
    pub window_id: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: u64,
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
    pub last_focus: Option<u64>,
    pub pinned: bool,
    pub role: WindowRole,
    pub protocol_family: WindowProtocolFamily,
    pub modal: bool,
    pub parent: Option<WindowRelationInfo>,
    pub transient_for: Option<WindowRelationInfo>,
    pub child_popup_count: usize,
    /// Whether it is a tile.
    #[serde(default)]
    pub tiled: bool,
    /// Its middle in the Field, and its size there without a titlebar.
    pub pos_x: f32,
    pub pos_y: f32,
    pub width: f32,
    pub height: f32,
    /// Where all of it is on its monitor, with its titlebar and border, or
    /// `None` while no part of it is there.
    pub screen: Option<ScreenRect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowOutputGroup {
    pub output: String,
    pub windows: Vec<WindowInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowListResponse {
    pub outputs: Vec<WindowOutputGroup>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LocalCaptureMode {
    Menu,
    Region,
    Screen,
    Window,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalCaptureRequest {
    pub mode: LocalCaptureMode,
    pub output: Option<String>,
}

/// Output-relative rectangle in logical pixels, before display scaling.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// A complete target captures immediately; omitted screen/region targets use UI.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureRequest {
    Menu {
        output: Option<String>,
    },
    Screen {
        output: Option<String>,
    },
    Window {
        window_id: u64,
    },
    Region {
        output: Option<String>,
        rect: Option<CaptureRect>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlDirection {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MonitorFocusTarget {
    Direction(ControlDirection),
    Output(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlRequest {
    MonitorFocus(MonitorFocusTarget),
    WindowTransfer(ControlDirection),
    PanField(ControlDirection),
    /// Show the one-time Halley basics card again. Manual reopening is always
    /// allowed, independent of whether the first-run card was already
    /// dismissed.
    ShowBasics,
    /// Focus the nearest window on a side of the focused one.
    WindowFocus(ControlDirection),
    Zoom {
        change: ZoomChange,
        output: Option<String>,
    },
    /// Show or hide the pinned windows of an output, or whichever they are not.
    Pins {
        shown: Option<bool>,
        output: Option<String>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZoomChange {
    In,
    Out,
    Reset,
    /// Show every window of the workspace, or go back.
    Fit,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverviewRequest {
    /// Open or close it, or whichever it is not.
    Set { open: Option<bool> },
    /// Have the desktop shrink into a frame, with this room around it, for as long as
    /// this connection lasts. The newest one counts.
    Frame(OverviewRoom),
}

/// The room to keep free around the frame, in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Margins {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverviewRoom {
    pub margins: Margins,
    /// Monitors with margins of their own, by name.
    pub outputs: Vec<(String, Margins)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Where the desktop will be once it is at rest. All of the monitor when closed.
    pub frame: ScreenRect,
    /// How long it takes to get there, from when it set off. 0 is at once.
    pub duration_ms: u32,
    /// The control points of its curve, as in CSS. `None` for a spring.
    pub curve: Option<[f64; 4]>,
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

/// Workspaces are numbered from 1 on each output. Without an output, a
/// request means the selected one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceRequest {
    List {
        output: Option<String>,
    },
    Switch {
        target: WorkspaceTarget,
        output: Option<String>,
    },
    /// Move a window to a workspace of the output it is on.
    Move {
        target: WorkspaceTarget,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
}

/// What happens to the tiles of the workspace an output shows. Without an output,
/// a request means the selected one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TilingRequest {
    /// Turn tiling on or off, or to the other one.
    Set {
        on: Option<bool>,
        output: Option<String>,
    },
    /// Give a window a tile, or let it float.
    Tile {
        tiled: bool,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    /// Trade places with the tile on a side, or take that whole side.
    Move {
        direction: ControlDirection,
        selector: Option<WindowSelector>,
        output: Option<String>,
    },
    DropBehind {
        output: Option<String>,
    },
    FetchBehind {
        output: Option<String>,
    },
    Rotate {
        output: Option<String>,
    },
    Even {
        output: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BrowseRequest {
    /// Open or close the mosaic, or whichever it is not.
    Show {
        open: Option<bool>,
        output: Option<String>,
    },
    /// Bring a window to an output, or to the selected one.
    Bring {
        selector: WindowSelector,
        output: Option<String>,
    },
    /// Send a brought window back. Without a selector, the focused one or
    /// otherwise the last one brought.
    SendBack { selector: Option<WindowSelector> },
}

/// There is one drawer, on the output in use, so none of these name one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CarryRequest {
    PickUp {
        selector: Option<WindowSelector>,
    },
    /// Without a selector, the window picked up last.
    PutDown {
        selector: Option<WindowSelector>,
    },
    PutDownAll,
    /// Open the drawer and select in it, or hide it.
    Drawer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub output: String,
    pub number: u8,
    /// Its name in the config, if it has one.
    pub name: Option<String>,
    /// Whether its output shows it now.
    pub showing: bool,
    pub windows: usize,
    /// An app on it asked for attention while it was hidden.
    pub urgent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenshotTarget {
    Screen,
    Window,
    Area,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotRequest {
    pub request_handle: String,
    pub target: ScreenshotTarget,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScreenshotResponse {
    Saved { path: String },
    Cancelled,
    Failed { message: String },
}

pub const SOURCE_MONITOR: u32 = 1;
pub const SOURCE_WINDOW: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceChooserRequest {
    pub request_handle: String,
    pub source_types: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceChooserResponse {
    Selected(CaptureSource),
    Cancelled,
    Failed { message: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureSource {
    Monitor {
        name: String,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    },
    Window {
        window_id: u64,
        width: i32,
        height: i32,
    },
}

impl CaptureSource {
    pub fn width(&self) -> i32 {
        match self {
            Self::Monitor { width, .. } | Self::Window { width, .. } => *width,
        }
    }

    pub fn height(&self) -> i32 {
        match self {
            Self::Monitor { height, .. } | Self::Window { height, .. } => *height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CursorMode {
    Hidden,
    Embedded,
    Metadata,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DmabufPlane {
    pub fd_index: u32,
    pub plane_index: u32,
    pub offset: u32,
    pub stride: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterDmabufRequest {
    pub stream_handle: String,
    pub buffer_id: u64,
    pub width: i32,
    pub height: i32,
    pub format: u32,
    pub modifier: u64,
    pub flags: u32,
    pub planes: Vec<DmabufPlane>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaptureBuffer {
    MemFd {
        fd_index: u32,
        offset: u64,
        size: u64,
        stride: u32,
    },
    Dmabuf {
        buffer_id: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureFrameRequest {
    pub stream_handle: String,
    pub source: CaptureSource,
    pub cursor_mode: CursorMode,
    pub buffer: CaptureBuffer,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CursorMetadata {
    pub x: i32,
    pub y: i32,
    pub hotspot_x: i32,
    pub hotspot_y: i32,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptureFrameResponse {
    pub cursor: Option<CursorMetadata>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputsResponse {
    pub outputs: Vec<OutputInfo>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OutputInfo {
    pub name: String,
    /// Every mode advertised by the connector, in connector order.
    pub modes: Vec<ModeInfo>,
    /// Index of the active mode in `modes`, or `None` when this connected
    /// output could not be initialized.
    pub current_mode: Option<usize>,
    pub offset_x: i32,
    pub offset_y: i32,
    /// Pixels per logical desktop unit (1.5 means 150%).
    pub scale: f64,
    /// Configured VRR policy as "off", "on", or "auto".
    pub vrr: String,
    /// Whether the connector advertises usable variable-refresh support.
    pub vrr_supported: bool,
    /// Effective hardware state for the next submitted frame.
    pub vrr_active: bool,
    /// Whether it is the one in use, where new windows open.
    pub focused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModeInfo {
    pub width: i32,
    pub height: i32,
    /// Refresh rate in Smithay's lossless millihertz representation rather
    /// than an approximate floating value.
    pub refresh_millihz: i32,
    pub preferred: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VersionInfo {
    pub version: String,
    pub ipc_protocol: u32,
}
