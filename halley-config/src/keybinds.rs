use halley_core::workspace::WorkspaceTarget;

/// The base `mod` key a keybind chord is built on. Generic and physical-side
/// variants are retained so `mod "lsuper"` remains distinct from `super`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModifierKey {
    Super,
    LeftSuper,
    RightSuper,
    Alt,
    LeftAlt,
    RightAlt,
    Ctrl,
    LeftCtrl,
    RightCtrl,
    Shift,
    LeftShift,
    RightShift,
}

/// A resolved modifier combination for a single keybind (the base `mod` plus
/// any extra modifiers in the chord, e.g. `mod+shift+e`).
///
/// Generic flags match either physical side. Side flags require that exact
/// key, using the compositor's raw evdev/XKB keycode tracking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub left_shift: bool,
    pub right_shift: bool,
    pub ctrl: bool,
    pub left_ctrl: bool,
    pub right_ctrl: bool,
    pub alt: bool,
    pub left_alt: bool,
    pub right_alt: bool,
    pub super_key: bool,
    pub left_super: bool,
    pub right_super: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BindingScope {
    #[default]
    Global,
    Field,
    /// While the focused window is a tile. Comes before the wider scopes when
    /// a chord is bound in both.
    Tile,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusCycleDirection {
    Forward,
    Backward,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MonitorTarget {
    Direction(Direction),
    Output(String),
}

/// What a keybind does. Grows alongside whatever `halley-wl` actually wires
/// up next. `ZoomIn` exists to walk back a `ZoomOut` one step at a time, but
/// it's not a general "magnify past 1.0x" action - the 1.0x ceiling is
/// enforced independently of this enum (`Camera::clamp_view_size`, called
/// with a hardcoded `zoom_max` of `1.0` at every call site in
/// `src/input/zoom.rs`), so `ZoomIn` can never push past it no matter how
/// many times it's pressed. At 1.0x it's simply a no-op.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Quit,
    CloseFocusedWindow,
    ToggleFullscreen,
    ToggleFieldMaximize,
    ToggleFocusedPin,
    /// Hide the pinned windows of a monitor, or show them again.
    TogglePinsHidden,
    /// Zoom every Field monitor out to fit everything on it, or zoom back.
    ZoomFit,
    /// Turn the bounce of windows returning from Decay on or off until the
    /// config is next loaded.
    DecayBounceToggle,
    /// Browse the windows out of sight, or stop.
    Browse,
    /// Send a brought window back where it came from.
    BringBack,
    /// Turn tiling on or off for the workspace on show.
    Tiling,
    /// Make the focused window float, or give it a tile.
    TileToggle,
    /// Put the focused window behind the tiles.
    DropBehind,
    /// Get the window back that went behind the tiles last.
    FetchBehind,
    /// Stack the focused tile and its neighbour, or put them side by side.
    TileFlip,
    /// Give all tiles equal shares.
    TileEven,
    /// Undo the last change to the tiles on show.
    TileUndo,
    /// Trade places with what lines up on a side, share the room of a tile that
    /// does not, or take that whole side.
    TileMove(Direction),
    /// Trade places with the tile on a side, whatever its size.
    TileTrade(Direction),
    /// Pick up the focused window.
    CarryPickUp,
    /// Put down the window picked up last.
    CarryDrop,
    /// Put down everything carried on this monitor.
    CarryScatter,
    /// Open the drawer and select in it with the keyboard, or hide it.
    CarryDrawer,
    FocusCycle(FocusCycleDirection),
    FocusDirection(Direction),
    /// Move the focused or most-recent Field window by one placement step.
    MoveWindow(Direction),
    /// Move along the requested axis by up to a positive number of Field units.
    MoveWindowBy {
        direction: Direction,
        distance: u32,
    },
    TransferWindow(Direction),
    /// Show a workspace on the current monitor.
    Workspace(WorkspaceTarget),
    /// Send the focused window to a workspace on its own monitor.
    MoveToWorkspace(WorkspaceTarget),
    PanField(Direction),
    /// Resize the focused Field window by one placement step. Left and up
    /// shrink; right and down grow.
    ResizeWindow(Direction),
    /// Begin an interactive compositor move for the window under the pointer,
    /// falling back to Field panning when the grab starts on empty background.
    PointerMoveWindow,
    /// Begin an interactive compositor resize for the window under the pointer.
    PointerResizeWindow,
    /// Pan the Field from an empty-background pointer drag.
    PointerPanField,
    /// Pan the Field from a pointer drag that may begin anywhere on an output:
    /// over windows and titlebars as well as empty background. It declines (and the press reaches the client) only while
    /// fullscreen or Field maximize owns the camera, over shell layers such as panels and overlays, and while a
    /// client holds a pointer lock or confinement.
    PointerPanFieldAlways,
    /// Keep a grabbed window on its output and pan that Field after dwelling
    /// against an edge.
    PointerDragPan,
    CenterLastFocused,
    MonitorFocus(MonitorTarget),
    Reload,
    OpenTerminal,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    Screenshot,
    /// A user-provided command line. This is the fallback for every action
    /// string that is not one of Halley's compositor actions.
    Spawn(String),
}

impl Action {
    /// Whether a compact keybind repeats when it does not provide an explicit
    /// `repeat` override. Continuous navigation and geometry actions repeat;
    /// destructive, modal, toggle, and process-launching actions do not.
    pub fn repeats_by_default(&self) -> bool {
        matches!(
            self,
            Self::FocusCycle(_)
                | Self::FocusDirection(_)
                | Self::MoveWindow(_)
                | Self::MoveWindowBy { .. }
                | Self::PanField(_)
                | Self::ResizeWindow(_)
                | Self::MonitorFocus(_)
                | Self::ZoomIn
                | Self::ZoomOut
        )
    }

    pub fn default_scope(&self) -> BindingScope {
        match self {
            Self::MoveWindow(_)
            | Self::MoveWindowBy { .. }
            | Self::TransferWindow(_)
            | Self::PanField(_)
            | Self::ResizeWindow(_)
            | Self::ToggleFocusedPin => BindingScope::Field,
            Self::PointerPanField | Self::PointerPanFieldAlways | Self::PointerDragPan => {
                BindingScope::Field
            }
            Self::TileFlip | Self::TileEven | Self::TileMove(_) | Self::TileTrade(_) => {
                BindingScope::Tile
            }
            _ => BindingScope::Global,
        }
    }
}

/// A single parsed keybind, including the presentation context in which it is
/// active. Duplicate chords are valid when their scopes do not overlap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybind {
    pub scope: BindingScope,
    pub modifiers: Modifiers,
    pub key: String,
    pub action: Action,
    /// Whether holding this keyboard trigger repeats the action using the
    /// compositor's configured input repeat delay and rate.
    pub repeat: bool,
}

/// The whole (currently keybinds-only) parsed config.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    pub modifier: ModifierKey,
    pub binds: Vec<Keybind>,
}

impl Default for Keybinds {
    /// Parse the same template written by the bootstrap path so the runtime
    /// fallback and fresh-install config cannot drift apart.
    fn default() -> Self {
        let config = rune_cfg::RuneConfig::from_str(crate::bootstrap::DEFAULT_CONFIG)
            .expect("embedded default config must remain valid");
        crate::parse::parse_keybinds(&config).expect("embedded default keybinds must remain valid")
    }
}
