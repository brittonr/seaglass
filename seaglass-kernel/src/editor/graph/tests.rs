use super::{Edge, EditorGraph, GraphError};
use crate::editor::{reduce_connect_nodes, ConnectNodesRequest, ConnectionKind, Position};
use alloc::string::ToString;
use alloc::vec;

const CREATED_AT: &str = "";
const SOURCE_NODE_ID: &str = "node_1";
const TARGET_NODE_ID: &str = "node_2";
const CYCLE_NODE_ID: &str = "node_3";
const SOURCE_LABEL: &str = "Source";
const TARGET_LABEL: &str = "Target";
const CYCLE_LABEL: &str = "Cycle";
const INPUT_LABEL: &str = "in";
const OUTPUT_LABEL: &str = "out";
const DATAFRAME_TAG: &str = "dataframe";
const TEXT_TAG: &str = "text";
const SOURCE_X: f32 = 10.0;
const SOURCE_Y: f32 = 20.0;
const FIRST_PORT_INDEX: usize = 0;
const SECOND_PORT_INDEX: usize = 1;
const EXPECTED_TWO_NODES: u64 = 2;
const EXPECTED_ONE_EDGE: u64 = 1;
const EXPECTED_TWO_EDGES: u64 = 2;
const EXPECTED_TWO_PORTS: usize = 2;
const JOIN_TRANSFORMATION: &str = "Join";
const CONDITIONAL_SPLIT_TRANSFORMATION: &str = "ConditionalSplit";
const MISSING_SOURCE_PORT: crate::editor::PortId = crate::editor::PortId(900);
const MISSING_TARGET_PORT: crate::editor::PortId = crate::editor::PortId(901);

fn sample_pipeline() -> crate::pipeline::PipelineSpec {
    let mut pipeline = crate::pipeline::PipelineSpec::new(CREATED_AT.to_string());
    let mut source = crate::pipeline::NodeSpec::new(SOURCE_NODE_ID, SOURCE_LABEL);
    source.position = Some(Position::new(SOURCE_X, SOURCE_Y));
    let target = crate::pipeline::NodeSpec::new(TARGET_NODE_ID, TARGET_LABEL);
    pipeline.pipeline = vec![source, target];
    pipeline
}

fn graph_with_two_nodes(
    target_input_tag: &str,
) -> (
    EditorGraph,
    crate::editor::PortId,
    crate::editor::PortId,
    crate::editor::PortId,
    crate::editor::PortId,
) {
    let mut graph = EditorGraph::new();
    let source_inputs = [crate::editor::PortSpec::new(INPUT_LABEL, DATAFRAME_TAG)];
    let source_outputs = [crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)];
    let target_inputs = [crate::editor::PortSpec::new(INPUT_LABEL, target_input_tag)];
    let target_outputs = [crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)];
    graph
        .add_node(
            SOURCE_NODE_ID,
            SOURCE_LABEL,
            &source_inputs,
            &source_outputs,
        )
        .unwrap();
    graph
        .add_node(
            TARGET_NODE_ID,
            TARGET_LABEL,
            &target_inputs,
            &target_outputs,
        )
        .unwrap();
    let source_input = graph.node(SOURCE_NODE_ID).unwrap().input_ports[FIRST_PORT_INDEX].id;
    let source_output = graph.node(SOURCE_NODE_ID).unwrap().output_ports[FIRST_PORT_INDEX].id;
    let target_input = graph.node(TARGET_NODE_ID).unwrap().input_ports[FIRST_PORT_INDEX].id;
    let target_output = graph.node(TARGET_NODE_ID).unwrap().output_ports[FIRST_PORT_INDEX].id;
    (
        graph,
        source_input,
        source_output,
        target_input,
        target_output,
    )
}

fn graph_cycle_ports(
    graph: &EditorGraph,
) -> (
    crate::editor::PortId,
    crate::editor::PortId,
    crate::editor::PortId,
) {
    let source_input = graph.node(SOURCE_NODE_ID).unwrap().input_ports[FIRST_PORT_INDEX].id;
    let cycle_input = graph.node(CYCLE_NODE_ID).unwrap().input_ports[FIRST_PORT_INDEX].id;
    let cycle_output = graph.node(CYCLE_NODE_ID).unwrap().output_ports[FIRST_PORT_INDEX].id;
    (source_input, cycle_input, cycle_output)
}

fn transformation(type_name: &str) -> crate::pipeline::TransformationSpec {
    crate::pipeline::TransformationSpec {
        type_name: type_name.to_string(),
        enabled: true,
        ..Default::default()
    }
}

#[test]
fn graph_from_pipeline_spec_builds_expected_edge() {
    let mut pipeline = sample_pipeline();
    reduce_connect_nodes(
        &mut pipeline,
        ConnectNodesRequest {
            source_node_id: SOURCE_NODE_ID,
            target_node_id: TARGET_NODE_ID,
            connection_kind: ConnectionKind::Matched,
        },
    )
    .unwrap();
    let graph = EditorGraph::from_pipeline_spec(&pipeline);
    assert_eq!(graph.node_count(), EXPECTED_TWO_NODES);
    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);
    assert!(graph.node(SOURCE_NODE_ID).is_some());
    assert!(graph.node(TARGET_NODE_ID).is_some());
}

#[test]
fn pipeline_projection_preserves_join_and_split_roles() {
    let mut pipeline = sample_pipeline();
    let source = pipeline
        .node_mut(SOURCE_NODE_ID)
        .expect("source node should exist");
    source
        .transformations
        .push(transformation(CONDITIONAL_SPLIT_TRANSFORMATION));
    let target = pipeline
        .node_mut(TARGET_NODE_ID)
        .expect("target node should exist");
    target.input_source = crate::pipeline::InputSource::Node(SOURCE_NODE_ID.to_string());
    target.join_source = Some(crate::pipeline::InputSource::NodeUnmatched(
        SOURCE_NODE_ID.to_string(),
    ));
    target
        .transformations
        .push(transformation(JOIN_TRANSFORMATION));

    let graph = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect("supported role topology should project");
    let source = graph.node(SOURCE_NODE_ID).expect("source graph node");
    let target = graph.node(TARGET_NODE_ID).expect("target graph node");

    assert_eq!(source.output_ports.len(), EXPECTED_TWO_PORTS);
    assert_eq!(target.input_ports.len(), EXPECTED_TWO_PORTS);
    assert_eq!(
        source.output_ports[FIRST_PORT_INDEX].label,
        crate::editor::MATCHED_OUTPUT_PORT_LABEL
    );
    assert_eq!(
        source.output_ports[SECOND_PORT_INDEX].label,
        crate::editor::UNMATCHED_OUTPUT_PORT_LABEL
    );
    assert_eq!(
        target.input_ports[FIRST_PORT_INDEX].label,
        crate::editor::PRIMARY_INPUT_PORT_LABEL
    );
    assert_eq!(
        target.input_ports[SECOND_PORT_INDEX].label,
        crate::editor::JOIN_INPUT_PORT_LABEL
    );
    assert_eq!(graph.edge_count(), EXPECTED_TWO_EDGES);
}

#[test]
fn pipeline_projection_rejects_join_source_without_join_role() {
    let mut pipeline = sample_pipeline();
    let target = pipeline
        .node_mut(TARGET_NODE_ID)
        .expect("target node should exist");
    target.join_source = Some(crate::pipeline::InputSource::Node(
        SOURCE_NODE_ID.to_string(),
    ));

    let error = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect_err("contradictory join facts should fail before graph mutation");

    assert!(matches!(
        error,
        GraphError::UnsupportedPortTopology { node_id, .. } if node_id == TARGET_NODE_ID
    ));
}

#[test]
fn pipeline_projection_rejects_forged_unmatched_source_role() {
    let mut pipeline = sample_pipeline();
    let target = pipeline
        .node_mut(TARGET_NODE_ID)
        .expect("target node should exist");
    target.input_source = crate::pipeline::InputSource::NodeUnmatched(SOURCE_NODE_ID.to_string());

    let error = EditorGraph::try_from_pipeline_spec(&pipeline)
        .expect_err("missing unmatched source port should fail closed");

    assert_eq!(
        error,
        GraphError::RolePortNotFound {
            node_id: SOURCE_NODE_ID.to_string(),
            role: crate::editor::UNMATCHED_OUTPUT_PORT_LABEL,
        }
    );
}

#[test]
fn graph_add_edge_accepts_compatible_ports() {
    let (mut graph, _source_input, source_output, target_input, _target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);

    graph.add_edge(source_output, target_input).unwrap();

    assert_eq!(graph.edge_count(), EXPECTED_ONE_EDGE);
    assert_eq!(
        graph.edges()[FIRST_PORT_INDEX],
        Edge {
            source: source_output,
            target: target_input,
        }
    );
}

#[test]
fn graph_rejects_self_loops() {
    let mut graph = EditorGraph::new();
    let inputs = [crate::editor::PortSpec::new(INPUT_LABEL, DATAFRAME_TAG)];
    let outputs = [crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)];
    graph
        .add_node(SOURCE_NODE_ID, SOURCE_LABEL, &inputs, &outputs)
        .unwrap();
    let source = graph.node(SOURCE_NODE_ID).unwrap().output_ports[FIRST_PORT_INDEX].id;
    let target = graph.node(SOURCE_NODE_ID).unwrap().input_ports[FIRST_PORT_INDEX].id;
    let result = graph.add_edge(source, target);
    assert_eq!(result, Err(GraphError::SelfLoop));
}

#[test]
fn graph_rejects_missing_ports() {
    let mut graph = EditorGraph::new();
    let result = graph.add_edge(MISSING_SOURCE_PORT, MISSING_TARGET_PORT);
    assert_eq!(result, Err(GraphError::PortNotFound(MISSING_SOURCE_PORT)));
}

#[test]
fn graph_rejects_wrong_port_direction() {
    let (mut graph, source_input, _source_output, _target_input, target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);
    let result = graph.add_edge(source_input, target_output);
    assert_eq!(result, Err(GraphError::WrongDirection));
}

#[test]
fn graph_rejects_incompatible_connections() {
    let (mut graph, _source_input, source_output, target_input, _target_output) =
        graph_with_two_nodes(TEXT_TAG);
    let result = graph.add_edge(source_output, target_input);
    assert_eq!(
        result,
        Err(GraphError::IncompatibleTypes {
            source_tag: DATAFRAME_TAG.to_string(),
            target_tag: TEXT_TAG.to_string(),
        })
    );
}

#[test]
fn graph_rejects_cycles() {
    let (mut graph, _source_input, source_output, target_input, target_output) =
        graph_with_two_nodes(DATAFRAME_TAG);
    let cycle_inputs = [crate::editor::PortSpec::new(INPUT_LABEL, DATAFRAME_TAG)];
    let cycle_outputs = [crate::editor::PortSpec::new(OUTPUT_LABEL, DATAFRAME_TAG)];
    graph
        .add_node(CYCLE_NODE_ID, CYCLE_LABEL, &cycle_inputs, &cycle_outputs)
        .unwrap();
    let (source_input, cycle_input, cycle_output) = graph_cycle_ports(&graph);
    graph.add_edge(source_output, target_input).unwrap();
    graph.add_edge(target_output, cycle_input).unwrap();
    let result = graph.add_edge(cycle_output, source_input);
    assert_eq!(result, Err(GraphError::WouldCycle));
}
