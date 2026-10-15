//! Pure EditorGraph validation core for document storage shells.

/// Validate graph facts before any Automerge storage mutation.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
pub fn validate_graph_for_storage(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
) -> Result<(), crate::common::error::DocumentError> {
    for node in graph.nodes() {
        if node.node_id.is_empty() {
            return Err(crate::common::error::DocumentError::ValidationError(
                "editor graph node id must not be empty".to_string(),
            ));
        }

        if node.label.is_empty() {
            return Err(crate::common::error::DocumentError::ValidationError(
                format!(
                    "editor graph node '{}' label must not be empty",
                    node.node_id
                ),
            ));
        }

        if !node.x.is_finite() || !node.y.is_finite() {
            return Err(crate::common::error::DocumentError::ValidationError(
                format!(
                    "editor graph node '{}' position must be finite",
                    node.node_id
                ),
            ));
        }

        for port in node.input_ports.iter().chain(node.output_ports.iter()) {
            validate_port_for_storage(&node.node_id, port)?;
        }
    }

    let mut seen_edges = std::collections::HashSet::with_capacity(graph.edges().len());
    for edge in graph.edges() {
        validate_edge_for_storage(graph, edge, &mut seen_edges)?;
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
fn validate_edge_for_storage(
    graph: &seaglass_types::pipeline::editor_graph::EditorGraph,
    edge: &seaglass_types::pipeline::editor_graph::Edge,
    seen_edges: &mut std::collections::HashSet<(u64, u64)>,
) -> Result<(), crate::common::error::DocumentError> {
    if edge.source.is_null() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "editor graph edge source port id must not be null".to_string(),
        ));
    }

    if edge.target.is_null() {
        return Err(crate::common::error::DocumentError::ValidationError(
            "editor graph edge target port id must not be null".to_string(),
        ));
    }

    if graph.port(edge.source).is_none() {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("editor graph edge source port {} not found", edge.source),
        ));
    }

    if graph.port(edge.target).is_none() {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("editor graph edge target port {} not found", edge.target),
        ));
    }

    if !seen_edges.insert((edge.source.0, edge.target.0)) {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!(
                "duplicate editor graph edge: {} -> {}",
                edge.source, edge.target
            ),
        ));
    }

    Ok(())
}

fn validate_port_for_storage(
    node_id: &str,
    port: &seaglass_types::pipeline::port::Port,
) -> Result<(), crate::common::error::DocumentError> {
    if port.id.is_null() {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("editor graph node '{node_id}' port id must not be null"),
        ));
    }

    if port.label.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("editor graph node '{node_id}' port label must not be empty"),
        ));
    }

    if port.type_tag.is_empty() {
        return Err(crate::common::error::DocumentError::ValidationError(
            format!("editor graph node '{node_id}' port type tag must not be empty"),
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {

    use super::*;

    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::assertion_density,
            reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
        )
    )]
    fn connected_graph() -> seaglass_types::pipeline::editor_graph::EditorGraph {
        let mut graph = seaglass_types::pipeline::editor_graph::EditorGraph::new();
        graph
            .add_node(
                "source",
                "Source",
                &[],
                &[seaglass_types::pipeline::port::PortSpec::new("out", "data")],
            )
            .expect("add source node");
        graph
            .add_node(
                "target",
                "Target",
                &[seaglass_types::pipeline::port::PortSpec::new("in", "data")],
                &[],
            )
            .expect("add target node");
        let source = graph.node("source").expect("source node").output_ports[0].id;
        let target = graph.node("target").expect("target node").input_ports[0].id;
        graph.add_edge(source, target).expect("add edge");
        graph
    }

    #[test]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::path_segment_repetition,
            reason = "compatibility API preserves the established domain-qualified public name"
        )
    )]
    fn storage_validation_accepts_connected_graph() {
        let graph = connected_graph();

        validate_graph_for_storage(&graph).expect("connected graph should validate");
    }

    #[test]
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::path_segment_repetition,
            reason = "compatibility API preserves the established domain-qualified public name"
        )
    )]
    fn storage_validation_rejects_duplicate_edge() {
        let mut graph = connected_graph();
        let edge = graph.edges()[0].clone();
        graph
            .add_edge(edge.source, edge.target)
            .expect("build duplicate edge graph");

        let error = validate_graph_for_storage(&graph).expect_err("duplicate edge should fail");

        assert!(error.to_string().contains("duplicate editor graph edge"));
    }
}
