#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
use seaglass_pipeline::dag::PipelineDag;
use seaglass_types::pipeline::input_source::InputSource;
use seaglass_types::pipeline::node::Node;

const NODE_A_ID: &str = "A";
const NODE_B_ID: &str = "B";
const NODE_C_ID: &str = "C";
const NODE_D_ID: &str = "D";
const DEPENDENT_COUNT_TWO: usize = 2;

fn some_or_return<T>(value: Option<T>, context: &str) -> Option<T> {
    match value {
        Some(present) => Some(present),
        None => {
            assert!(false, "{context}");
            None
        }
    }
}

fn node(node_id: &str) -> Node {
    Node::new((node_id).try_into().expect("valid fixture ID"), node_id)
}

struct NodeLink<'a> {
    node_id: &'a str,
    source_id: &'a str,
}

fn node_with_source(link: NodeLink<'_>) -> Node {
    let mut node = Node::new(
        (link.node_id).try_into().expect("valid fixture ID"),
        link.node_id,
    );
    node.input_source = InputSource::Node(
        (link.source_id.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node
}

fn node_unmatched(link: NodeLink<'_>) -> Node {
    let mut node = Node::new(
        (link.node_id).try_into().expect("valid fixture ID"),
        link.node_id,
    );
    node.input_source = InputSource::NodeUnmatched(
        (link.source_id.to_string())
            .try_into()
            .expect("valid fixture ID"),
    );
    node
}

fn topological_order(nodes: &[Node], context: &str) -> Option<Vec<String>> {
    match PipelineDag::from_nodes(nodes).topological_sort() {
        Ok(order) => Some(order),
        Err(error) => {
            assert!(false, "{context}: {error:?}");
            None
        }
    }
}

struct OrderLookup<'a> {
    order: &'a [String],
    node_id: &'a str,
    context: &'a str,
}

fn order_position(lookup: OrderLookup<'_>) -> Option<usize> {
    some_or_return(
        lookup
            .order
            .iter()
            .position(|entry| entry == lookup.node_id),
        lookup.context,
    )
}

fn dag_has_cycles(nodes: &[Node]) -> bool {
    PipelineDag::from_nodes(nodes).has_cycles()
}

#[test]
fn linear_pipeline() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
        node_with_source(NodeLink {
            node_id: NODE_C_ID,
            source_id: NODE_B_ID,
        }),
    ];
    let Some(order) = topological_order(&nodes, "linear pipeline should sort") else {
        return;
    };
    let Some(a_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_A_ID,
        context: "linear order should contain A",
    }) else {
        return;
    };
    let Some(b_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_B_ID,
        context: "linear order should contain B",
    }) else {
        return;
    };
    let Some(c_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_C_ID,
        context: "linear order should contain C",
    }) else {
        return;
    };
    assert!(a_position < b_position);
    assert!(b_position < c_position);
}

#[test]
fn diamond_pipeline() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
        node_with_source(NodeLink {
            node_id: NODE_C_ID,
            source_id: NODE_A_ID,
        }),
        node_with_source(NodeLink {
            node_id: NODE_D_ID,
            source_id: NODE_B_ID,
        }),
    ];
    let Some(order) = topological_order(&nodes, "diamond pipeline should sort") else {
        return;
    };
    let Some(a_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_A_ID,
        context: "diamond order should contain A",
    }) else {
        return;
    };
    let Some(b_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_B_ID,
        context: "diamond order should contain B",
    }) else {
        return;
    };
    let Some(d_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_D_ID,
        context: "diamond order should contain D",
    }) else {
        return;
    };
    assert!(a_position < b_position);
    assert!(b_position < d_position);
}

#[test]
fn single_node() {
    let nodes = vec![node(NODE_A_ID)];
    let Some(order) = topological_order(&nodes, "single-node pipeline should sort") else {
        return;
    };
    assert_eq!(order, vec![NODE_A_ID]);
}

#[test]
fn empty_pipeline() {
    let nodes: Vec<Node> = vec![];
    let Some(order) = topological_order(&nodes, "empty pipeline should sort") else {
        return;
    };
    assert_eq!(order.len(), 0);
}

#[test]
fn no_cycle_detected() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
    ];
    let dag = PipelineDag::from_nodes(&nodes);
    assert!(!dag.has_cycles());
}

#[test]
fn get_dependencies_of_root() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
    ];
    let dag = PipelineDag::from_nodes(&nodes);
    assert_eq!(dag.get_dependencies(NODE_A_ID).len(), 0);
}

#[test]
fn get_dependencies_of_child() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
    ];
    let dag = PipelineDag::from_nodes(&nodes);
    let dependencies = dag.get_dependencies(NODE_B_ID);
    assert!(dependencies.contains(&NODE_A_ID.to_string()));
}

#[test]
fn get_dependents_of_root() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
    ];
    let dag = PipelineDag::from_nodes(&nodes);
    let dependents = dag.get_dependents(NODE_A_ID);
    assert!(dependents.contains(&NODE_B_ID.to_string()));
}

#[test]
fn adding_edge_creates_cycle() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
    ];
    assert!(seaglass_pipeline::dag::has_cycle(
        &nodes, NODE_B_ID, NODE_A_ID
    ));
}

#[test]
fn adding_edge_no_cycle() {
    let nodes = vec![node(NODE_A_ID), node(NODE_B_ID)];
    assert!(!seaglass_pipeline::dag::has_cycle(
        &nodes, NODE_A_ID, NODE_B_ID
    ));
}

#[test]
fn fanout_topology() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
        node_with_source(NodeLink {
            node_id: NODE_C_ID,
            source_id: NODE_A_ID,
        }),
    ];
    let Some(order) = topological_order(&nodes, "fanout pipeline should sort") else {
        return;
    };
    let Some(a_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_A_ID,
        context: "fanout order should contain A",
    }) else {
        return;
    };
    let Some(b_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_B_ID,
        context: "fanout order should contain B",
    }) else {
        return;
    };
    let Some(c_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_C_ID,
        context: "fanout order should contain C",
    }) else {
        return;
    };
    assert!(a_position < b_position);
    assert!(a_position < c_position);

    let dependents = PipelineDag::from_nodes(&nodes).get_dependents(NODE_A_ID);
    assert_eq!(dependents.len(), DEPENDENT_COUNT_TWO);
}

#[test]
fn split_topology() {
    let nodes = vec![
        node(NODE_A_ID),
        node_with_source(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
        node_unmatched(NodeLink {
            node_id: NODE_C_ID,
            source_id: NODE_A_ID,
        }),
    ];
    let dag = PipelineDag::from_nodes(&nodes);
    let Some(order) = topological_order(&nodes, "split pipeline should sort") else {
        return;
    };
    let Some(a_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_A_ID,
        context: "split order should contain A",
    }) else {
        return;
    };
    let Some(b_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_B_ID,
        context: "split order should contain B",
    }) else {
        return;
    };
    let Some(c_position) = order_position(OrderLookup {
        order: &order,
        node_id: NODE_C_ID,
        context: "split order should contain C",
    }) else {
        return;
    };
    assert!(a_position < b_position);
    assert!(a_position < c_position);

    let dependents = dag.get_dependents(NODE_A_ID);
    assert_eq!(dependents.len(), DEPENDENT_COUNT_TWO);

    let parallel_groups = dag.get_parallel_groups();
    let Some(group_with_b) = some_or_return(
        parallel_groups
            .iter()
            .find(|group| group.node_ids.contains(&NODE_B_ID.to_string())),
        "parallel groups should contain B",
    ) else {
        return;
    };
    assert!(group_with_b.node_ids.contains(&NODE_C_ID.to_string()));
}

#[test]
fn cycle_detection_with_unmatched() {
    let nodes = vec![
        node(NODE_A_ID),
        node_unmatched(NodeLink {
            node_id: NODE_B_ID,
            source_id: NODE_A_ID,
        }),
    ];
    assert!(seaglass_pipeline::dag::has_cycle(
        &nodes, NODE_B_ID, NODE_A_ID
    ));
    assert!(!dag_has_cycles(&nodes));
}
