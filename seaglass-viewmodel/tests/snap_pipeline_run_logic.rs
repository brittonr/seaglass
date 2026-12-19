#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use insta::assert_snapshot;
use seaglass_types::pipeline::node::Node;
use seaglass_types::pipeline::NodeExecutionState;
use seaglass_viewmodel::display::pipeline_run_logic::*;

struct NodeFixture<'a> {
    id: &'a str,
    name: &'a str,
    state: NodeExecutionState,
}

fn make_node(fixture: NodeFixture<'_>) -> Node {
    let mut node = Node::new((fixture.id).try_into().expect("valid fixture ID"), fixture.name);
    node.execution_state = fixture.state;
    node
}

// --- format_execution_status snapshots ---

#[test]
fn status_idle() {
    assert_snapshot!(format_execution_status(&ExecutionDisplayState::Idle), @"Ready");
}

#[test]
fn status_running() {
    let state = ExecutionDisplayState::Running {
        current_step: 2,
        step_name: "UpperCase".into(),
        total_steps: 5,
    };
    assert_snapshot!(format_execution_status(&state), @"Running step 3/5: UpperCase");
}

#[test]
fn status_success_fast() {
    let state = ExecutionDisplayState::Success {
        duration_ms: 450,
        output_rows: 100,
    };
    assert_snapshot!(format_execution_status(&state), @"Complete in 450ms — 100 rows");
}

#[test]
fn status_success_slow() {
    let state = ExecutionDisplayState::Success {
        duration_ms: 1234,
        output_rows: 500,
    };
    assert_snapshot!(format_execution_status(&state), @"Complete in 1.2s — 500 rows");
}

#[test]
fn status_error() {
    let state = ExecutionDisplayState::Error {
        failed_step: 2,
        step_name: "Filter".into(),
        error_message: "column not found".into(),
        failure_receipt: None,
    };
    assert_snapshot!(format_execution_status(&state), @"Failed at step 3: Filter");
}

// --- format_execution_error snapshots ---

#[test]
fn error_detail() {
    assert_snapshot!(
        format_execution_error(ExecutionErrorContext {
            step_name: "Filter",
            error: "column 'age' not found",
        }),
        @"Step 'Filter' failed: column 'age' not found"
    );
}

// --- compute_step_progress snapshots ---

#[test]
fn progress_mid_run() {
    let nodes = vec![
        make_node(NodeFixture {
            id: "a",
            name: "CSV Import",
            state: NodeExecutionState::Completed,
        }),
        make_node(NodeFixture {
            id: "b",
            name: "Filter Rows",
            state: NodeExecutionState::Running,
        }),
        make_node(NodeFixture {
            id: "c",
            name: "Export CSV",
            state: NodeExecutionState::Idle,
        }),
    ];
    debug_assert!(nodes.iter().all(|node| !node.id.is_empty()));
    debug_assert!(nodes
        .iter()
        .any(|node| { matches!(node.execution_state, NodeExecutionState::Running) }));
    let progress = compute_step_progress(&nodes, Some(1));
    assert_snapshot!(format!("{progress:#?}"));
}

#[test]
fn progress_with_failure() {
    let nodes = vec![
        make_node(NodeFixture {
            id: "a",
            name: "Import",
            state: NodeExecutionState::Completed,
        }),
        make_node(NodeFixture {
            id: "b",
            name: "Transform",
            state: NodeExecutionState::Error("bad column".into()),
        }),
        make_node(NodeFixture {
            id: "c",
            name: "Export",
            state: NodeExecutionState::Idle,
        }),
    ];
    debug_assert!(nodes.iter().all(|node| !node.id.is_empty()));
    debug_assert!(nodes
        .iter()
        .any(|node| { matches!(node.execution_state, NodeExecutionState::Error(_)) }));
    let progress = compute_step_progress(&nodes, Some(1));
    assert_snapshot!(format!("{progress:#?}"));
}
