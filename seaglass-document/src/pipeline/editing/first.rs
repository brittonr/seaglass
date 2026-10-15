/// Maximum pipeline nodes (matches typical UI limits).
const MAX_NODES: usize = 1000;

impl super::document::PipelineDocument {
    // -------------------------------------------------------------------
    // Node mutations (Task 2.1)
    // -------------------------------------------------------------------

    /// Add a node to the pipeline. Appends at the end of the node list.
    pub fn add_node(&mut self, node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let nodes_list = get_list(doc, &automerge::ROOT, super::schema::PIPELINE)?;
            let current_node_count = nodes_list.as_ref().map_or(0, |list| doc.length(list));
            validate_node_for_add(doc, nodes_list.as_ref(), node, current_node_count)?;

            let nodes_list = match nodes_list {
                Some(list) => list,
                None => put_list(doc, &automerge::ROOT, super::schema::PIPELINE)?,
            };
            let len = doc.length(&nodes_list);

            let node_obj = doc
                .insert_object(&nodes_list, len, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert node: {e}")))?;
            super::hydrate::hydrate_node_into(doc, &node_obj, node)?;
            Ok(())
        })
    }

    /// Remove a node by ID. Returns error if not found.
    pub fn remove_node(&mut self, node_id: &str) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let nodes_list = get_list(doc, &automerge::ROOT, super::schema::PIPELINE)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound("pipeline list missing".into()))?;

            let index = find_node_index(doc, &nodes_list, node_id)?;
            doc.delete(&nodes_list, index)
                .map_err(|e| crate::common::error::DocumentError::MaterializeError(format!("delete node: {e}")))?;
            Ok(())
        })
    }

    /// Update a node's display name.
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "compatibility method preserves the established node id and display name argument order"))]
    pub fn update_node_name(&mut self, node_id: &str, name: &str) -> Result<(), crate::common::error::DocumentError> {
        validate_node_name_update(super::codec_core::NodeNameUpdateFacts { node_id, name })?;

        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let node_obj = find_node_obj(doc, node_id)?;
            put_string(doc, &node_obj, super::schema::NAME, Some(name))?;
            Ok(())
        })
    }

    /// Update a node's position.
    #[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "compatibility method preserves the established node id, x coordinate, and y coordinate argument order"))]
    pub fn update_node_position(
        &mut self,
        node_id: &str,
        x: f32,
        y: f32,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_position_update(super::codec_core::NodePositionUpdateFacts {
            node_id,
            position: super::codec_core::NodePositionFacts { x, y },
        })?;

        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let node_obj = find_node_obj(doc, node_id)?;

            // Create or overwrite position map
            let pos_obj = match get_map(doc, &node_obj, super::schema::POSITION)? {
                Some(obj) => obj,
                None => doc
                    .put_object(&node_obj, super::schema::POSITION, automerge::ObjType::Map)
                    .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put position: {e}")))?,
            };
            put_f64(doc, &pos_obj, super::schema::X, x as f64)?;
            put_f64(doc, &pos_obj, super::schema::Y, y as f64)?;
            Ok(())
        })
    }

    /// Set a node's input source.
    pub fn set_input_source(
        &mut self,
        node_id: &str,
        source: &seaglass_types::pipeline::input_source::InputSource,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_input_source_update(node_id, source)?;

        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let node_obj = find_node_obj(doc, node_id)?;
            put_string(doc, &node_obj, super::schema::INPUT_SOURCE, Some(source.as_str()))?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------
    // Transformation mutations (Task 2.2)
    // -------------------------------------------------------------------

    /// Add a transformation to a node. Appends at the end.
    pub fn add_transformation(
        &mut self,
        node_id: &str,
        transform: &seaglass_types::pipeline::transformation::Transformation,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_transformation_for_mutation(node_id, transform)?;

        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let node_obj = find_node_obj(doc, node_id)?;

            let transforms_list = match get_list(doc, &node_obj, super::schema::TRANSFORMATIONS)? {
                Some(list) => list,
                None => doc
                    .put_object(&node_obj, super::schema::TRANSFORMATIONS, automerge::ObjType::List)
                    .map_err(|e| {
                        crate::common::error::DocumentError::HydrateError(format!("put transforms list: {e}"))
                    })?,
            };

            let len = doc.length(&transforms_list);
            let t_obj = doc
                .insert_object(&transforms_list, len, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert transform: {e}")))?;
            super::hydrate::hydrate_transformation_into(doc, &t_obj, transform)?;
            Ok(())
        })
    }

    /// Remove a transformation from a node by index.
    pub fn remove_transformation(
        &mut self,
        node_id: &str,
        index: u32,
    ) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let node_obj = find_node_obj(doc, node_id)?;

            let transforms_list = get_list(doc, &node_obj, super::schema::TRANSFORMATIONS)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound("transformations list missing".into()))?;

            let len = doc.length(&transforms_list);
            let idx = usize::try_from(index).map_err(|_| {
                crate::common::error::DocumentError::MaterializeError(format!("transform index exceeds usize: {index}"))
            })?;
            if idx >= len {
                let item_count = u32::try_from(len).map_err(|_| {
                    crate::common::error::DocumentError::MaterializeError(
                        "transformation count exceeds u32 boundary".to_string(),
                    )
                })?;
                return Err(crate::common::error::DocumentError::IndexOutOfBounds {
                    index,
                    item_count,
                });
            }

            doc.delete(&transforms_list, idx)
                .map_err(|e| crate::common::error::DocumentError::MaterializeError(format!("delete transform: {e}")))?;
            Ok(())
        })
    }

    /// Replace a transformation at the given index.
    pub fn update_transformation(
        &mut self,
        node_id: &str,
        index: u32,
        transform: &seaglass_types::pipeline::transformation::Transformation,
    ) -> Result<(), crate::common::error::DocumentError> {
        validate_transformation_for_mutation(node_id, transform)?;

        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let node_obj = find_node_obj(doc, node_id)?;

            let transforms_list = get_list(doc, &node_obj, super::schema::TRANSFORMATIONS)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound("transformations list missing".into()))?;

            let len = doc.length(&transforms_list);
            let idx = usize::try_from(index).map_err(|_| {
                crate::common::error::DocumentError::MaterializeError(format!("transform index exceeds usize: {index}"))
            })?;
            if idx >= len {
                let item_count = u32::try_from(len).map_err(|_| {
                    crate::common::error::DocumentError::MaterializeError(
                        "transformation count exceeds u32 boundary".to_string(),
                    )
                })?;
                return Err(crate::common::error::DocumentError::IndexOutOfBounds {
                    index,
                    item_count,
                });
            }

            // Overwrite: delete then insert at same position
            doc.delete(&transforms_list, idx).map_err(|e| {
                crate::common::error::DocumentError::MaterializeError(format!("delete old transform: {e}"))
            })?;

            let t_obj = doc
                .insert_object(&transforms_list, idx, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert new transform: {e}")))?;
            super::hydrate::hydrate_transformation_into(doc, &t_obj, transform)?;
            Ok(())
        })
    }

    // -------------------------------------------------------------------
    // Config mutations (Task 2.3)
    // -------------------------------------------------------------------

    /// Replace the metadata section.
    pub fn update_metadata(&mut self, metadata: &seaglass_types::pipeline::config::Metadata) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let meta_obj = doc
                .put_object(&automerge::ROOT, super::schema::METADATA, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put metadata: {e}")))?;
            super::hydrate::hydrate_metadata_into(doc, &meta_obj, metadata)?;
            Ok(())
        })
    }

    /// Replace the IO configuration section.
    pub fn update_io_config(&mut self, io: &seaglass_types::pipeline::config::IoConfig) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let io_obj = doc
                .put_object(&automerge::ROOT, super::schema::IO, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put io: {e}")))?;
            super::hydrate::hydrate_io_config_into(doc, &io_obj, io)?;
            Ok(())
        })
    }

    /// Replace the execution configuration section.
    pub fn update_execution_config(&mut self, exec: &seaglass_types::pipeline::config::ExecutionConfig) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let exec_obj = doc
                .put_object(&automerge::ROOT, super::schema::EXECUTION, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put execution: {e}")))?;
            super::hydrate::hydrate_execution_config_into(doc, &exec_obj, exec)?;
            Ok(())
        })
    }

    /// Replace the validation configuration section.
    pub fn update_validation_config(
        &mut self,
        val: &seaglass_types::pipeline::config::ValidationConfig,
    ) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        self.mutate_raw_for_storage(|doc| {
            let val_obj = doc
                .put_object(&automerge::ROOT, super::schema::VALIDATION, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put validation: {e}")))?;
            super::hydrate::hydrate_validation_config_into(doc, &val_obj, val)?;
            Ok(())
        })
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------
