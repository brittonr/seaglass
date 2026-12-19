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
    let mut source = crate::pipeline::NodeSpec::new(crate::pipeline::NodeId::try_from(SOURCE_NODE_ID).expect("valid fixture ID"), SOURCE_LABEL);
    source.position = Some(Position::new(SOURCE_X, SOURCE_Y));
    let mut target = crate::pipeline::NodeSpec::new(crate::pipeline::NodeId::try_from(TARGET_NODE_ID).expect("valid fixture ID"), TARGET_LABEL);
    target.role = Some(crate::pipeline::NodeRoleKind::Transform);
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

include!("tests/projection.rs");
include!("tests/connections.rs");
include!("tests/persistence.rs");
include!("tests/compatibility.rs");
