use super::*;

const FIXED_TIMESTAMP: &str = "2026-01-01T00:00:00Z";
const NODE_A: &str = "node_a";
const NODE_B: &str = "node_b";
const EXPECTED_NODE_COUNT: usize = 2;
const STALE_NODE_INDEX: u64 = 9;

fn timestamp() -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(FIXED_TIMESTAMP)
        .expect("fixed timestamp should parse")
        .with_timezone(&chrono::Utc)
}

fn loaded_pipeline() -> seaglass_types::pipeline::Pipeline {
    let node_a = seaglass_types::pipeline::Node::new(NODE_A, "A");
    let mut node_b = seaglass_types::pipeline::Node::new(NODE_B, "B");
    node_b.input_source = seaglass_types::pipeline::InputSource::Node(NODE_A.to_string());
    let mut pipeline = seaglass_types::pipeline::Pipeline::with_nodes(vec![node_a, node_b]);
    pipeline.file_loaded = true;
    pipeline
}

#[test]
fn run_plan_is_topological_and_stable() -> Result<(), PlanError> {
    let plan = prepare_run(&loaded_pipeline())?;

    assert_eq!(plan.nodes.len(), EXPECTED_NODE_COUNT);
    assert_eq!(plan.nodes[0].node_id, NODE_A);
    assert_eq!(plan.nodes[1].node_id, NODE_B);
    assert_eq!(plan.nodes[1].input_node_id.as_deref(), Some(NODE_A));
    Ok(())
}

#[test]
fn run_plan_rejects_missing_data_and_empty_pipeline() {
    let mut pipeline = loaded_pipeline();
    pipeline.file_loaded = false;
    assert_eq!(prepare_run(&pipeline), Err(PlanError::NoData));

    pipeline.pipeline.clear();
    pipeline.file_loaded = true;
    assert_eq!(prepare_run(&pipeline), Err(PlanError::EmptyPipeline));
}

#[test]
fn run_plan_rejects_cycle() {
    let mut pipeline = loaded_pipeline();
    pipeline.pipeline[0].input_source =
        seaglass_types::pipeline::InputSource::Node(NODE_B.to_string());

    assert_eq!(prepare_run(&pipeline), Err(PlanError::Cycle));
}

#[test]
fn node_plan_rejects_stale_index_and_identity() {
    let pipeline = loaded_pipeline();

    assert!(matches!(
        prepare_node(&pipeline, STALE_NODE_INDEX, NODE_A, timestamp()),
        Err(PlanError::StaleIndex { .. })
    ));
    assert_eq!(
        prepare_node(&pipeline, 0, NODE_B, timestamp()),
        Err(PlanError::NodeIdMismatch)
    );
}

#[test]
fn failed_dependency_policy_is_explicit() {
    let failed = vec![NODE_A.to_string()];

    assert!(dependency_failed(&failed, Some(NODE_A)));
    assert!(!dependency_failed(&failed, Some(NODE_B)));
    assert!(!dependency_failed(&failed, None));
}
