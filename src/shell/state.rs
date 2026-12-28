/// Renderer-independent state owned by the compositor shell.
///
/// Shell features remain separate state machines, but their shared ownership
/// is explicit at the session boundary instead of appearing as unrelated
/// global fields.
pub struct ShellState {
    pub(crate) overlays: super::overlay::OverlayManager,
    pub(crate) attention: super::attention::AttentionState,
    pub(crate) browse: super::browse::BrowseState,
    pub(crate) carry: super::carry::CarryState,
    pub(crate) focus_cycle: super::focus_cycle::FocusCycleState,
    pub(crate) overview: super::overview::OverviewState,
    pub(crate) pins: super::pins::PinState,
    pub(crate) tiling: super::tiling::TilingState,
}

impl ShellState {
    /// Whether the user is choosing a window and has the desktop's input for it.
    pub(crate) fn choosing_window(&self) -> bool {
        self.focus_cycle.is_open() || self.browse.is_open()
    }

    pub fn new(config: &halley_config::RuntimeConfig) -> Self {
        let mut overlays = super::overlay::OverlayManager::default();
        overlays.set_animations(&config.animations);
        Self {
            overlays,
            attention: super::attention::AttentionState::default(),
            browse: super::browse::BrowseState::default(),
            carry: super::carry::CarryState::default(),
            focus_cycle: super::focus_cycle::FocusCycleState::default(),
            overview: super::overview::OverviewState::default(),
            pins: super::pins::PinState::default(),
            tiling: super::tiling::TilingState::default(),
        }
    }
}
