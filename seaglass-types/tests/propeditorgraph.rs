#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use hegel::generators::*;
const MAX_NODE_ID: u32 = 50;
const MIN_LABEL_LENGTH: usize = 1;
const MAX_LABEL_LENGTH: usize = 20;
const MIN_REMOVABLE_INDEX: usize = 0;
const MAX_EDGE_COUNT: u64 = 10_000;
const MIN_CHAIN_LENGTH: u32 = 2;
const MIN_CONNECTED_NODE_COUNT: usize = 2;
const MIDDLE_NODE_DIVISOR: u32 = 2;
const MAX_CHAIN_LENGTH: u32 = 10;
const MIN_CYCLE_CHAIN_LENGTH: u32 = 3;
const MAX_CYCLE_CHAIN_LENGTH: u32 = 8;
const MIN_ADD_REMOVE_COUNT: u32 = 1;
const MAX_ADD_REMOVE_COUNT: u32 = 20;
const NODE_COUNT_FUZZ_FACTOR: u64 = 50;

fn node_output_port_id(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    node_id: &str,
) -> Option<seaglass_types::pipeline::port::PortId> {
    graph
        .node(node_id)?
        .output_ports
        .first()
        .map(|port| port.id)
}

fn node_input_port_id(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    node_id: &str,
) -> Option<seaglass_types::pipeline::port::PortId> {
    graph.node(node_id)?.input_ports.first().map(|port| port.id)
}

fn require_output_port_id(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    node_id: &str,
) -> Option<seaglass_types::pipeline::port::PortId> {
    let connector = node_output_port_id(graph, node_id);
    assert!(
        connector.is_some(),
        "expected node `{node_id}` to have an output port"
    );
    connector
}

fn require_input_port_id(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    node_id: &str,
) -> Option<seaglass_types::pipeline::port::PortId> {
    let connector = node_input_port_id(graph, node_id);
    assert!(
        connector.is_some(),
        "expected node `{node_id}` to have an input port"
    );
    connector
}

fn node_id_at(node_ids: &[String], index: usize) -> Option<&str> {
    node_ids.get(index).map(String::as_str)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "checked platform-width conversion is not const-compatible on the pinned compiler"
    )
)]
fn collection_len_to_count(len: usize) -> u64 {
    match u64::try_from(len) {
        Ok(count) => count,
        Err(_) => u64::MAX,
    }
}

// ── Generators ──────────────────────────────────────────────────────

fn node_id_gen() -> impl hegel::Generator<String> {
    integers::<u32>()
        .min_value(0)
        .max_value(MAX_NODE_ID)
        .map(|node_index| format!("n{node_index}"))
}

fn label_gen() -> impl hegel::Generator<String> {
    text().min_size(MIN_LABEL_LENGTH).max_size(MAX_LABEL_LENGTH)
}

// ── Stateful Test ───────────────────────────────────────────────────

struct GraphModel {
    graph: seaglass_types::pipeline::editor_graph::EditorGraph,
    node_ids: Vec<String>,
}

#[hegel::state_machine]
impl GraphModel {
    #[rule]
    fn add_node(&mut self, tc: hegel::TestCase) {
        let id = tc.draw(node_id_gen());
        let label = tc.draw(label_gen());
        let inputs = [seaglass_types::pipeline::port::PortSpec::new(
            "in",
            "dataframe",
        )];
        let outputs = [seaglass_types::pipeline::port::PortSpec::new(
            "out",
            "dataframe",
        )];
        let was_tracked = self.node_ids.contains(&id);
        let add_result = self.graph.add_node(&id, &label, &inputs, &outputs);
        assert!(
            add_result.is_ok(),
            "state-machine add_node should accept generated node ids"
        );
        if !was_tracked {
            self.node_ids.push(id);
        }
    }

    #[rule]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Hegel state-machine mutation hooks are runtime functions"
        )
    )]
    fn remove_node(&mut self, tc: hegel::TestCase) {
        if self.node_ids.is_empty() {
            return;
        }
        let max_index = self.node_ids.len().saturating_sub(1);
        let node_index = tc.draw(
            integers::<usize>()
                .min_value(MIN_REMOVABLE_INDEX)
                .max_value(max_index),
        );
        let id = self.node_ids[node_index].clone();
        if self.graph.remove_node(&id).is_ok() {
            self.node_ids.retain(|node_id| node_id != &id);
        }
    }

    #[rule]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::missing_const_fn,
            reason = "Hegel state-machine mutation hooks are runtime functions"
        )
    )]
    fn connect_nodes(&mut self, _tc: hegel::TestCase) {
        if self.node_ids.len() < MIN_CONNECTED_NODE_COUNT {
            return;
        }
        let Some(source_node_id) = node_id_at(&self.node_ids, 0).map(str::to_owned) else {
            assert!(false, "expected first node id to exist");
            return;
        };
        let Some(target_node_id) = node_id_at(&self.node_ids, 1).map(str::to_owned) else {
            assert!(false, "expected second node id to exist");
            return;
        };

        let source_connector = node_output_port_id(&self.graph, &source_node_id);
        let target_connector = node_input_port_id(&self.graph, &target_node_id);

        if let (Some(source_connector), Some(target_connector)) =
            (source_connector, target_connector)
        {
            // The graph keeps one edge per input, so repeating this connection (or one onto an
            // input another edge already feeds) is refused as a duplicate or occupied target.
            let input_connected = self
                .graph
                .edges()
                .iter()
                .any(|edge| edge.target == target_connector);
            let add_edge_result = self.graph.add_edge(source_connector, target_connector);
            assert!(
                add_edge_result.is_ok() || input_connected,
                "state-machine edge between first two nodes should be accepted while its input is vacant: {add_edge_result:?}"
            );
        }
    }

    #[invariant]
    fn node_count_matches(&mut self, _tc: hegel::TestCase) {
        let tracked_node_count = collection_len_to_count(self.node_ids.len());
        assert!(
            self.graph.node_count() <= tracked_node_count.saturating_add(NODE_COUNT_FUZZ_FACTOR),
            "node count {} wildly exceeds tracked list {}",
            self.graph.node_count(),
            self.node_ids.len()
        );
    }

    #[invariant]
    fn edge_count_bounded(&mut self, _tc: hegel::TestCase) {
        assert!(
            self.graph.edge_count() <= MAX_EDGE_COUNT,
            "edge count {} exceeds MAX_EDGES",
            self.graph.edge_count()
        );
    }
}

#[hegel::test(test_cases = 200)]
fn test_editor_graph_state_machine(tc: hegel::TestCase) {
    let model = GraphModel {
        graph: seaglass_types::pipeline::editor_graph::EditorGraph::new(),
        node_ids: Vec::new(),
    };
    hegel::stateful::run(model, tc);
}

#[path = "propeditorgraph/cases.rs"]
mod cases;
