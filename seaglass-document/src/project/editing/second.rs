impl super::document::ProjectDocument {
    /// Add a directed edge between two ports.
    ///
    /// Validates direction, type compat, self-loops, and cycles using
    /// the materialized graph. On success, writes the edge and updates
    /// the target pipeline node's InputSource.
    pub fn add_graph_edge(
        &mut self,
        source_port: seaglass_types::pipeline::port::PortId,
        target_port: seaglass_types::pipeline::port::PortId,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_graph_port_id(source_port, "source")?;
        validate_graph_port_id(target_port, "target")?;

        // Validate on the materialized graph first
        let snap = self.materialize_fresh()?;
        let graph = &snap.editor_graph;

        if graph.edge_count() >= MAX_EDGES {
            return Err(crate::common::error::DocumentError::CapacityExceeded(
                "maximum edges reached".into(),
            ));
        }

        // Use EditorGraph's validation by attempting the add on a clone
        let mut test_graph = graph.clone();
        test_graph
            .add_edge(source_port, target_port)
            .map_err(|e| crate::common::error::DocumentError::ValidationError(format!("{e}")))?;

        // Validation passed — find node IDs for pipeline update
        let source_node_id = graph
            .port_owner(source_port)
            .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("port {source_port}")))?
            .to_string();
        let target_node_id = graph
            .port_owner(target_port)
            .ok_or_else(|| crate::common::error::DocumentError::NotFound(format!("port {target_port}")))?
            .to_string();

        // Build graph→stored port ID mapping so we write stored IDs to Automerge.
        // The materializer assigns fresh port IDs via EditorGraph::add_node (which
        // may differ from the IDs stored in Automerge), so edges must use stored
        // IDs for the round-trip to work.
        let graph_to_stored = build_graph_to_stored_port_map(self.doc(), graph)?;

        let stored_source = require_stored_port_id(StoredPortLookup {
            mapping: &graph_to_stored,
            port: source_port,
            endpoint: crate::project::graph_schema::SOURCE,
        })?;
        let stored_target = require_stored_port_id(StoredPortLookup {
            mapping: &graph_to_stored,
            port: target_port,
            endpoint: crate::project::graph_schema::TARGET,
        })?;

        self.mutate_raw_for_storage(|doc| {
            let pipeline_list = ensure_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?;
            let target_pipeline_node = find_required_pipeline_node(PipelineNodeLookup {
                doc,
                pipeline_list: &pipeline_list,
                node_id: &target_node_id,
                role: "edge target graph node",
            })?;
            require_pipeline_node_input_source(doc, &target_pipeline_node, 0)?;

            // --- Editor graph side ---
            let graph_obj = ensure_graph_obj(doc)?;
            let edges_list = ensure_list(doc, &graph_obj, crate::project::graph_schema::EDGES)?;
            let edge_len = doc.length(&edges_list);
            let edge_obj = doc
                .insert_object(&edges_list, edge_len, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert edge: {e}")))?;
            put_u64(doc, &edge_obj, crate::project::graph_schema::SOURCE, stored_source)?;
            put_u64(doc, &edge_obj, crate::project::graph_schema::TARGET, stored_target)?;

            // --- Pipeline side: update target node's InputSource ---
            put_string(
                doc,
                &target_pipeline_node,
                crate::pipeline::schema::INPUT_SOURCE,
                Some(&source_node_id),
            )?;

            Ok(())
        })
    }

    /// Remove an edge between two ports.
    /// Resets the target pipeline node's InputSource to "original".
    pub fn remove_graph_edge(
        &mut self,
        source_port: seaglass_types::pipeline::port::PortId,
        target_port: seaglass_types::pipeline::port::PortId,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_graph_port_id(source_port, "source")?;
        validate_graph_port_id(target_port, "target")?;

        // Find the target node ID from materialized graph for pipeline update
        let snap = self.materialize_fresh()?;
        let source_node_id = snap.editor_graph.port_owner(source_port);
        let target_node_id = snap
            .editor_graph
            .port_owner(target_port)
            .map(|s| s.to_string());

        // Translate graph port IDs to stored Automerge port IDs when the ports
        // exist in the materialized graph. Unknown ports are left as-is so the
        // existing not-found path remains a lookup miss rather than a storage
        // corruption error.
        let graph_to_stored = build_graph_to_stored_port_map(self.doc(), &snap.editor_graph)?;
        let stored_source = if source_node_id.is_some() {
            require_stored_port_id(StoredPortLookup {
                mapping: &graph_to_stored,
                port: source_port,
                endpoint: crate::project::graph_schema::SOURCE,
            })?
        } else {
            source_port.0
        };
        let stored_target = if target_node_id.is_some() {
            require_stored_port_id(StoredPortLookup {
                mapping: &graph_to_stored,
                port: target_port,
                endpoint: crate::project::graph_schema::TARGET,
            })?
        } else {
            target_port.0
        };

        self.mutate_raw_for_storage(|doc| {
            let target_pipeline_node = if let Some(target_id) = target_node_id.as_deref() {
                let pipeline_list = ensure_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?;
                let item_id = find_required_pipeline_node(PipelineNodeLookup {
                    doc,
                    pipeline_list: &pipeline_list,
                    node_id: target_id,
                    role: "edge target graph node",
                })?;
                require_pipeline_node_input_source(doc, &item_id, 0)?;
                Some(item_id)
            } else {
                None
            };

            // --- Editor graph side ---
            let graph_obj = ensure_graph_obj(doc)?;
            let edges_list = ensure_list(doc, &graph_obj, crate::project::graph_schema::EDGES)?;
            let edge_len = doc.length(&edges_list);

            let mut is_removed = false;
            for i in (0..edge_len).rev() {
                let Some(edge_obj) = get_list_map(doc, &edges_list, i)? else {
                    return Err(crate::common::error::DocumentError::MaterializeError(format!(
                        "graph edge at index {i} must be a map"
                    )));
                };
                let src = require_edge_endpoint(doc, &edge_obj, i, crate::project::graph_schema::SOURCE)?;
                let tgt = require_edge_endpoint(doc, &edge_obj, i, crate::project::graph_schema::TARGET)?;
                if src == stored_source && tgt == stored_target {
                    doc.delete(&edges_list, i)
                        .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("delete edge: {e}")))?;
                    is_removed = true;
                    break;
                }
            }

            if !is_removed {
                return Err(crate::common::error::DocumentError::NotFound(format!(
                    "edge {source_port} → {target_port}"
                )));
            }

            // --- Pipeline side: reset InputSource ---
            if let Some(item_id) = target_pipeline_node {
                put_string(doc, &item_id, crate::pipeline::schema::INPUT_SOURCE, Some("original"))?;
            }

            Ok(())
        })
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------
