/// Maximum nodes in an editor graph (matches EditorGraph::MAX_NODES).
const MAX_NODES: u64 = 1_000;
/// Maximum edges in an editor graph (matches EditorGraph::MAX_EDGES).
const MAX_EDGES: u64 = 10_000;

/// Caller-owned payload for creating a graph node atomically in graph + pipeline state.
pub struct NewGraphNode<'a> {
    pub node_id: &'a str,
    pub label: &'a str,
    pub x: f32,
    pub y: f32,
    pub input_ports: &'a [seaglass_types::pipeline::port::PortSpec],
    pub output_ports: &'a [seaglass_types::pipeline::port::PortSpec],
}

struct GraphPosition<'a> {
    node_id: &'a str,
    x: f32,
    y: f32,
}

struct GraphNodeLabelValidation<'a> {
    node_id: &'a str,
    label: &'a str,
}

struct GraphPortSpecListValidation<'a> {
    node_id: &'a str,
    port_role: &'a str,
    specs: &'a [seaglass_types::pipeline::port::PortSpec],
}

struct GraphPortSpecValidation<'a> {
    node_id: &'a str,
    port_role: &'a str,
    spec: &'a seaglass_types::pipeline::port::PortSpec,
}

struct StoredPortLookup<'a> {
    mapping: &'a std::collections::HashMap<u64, u64>,
    port: seaglass_types::pipeline::port::PortId,
    endpoint: &'a str,
}

impl super::document::ProjectDocument {
    /// Add a node to both editor graph and pipeline atomically.
    ///
    /// Creates the graph node with ports and appends a pipeline node
    /// with the given name and `InputSource::Original`.
    pub fn add_graph_node(&mut self, node: &NewGraphNode<'_>) -> Result<(), crate::common::error::DocumentError> {
        // Validate boundary inputs and capacity on materialized graph.
        let snap = self.materialize_fresh()?;
        validate_new_graph_node(&snap.editor_graph, node)?;
        if snap.editor_graph.node_count() >= MAX_NODES {
            return Err(crate::common::error::DocumentError::CapacityExceeded(
                "maximum nodes reached".into(),
            ));
        }

        self.mutate_raw_for_storage(|doc| {
            // --- Editor graph side ---
            let graph_obj = ensure_graph_obj(doc)?;
            let nodes_obj = ensure_map(doc, &graph_obj, crate::project::graph_schema::NODES)?;

            let node_obj = put_map(doc, &nodes_obj, node.node_id)?;
            put_string(doc, &node_obj, crate::project::graph_schema::NODE_ID, Some(node.node_id))?;
            put_string(doc, &node_obj, crate::project::graph_schema::LABEL, Some(node.label))?;
            put_f64(doc, &node_obj, crate::project::graph_schema::X, node.x as f64)?;
            put_f64(doc, &node_obj, crate::project::graph_schema::Y, node.y as f64)?;

            // Determine next port ID from existing ports
            let next_stored_key = find_max_port_id(doc, &nodes_obj)?.saturating_add(1);
            let mut stored_key = next_stored_key;

            let inputs_list = put_list(doc, &node_obj, crate::project::graph_schema::INPUT_PORTS)?;
            for (input_port_index, spec) in node.input_ports.iter().enumerate() {
                let input_obj = insert_map_in_list(doc, &inputs_list, input_port_index)?;
                put_u64(doc, &input_obj, crate::project::graph_schema::PORT_ID, stored_key)?;
                put_string(doc, &input_obj, crate::project::graph_schema::PORT_LABEL, Some(&spec.label))?;
                put_string(doc, &input_obj, crate::project::graph_schema::TYPE_TAG, Some(&spec.type_tag))?;
                put_string(doc, &input_obj, crate::project::graph_schema::DIRECTION, Some(crate::project::graph_schema::DIR_INPUT))?;
                stored_key = stored_key.saturating_add(1);
            }

            let outputs_list = put_list(doc, &node_obj, crate::project::graph_schema::OUTPUT_PORTS)?;
            for (output_port_index, spec) in node.output_ports.iter().enumerate() {
                let output_obj = insert_map_in_list(doc, &outputs_list, output_port_index)?;
                put_u64(doc, &output_obj, crate::project::graph_schema::PORT_ID, stored_key)?;
                put_string(doc, &output_obj, crate::project::graph_schema::PORT_LABEL, Some(&spec.label))?;
                put_string(doc, &output_obj, crate::project::graph_schema::TYPE_TAG, Some(&spec.type_tag))?;
                put_string(doc, &output_obj, crate::project::graph_schema::DIRECTION, Some(crate::project::graph_schema::DIR_OUTPUT))?;
                stored_key = stored_key.saturating_add(1);
            }

            // --- Pipeline side ---
            let pipeline_list = ensure_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?;
            let pipeline_len = doc.length(&pipeline_list);
            let node_map = doc
                .insert_object(&pipeline_list, pipeline_len, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert pipeline node: {e}")))?;
            put_string(doc, &node_map, crate::pipeline::schema::ID, Some(node.node_id))?;
            put_string(doc, &node_map, crate::pipeline::schema::NAME, Some(node.label))?;
            crate::pipeline::source_codec::put_input_source(doc, &node_map, &seaglass_types::pipeline::InputSource::Original)?;

            let pos_obj = put_map(doc, &node_map, crate::pipeline::schema::POSITION)?;
            put_f64(doc, &pos_obj, crate::pipeline::schema::X, node.x as f64)?;
            put_f64(doc, &pos_obj, crate::pipeline::schema::Y, node.y as f64)?;

            // Empty transformations and validations lists
            put_list(doc, &node_map, crate::pipeline::schema::TRANSFORMATIONS)?;
            put_list(doc, &node_map, crate::pipeline::schema::VALIDATIONS)?;

            Ok(())
        })
    }

    /// Remove a node from both editor graph and pipeline.
    /// Also removes any edges connected to that node.
    pub fn remove_graph_node(&mut self, node_id: &str) -> Result<(), crate::common::error::DocumentError> {
        validate_graph_node_id(node_id)?;
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            // --- Editor graph side ---
            let graph_obj = ensure_graph_obj(doc)?;
            let nodes_obj = ensure_map(doc, &graph_obj, crate::project::graph_schema::NODES)?;

            get_map(doc, &nodes_obj, node_id)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("graph node '{node_id}'")))?;

            // Collect port IDs belonging to this node before removing
            let node_stored_keys = collect_node_port_ids(doc, &nodes_obj, node_id)?;

            // Validate connected-edge traversal before deleting the node so corrupt
            // endpoints fail closed without partially mutating graph state.
            let edges_list = ensure_list(doc, &graph_obj, crate::project::graph_schema::EDGES)?;
            let touching_edge_indexes =
                collect_edges_touching_ports(doc, &edges_list, &node_stored_keys)?;

            let pipeline_list = ensure_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?;
            let pipeline_node_index = find_required_pipeline_node_index(PipelineNodeLookup {
                doc,
                pipeline_list: &pipeline_list,
                node_id,
                role: "removed graph node",
            })?;
            let (reset_input_source_nodes, clear_join_source_nodes) = collect_pipeline_nodes_with_input_source(
                doc,
                &pipeline_list,
                node_id,
                pipeline_node_index,
            )?;

            // Delete the node from the nodes map
            doc.delete(&nodes_obj, node_id)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("delete graph node: {e}")))?;

            // Remove edges touching any of those ports
            remove_edges_at_indexes(doc, &edges_list, &touching_edge_indexes)?;

            // --- Pipeline side ---
            doc.delete(&pipeline_list, pipeline_node_index)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("delete pipeline node: {e}")))?;

            // Reset InputSource for any pipeline node that referenced this node
            for item_id in reset_input_source_nodes {
                crate::pipeline::source_codec::put_input_source(doc, &item_id, &seaglass_types::pipeline::InputSource::Original)?;
            }
            for item_id in clear_join_source_nodes {
                crate::pipeline::source_codec::put_join_source(doc, &item_id, None)?;
            }

            Ok(())
        })
    }

    /// Move a graph node to new coordinates.
    /// Updates both editor graph position and pipeline node position.
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "compatibility method preserves the established node id, x coordinate, and y coordinate argument order"))]
    pub fn move_graph_node(&mut self, node_id: &str, x: f32, y: f32) -> Result<(), crate::common::error::DocumentError> {
        validate_graph_node_id(node_id)?;
        validate_graph_position(&GraphPosition { node_id, x, y })?;
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            // --- Editor graph side ---
            let graph_obj = ensure_graph_obj(doc)?;
            let nodes_obj = ensure_map(doc, &graph_obj, crate::project::graph_schema::NODES)?;
            let node_obj = get_map(doc, &nodes_obj, node_id)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("graph node '{node_id}'")))?;
            let pipeline_list = ensure_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?;
            let pipeline_node = find_required_pipeline_node(PipelineNodeLookup {
                doc,
                pipeline_list: &pipeline_list,
                node_id,
                role: "moved graph node",
            })?;

            put_f64(doc, &node_obj, crate::project::graph_schema::X, x as f64)?;
            put_f64(doc, &node_obj, crate::project::graph_schema::Y, y as f64)?;

            // --- Pipeline side ---
            let pos_obj = match get_map(doc, &pipeline_node, crate::pipeline::schema::POSITION)? {
                Some(obj) => obj,
                None => put_map(doc, &pipeline_node, crate::pipeline::schema::POSITION)?,
            };
            put_f64(doc, &pos_obj, crate::pipeline::schema::X, x as f64)?;
            put_f64(doc, &pos_obj, crate::pipeline::schema::Y, y as f64)?;

            Ok(())
        })
    }

}
