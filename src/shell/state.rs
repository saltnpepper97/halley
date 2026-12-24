/// Renderer-independent state owned by the compositor shell.
///
/// Shell features remain separate state machines, but their shared ownership
/// is explicit at the session boundary instead of appearing as unrelated
/// global fields.
pub struct ShellState {
    pub(crate) overlays: super::overlay::OverlayManager,
    pub(crate) bearings: super::bearings::BearingsState,
    pub(crate) bring: super::bring::BringState,
    pub(crate) carry: super::carry::CarryState,
    pub(crate) focus_cycle: super::focus_cycle::FocusCycleState,
    pub(crate) join: super::join::JoinState,
}

impl ShellState {
    /// Whether the user is choosing a window and has the desktop's input for it.
    pub(crate) fn choosing_window(&self) -> bool {
        self.focus_cycle.is_open() || self.bring.is_open() || self.join.is_open()
    }

    /// Whether the pointer picks windows instead of using them.
    pub(crate) fn choosing_with_pointer(&self) -> bool {
        self.bring.is_open() || self.join.is_open()
    }

    pub fn new(config: &halley_config::RuntimeConfig) -> Self {
        let mut overlays = super::overlay::OverlayManager::default();
        overlays.set_animations(&config.animations);
        Self {
            overlays,
            bearings: super::bearings::BearingsState::new(config.bearings),
            bring: super::bring::BringState::default(),
            carry: super::carry::CarryState::default(),
            focus_cycle: super::focus_cycle::FocusCycleState::default(),
            join: super::join::JoinState::default(),
        }
    }
}
