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
    graph
        .validate_integrity()
        .map_err(|error| crate::common::error::DocumentError::ValidationError(error.to_string()))?;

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
    fn storage_validation_rejects_mutated_public_node_port() {
        let mut graph = connected_graph();
        let source = graph.node("source").expect("source").output_ports[0].id;
        graph.node_mut("target").expect("target").input_ports[0].id = source;

        let error = validate_graph_for_storage(&graph)
            .expect_err("duplicate IDs in mutable node records must fail before storage");

        assert!(
            error.to_string().contains("port owner")
                || error.to_string().contains("duplicate port")
        );
    }
}
