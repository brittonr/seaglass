impl super::state::EditorGraph {
    /// Compatibility projection for callers that cannot return graph errors yet.
    ///
    /// New callers must use [`Self::try_from_pipeline_spec`] so unsupported role
    /// combinations remain structured and fail before graph mutation escapes.
    pub fn from_pipeline_spec(pipeline: &crate::pipeline::PipelineSpec) -> Self {
        match Self::try_from_pipeline_spec(pipeline) {
            Ok(graph) => graph,
            Err(error) => {
                debug_assert!(false, "pipeline graph projection failed: {error}");
                Self::new()
            }
        }
    }

    /// Project durable pipeline roles into a typed editor graph.
    pub fn try_from_pipeline_spec(
        pipeline: &crate::pipeline::PipelineSpec,
    ) -> Result<Self, super::error::GraphError> {
        let mut graph = Self::new();
        for node in &pipeline.pipeline {
            add_node_from_spec(&mut graph, node)?;
        }
        for node in &pipeline.pipeline {
            add_edges_from_spec(&mut graph, node)?;
        }
        Ok(graph)
    }
}

fn add_node_from_spec(
    graph: &mut super::state::EditorGraph,
    node: &crate::pipeline::NodeSpec,
) -> Result<(), super::error::GraphError> {
    let topology = crate::editor::ports::node_port_topology(node).map_err(|error| {
        super::error::GraphError::UnsupportedPortTopology {
            node_id: node.id.clone(),
            reason: alloc::format!("{error}"),
        }
    })?;
    graph.add_node(&node.id, &node.name, &topology.inputs, &topology.outputs)?;
    if let Some(position) = node.position {
        let editor_node = graph
            .node_mut(&node.id)
            .ok_or_else(|| super::error::GraphError::NodeNotFound(node.id.clone()))?;
        editor_node.x = position.x;
        editor_node.y = position.y;
    }
    Ok(())
}

fn add_edges_from_spec(
    graph: &mut super::state::EditorGraph,
    node: &crate::pipeline::NodeSpec,
) -> Result<(), super::error::GraphError> {
    add_input_edge(
        graph,
        PortRole {
            node_id: &node.id,
            role: crate::editor::ports::PRIMARY_INPUT_PORT_LABEL,
        },
        &node.input_source,
    )?;
    if let Some(join_source) = node.join_source.as_ref() {
        add_input_edge(
            graph,
            PortRole {
                node_id: &node.id,
                role: crate::editor::ports::JOIN_INPUT_PORT_LABEL,
            },
            join_source,
        )?;
    }
    Ok(())
}

struct PortRole<'a> {
    node_id: &'a str,
    role: &'static str,
}

enum PortDirection {
    Input,
    Output,
}

fn add_input_edge(
    graph: &mut super::state::EditorGraph,
    target: PortRole<'_>,
    source: &crate::pipeline::input::InputSource,
) -> Result<(), super::error::GraphError> {
    let Some(source_node_id) = source.get_node_id() else {
        return Ok(());
    };
    let source_role = if source.is_unmatched() {
        crate::editor::ports::UNMATCHED_OUTPUT_PORT_LABEL
    } else {
        crate::editor::ports::MATCHED_OUTPUT_PORT_LABEL
    };
    let source_port = role_port_id(
        graph,
        PortRole {
            node_id: source_node_id,
            role: source_role,
        },
        PortDirection::Output,
    )?;
    let target_port = role_port_id(graph, target, PortDirection::Input)?;
    graph.add_edge(source_port, target_port)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "new port directions must fail compilation until their role collection is defined"
    )
)]
fn role_port_id(
    graph: &super::state::EditorGraph,
    target: PortRole<'_>,
    direction: PortDirection,
) -> Result<crate::editor::ports::PortId, super::error::GraphError> {
    let node = graph
        .node(target.node_id)
        .ok_or_else(|| super::error::GraphError::NodeNotFound(target.node_id.into()))?;
    let ports = match direction {
        PortDirection::Input => &node.input_ports,
        PortDirection::Output => &node.output_ports,
    };
    ports
        .iter()
        .find(|port| port.label == target.role)
        .map(|port| port.id)
        .ok_or_else(|| super::error::GraphError::RolePortNotFound {
            node_id: target.node_id.into(),
            role: target.role,
        })
}
