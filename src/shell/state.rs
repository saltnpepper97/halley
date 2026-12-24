/// Renderer-independent state owned by the compositor shell.
///
/// Shell features remain separate state machines, but their shared ownership
/// is explicit at the session boundary instead of appearing as unrelated
/// global fields.
pub struct ShellState {
    pub(crate) overlays: super::overlay::OverlayManager,
    pub(crate) bearings: super::bearings::BearingsState,
    pub(crate) carry: super::carry::CarryState,
    pub(crate) focus_cycle: super::focus_cycle::FocusCycleState,
}

impl ShellState {
    pub fn new(config: &halley_config::RuntimeConfig) -> Self {
        let mut overlays = super::overlay::OverlayManager::default();
        overlays.set_animations(&config.animations);
        Self {
            overlays,
            bearings: super::bearings::BearingsState::new(config.bearings),
            carry: super::carry::CarryState::default(),
            focus_cycle: super::focus_cycle::FocusCycleState::default(),
        }
    }
}
