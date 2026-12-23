pub(crate) mod camera;
pub(crate) mod maximize;
pub(crate) mod window;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum PresentationWorkspace {
    Field,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PresentationScope {
    pub(crate) output: String,
    pub(crate) workspace: PresentationWorkspace,
}

impl PresentationScope {
    pub(crate) fn new(output: impl Into<String>, workspace: PresentationWorkspace) -> Self {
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
    fn presentations_have_independent_output_scopes() {
        let field = PresentationScope::new("DP-1", PresentationWorkspace::Field);

        assert_ne!(
            field,
            PresentationScope::new("DP-2", PresentationWorkspace::Field)
        );
        assert_eq!(
            field,
            PresentationScope::new("DP-1", PresentationWorkspace::Field)
        );
    }
}
