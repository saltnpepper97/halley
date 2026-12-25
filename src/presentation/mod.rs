pub(crate) mod camera;
pub(crate) mod maximize;
pub(crate) mod window;

use halley_core::workspace::WorkspaceNumber;

/// One workspace on one monitor.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PresentationScope {
    pub(crate) output: String,
    pub(crate) workspace: WorkspaceNumber,
}

impl PresentationScope {
    pub(crate) fn new(output: impl Into<String>, workspace: WorkspaceNumber) -> Self {
        Self {
            output: output.into(),
            workspace,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presentations_are_scoped_to_one_workspace_on_one_output() {
        let second = WorkspaceNumber::new(2).unwrap();
        let scope = PresentationScope::new("DP-1", WorkspaceNumber::FIRST);

        assert_ne!(
            scope,
            PresentationScope::new("DP-2", WorkspaceNumber::FIRST)
        );
        assert_ne!(scope, PresentationScope::new("DP-1", second));
        assert_eq!(
            scope,
            PresentationScope::new("DP-1", WorkspaceNumber::FIRST)
        );
    }
}
