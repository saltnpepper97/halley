mod aliases;
pub mod alt_tab;
pub mod animations;
pub mod attention;
pub mod background;
pub mod bootstrap;
pub mod browse;
pub mod carry;
pub mod chord;
mod color;
pub mod cursor;
pub mod debug;
pub mod decay;
pub mod decorations;
pub mod diagnostic;
pub mod effects;
pub mod field;
pub mod font;
pub mod input;
pub mod keybinds;
pub mod launch;
mod motion;
pub mod output;
pub mod overlays;
pub mod overview;
pub mod parse;
mod problem;
mod reader;
pub mod rules;
pub mod runtime;
pub mod screenshot;
mod suggest;
pub mod terminal;
pub mod tiling;
pub mod view;
pub mod workspaces;
pub mod zoom;

pub use alt_tab::AltTab;
pub use animations::{
    AltTabAnimation, Animations, FullscreenAnimation, MaximizeAnimation, OverlayAnimation,
    PinsAnimation, SmoothResizeAnimation, WindowCloseAnimation, WindowCloseAnimationType,
    WindowMoveAnimation, WindowOpenAnimation, WindowOpenAnimationType, WindowResizeAnimation,
    WorkspaceAnimation,
};
pub use attention::Attention;
pub use background::{Background, BackgroundColor, BackgroundFit, BackgroundMode};
pub use bootstrap::{DEFAULT_CONFIG, bootstrap_default_config_at, config_path};
pub use browse::Browse;
pub use carry::{Carry, CarrySide};
pub use chord::parse_chord;
pub use cursor::Cursor;
pub use debug::Debug;
pub use decay::Decay;
pub use decorations::{
    BorderColor, Decorations, TitlebarButtonPosition, TitlebarContentPosition, Titlebars,
};
pub use diagnostic::ConfigDiagnostic;
pub use effects::{
    Blur, BlurMethod, Effects, ShadowColor, ShadowLayer, Shadows, window_blur_enabled,
};
pub use field::{
    CloseRestorePan, EdgePan, Field, KeyMove, PinBadgeCorner, Pins, ScreenCorner, ZoomFit,
};
pub use font::Font;
pub use halley_core::workspace::{
    Layout as WorkspaceLayout, Layouts as WorkspaceLayouts, MAX_WORKSPACES, WorkspaceNumber,
    WorkspaceTarget,
};
pub use input::{
    AccelProfile, ClickMethod, DeviceKind, DeviceOverride, DeviceSettings, FocusMode,
    GestureAction, GestureBinding, GestureHoldBinding, GestureModifier, GestureScope,
    GestureSettings, GestureSwipeDirection, Input, InputParseError, KeyboardConfig, ScrollMethod,
    ScrollPanMode, TapButtonMap, parse_input,
};
pub use keybinds::{
    Action, BindingScope, Direction, FocusCycleDirection, Keybind, Keybinds, ModifierKey,
    Modifiers, MonitorTarget,
};
pub use launch::{Autostart, LaunchConfigError, parse_autostart, parse_env};
pub use motion::{AnimationCurve, AnimationMotion, CubicBezier, EasingMotion, SpringMotion};
pub use output::{OutputConfig, Vrr};
pub use overlays::{
    Backdrop, DEFAULT_ERROR_DURATION_MS, DEFAULT_SUCCESS_DURATION_MS,
    DEFAULT_ZOOM_INDICATOR_FADE_DURATION_MS, DEFAULT_ZOOM_INDICATOR_HOLD_DURATION_MS,
    NotificationPosition, Notifications, OverlayBorders, OverlayColorMode, Overlays, Palette,
    SystemColorScheme, ZoomIndicator,
};
pub use overview::Overview;
pub use parse::{ParseError, parse_keybinds};
pub use problem::{Place, Problem};
pub use rules::{
    LayerRule, LayerShellLayer, RulePattern, Rules, WindowRule, WindowRuleParseError,
    WindowRulePattern, WindowSpawnPlacement, WindowTraits, parse_rules, parse_window_rules,
};
pub use runtime::{
    CheckedConfig, RuntimeConfig, RuntimeConfigError, check_config_at, load_runtime_config_at,
    parse_runtime_config,
};
pub use screenshot::Screenshot;
pub use terminal::{TERMINAL_PRIORITY, resolve_default_terminal, resolve_default_terminal_in_path};
pub use tiling::Tiling;
pub use view::{ViewConfig, ViewParseError, parse_view_checked};
pub use workspaces::{OutputWorkspaces, Workspaces};
pub use zoom::Zoom;
