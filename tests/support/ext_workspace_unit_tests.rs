use super::*;

fn workspace(raw: u64) -> WorkspaceId {
    WorkspaceId::new(raw)
}

fn owners(pairs: &[(u64, &str)]) -> Vec<(WorkspaceId, String)> {
    pairs
        .iter()
        .map(|(id, output)| (workspace(*id), (*output).to_string()))
        .collect()
}

fn reduce(
    activations: &[WorkspaceId],
    owners: &[(WorkspaceId, String)],
    active: &[(String, Option<WorkspaceId>)],
) -> TransactionPlan {
    reduce_transaction(
        activations,
        |_| true,
        |id| {
            owners
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, output)| output.clone())
        },
        |output| {
            active
                .iter()
                .find(|(candidate, _)| candidate == output)
                .and_then(|(_, selection)| *selection)
        },
    )
}

#[test]
fn repeated_activation_collapses_to_one_selection() {
    let owners = owners(&[(1, "DP-1")]);
    let active = vec![("DP-1".to_string(), None)];

    let plan = reduce(
        &[
            workspace(1),
            workspace(1),
        ],
        &owners,
        &active,
    );

    assert_eq!(
        plan.selections,
        vec![("DP-1".to_string(), workspace(1))]
    );
    assert_eq!(plan.focus, Some(("DP-1".to_string(), workspace(1))));
}

#[test]
fn activating_the_already_active_workspace_is_a_no_op() {
    let owners = owners(&[(1, "DP-1")]);
    let active = vec![("DP-1".to_string(), Some(workspace(1)))];

    let plan = reduce(&[workspace(1)], &owners, &active);

    assert!(plan.is_empty());
    assert_eq!(plan.focus, None);
}

#[test]
fn final_activation_per_output_wins() {
    let owners = owners(&[(1, "DP-1"), (2, "DP-1")]);
    let active = vec![("DP-1".to_string(), None)];

    let plan = reduce(
        &[
            workspace(1),
            workspace(2),
        ],
        &owners,
        &active,
    );

    assert_eq!(
        plan.selections,
        vec![("DP-1".to_string(), workspace(2))]
    );
    assert_eq!(plan.focus, Some(("DP-1".to_string(), workspace(2))));
}

#[test]
fn a_multi_output_transaction_switches_every_output_but_focuses_one() {
    let owners = owners(&[(1, "DP-1"), (2, "DP-2"), (3, "DP-1")]);
    let active = vec![
        ("DP-1".to_string(), Some(workspace(1))),
        ("DP-2".to_string(), None),
    ];

    let plan = reduce(
        &[
            workspace(2),
            workspace(3),
        ],
        &owners,
        &active,
    );

    assert_eq!(
        plan.selections,
        vec![
            ("DP-2".to_string(), workspace(2)),
            ("DP-1".to_string(), workspace(3)),
        ],
        "both changed outputs are switched"
    );
    assert_eq!(
        plan.focus,
        Some(("DP-1".to_string(), workspace(3))),
        "only the final applicable activation takes the keyboard"
    );
}

#[test]
fn dead_targets_are_discarded() {
    let owners = owners(&[(1, "DP-1")]);
    let active = [("DP-1".to_string(), None)];

    let plan = reduce_transaction(
        &[
            workspace(1),
            workspace(9),
        ],
        |id| id != workspace(1),
        |id| {
            owners
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, output)| output.clone())
        },
        |output| {
            active
                .iter()
                .find(|(candidate, _)| candidate == output)
                .and_then(|(_, selection)| *selection)
        },
    );

    assert!(plan.is_empty(), "a destroyed target must not be applied");
    assert_eq!(plan.focus, None);
}

#[test]
fn coordinates_are_a_single_dense_zero_based_dimension() {
    assert_eq!(coordinates(1), 0u32.to_ne_bytes().to_vec());
    assert_eq!(coordinates(3), 2u32.to_ne_bytes().to_vec());
}

#[test]
fn state_reports_showing_urgent_and_empty_workspaces() {
    use ext_workspace_handle_v1::State;
    let state = |active, urgent, hidden| {
        WorkspaceSnapshot {
            id: workspace(1),
            stable_id: "DP-1:1".to_string(),
            name: "1".to_string(),
            order: 1,
            active,
            urgent,
            hidden,
        }
        .state()
        .bits()
    };
    assert_eq!(state(true, false, false), State::Active.bits());
    assert_eq!(state(false, true, false), State::Urgent.bits());
    assert_eq!(state(false, false, true), State::Hidden.bits());
    assert_eq!(state(false, false, false), 0);
}

#[test]
fn activate_is_the_only_advertised_capability() {
    assert_eq!(GROUP_CAPABILITIES.bits(), 0);
    assert_eq!(
        WORKSPACE_CAPABILITIES.bits(),
        ext_workspace_handle_v1::WorkspaceCapabilities::Activate.bits()
    );
    assert!(
        !WORKSPACE_CAPABILITIES
            .contains(ext_workspace_handle_v1::WorkspaceCapabilities::Remove)
    );
    assert!(
        !WORKSPACE_CAPABILITIES
            .contains(ext_workspace_handle_v1::WorkspaceCapabilities::Assign)
    );
}
