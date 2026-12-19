impl super::document::ProjectDocument {
    /// Apply a set of pipeline changes using targeted Automerge mutations.
    ///
    /// Apply the full batch to a staged document first, then swap
    /// it in only if every change succeeds. This keeps the public contract
    /// fail-fast and atomic.
    pub fn apply_changes(&mut self, changes: &[crate::common::diff::PipelineChange]) -> Result<(), crate::common::error::DocumentError> {
        self.materialize_fresh()?;
        let snapshot = self.save();
        let mut staged = super::document::ProjectDocument::from_bytes(&snapshot)?;
        staged.apply_changes_in_place(changes)?;
        self.replace_with(staged);
        Ok(())
    }

    fn apply_changes_in_place(&mut self, changes: &[crate::common::diff::PipelineChange]) -> Result<(), crate::common::error::DocumentError> {
        for (index, change) in changes.iter().enumerate() {
            let change_index = u32::try_from(index).map_err(|_| {
                crate::common::error::DocumentError::ValidationError(format!("change index exceeds u32: {index}"))
            })?;
            self.apply_single_change(change).map_err(|error| {
                crate::common::error::DocumentError::ApplyChangesFailed {
                    index: change_index,
                    change: describe_pipeline_change(change),
                    error: error.to_string(),
                }
            })?;
        }
        Ok(())
    }

    fn apply_single_change(&mut self, change: &crate::common::diff::PipelineChange) -> Result<(), crate::common::error::DocumentError> {
        match change {
            crate::common::diff::PipelineChange::NodeAdded(node) => self.apply_node_added(node),
            crate::common::diff::PipelineChange::NodeRemoved(node_id) => self.apply_node_removed(node_id),
            crate::common::diff::PipelineChange::NodeNameChanged { node_id, name } => {
                validate_node_name_change(NodeNameChange { node_id, name })?;
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;
                    put_string(doc, &node_obj, crate::pipeline::schema::NAME, Some(name))?;
                    Ok(())
                })
            }
            crate::common::diff::PipelineChange::NodeRoleChanged { node_id, role } => {
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;
                    crate::pipeline::writer::put_node_role(doc, &node_obj, *role)
                })
            }
            crate::common::diff::PipelineChange::NodePositionChanged { node_id, position } => {
                validate_node_position_change(node_id, *position)?;
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;
                    if let Some(pos) = position {
                        let pos_obj = match get_map(doc, &node_obj, crate::pipeline::schema::POSITION)? {
                            Some(obj) => obj,
                            None => doc
                                .put_object(&node_obj, crate::pipeline::schema::POSITION, automerge::ObjType::Map)
                                .map_err(|e| {
                                    crate::common::error::DocumentError::HydrateError(format!("put position: {e}"))
                                })?,
                        };
                        put_f64(doc, &pos_obj, crate::pipeline::schema::X, pos.x as f64)?;
                        put_f64(doc, &pos_obj, crate::pipeline::schema::Y, pos.y as f64)?;
                    } else {
                        doc.delete(&node_obj, crate::pipeline::schema::POSITION).map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("delete position: {e}"))
                        })?;
                    }
                    Ok(())
                })
            }
            crate::common::diff::PipelineChange::NodeInputSourceChanged { node_id, source } => {
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;
                    crate::pipeline::source_codec::put_input_source(doc, &node_obj, source)?;
                    Ok(())
                })
            }
            crate::common::diff::PipelineChange::NodeJoinSourceChanged { node_id, source } => {
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;
                    crate::pipeline::source_codec::put_join_source(doc, &node_obj, source.as_ref())?;
                    Ok(())
                })
            }
            crate::common::diff::PipelineChange::TransformationsReplaced {
                node_id,
                transformations,
            } => {
                validate_transformations_replaced(TransformationReplacement {
                    node_id,
                    transformations,
                })?;
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;

                    // Replace: delete old list, create new
                    if get_list(doc, &node_obj, crate::pipeline::schema::TRANSFORMATIONS)?.is_some() {
                        doc.delete(&node_obj, crate::pipeline::schema::TRANSFORMATIONS).map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("delete transformations list: {e}"))
                        })?;
                    }
                    let list = doc
                        .put_object(&node_obj, crate::pipeline::schema::TRANSFORMATIONS, automerge::ObjType::List)
                        .map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("put transformations list: {e}"))
                        })?;
                    for (i, t) in transformations.iter().enumerate() {
                        let t_obj = doc.insert_object(&list, i, automerge::ObjType::Map).map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("insert transform: {e}"))
                        })?;
                        crate::pipeline::hydrate::hydrate_transformation_into(doc, &t_obj, t)?;
                    }
                    Ok(())
                })
            }
            crate::common::diff::PipelineChange::ValidationsReplaced {
                node_id,
                validations,
            } => {
                validate_validations_replaced(ValidationReplacement {
                    node_id,
                    validations,
                })?;
                self.mutate_raw_for_storage(|doc| {
                    let node_obj = find_pipeline_node(doc, node_id)?;

                    if get_list(doc, &node_obj, crate::pipeline::schema::VALIDATIONS)?.is_some() {
                        doc.delete(&node_obj, crate::pipeline::schema::VALIDATIONS).map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("delete validations list: {e}"))
                        })?;
                    }
                    let list = doc
                        .put_object(&node_obj, crate::pipeline::schema::VALIDATIONS, automerge::ObjType::List)
                        .map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("put validations list: {e}"))
                        })?;
                    for (i, v) in validations.iter().enumerate() {
                        let v_obj = doc.insert_object(&list, i, automerge::ObjType::Map).map_err(|e| {
                            crate::common::error::DocumentError::HydrateError(format!("insert validation: {e}"))
                        })?;
                        crate::pipeline::hydrate::hydrate_validation_into(doc, &v_obj, v)?;
                    }
                    Ok(())
                })
            }
            crate::common::diff::PipelineChange::MetadataChanged(metadata) => self.mutate_raw_for_storage(|doc| {
                let meta_obj = doc
                    .put_object(&automerge::ROOT, crate::pipeline::schema::METADATA, automerge::ObjType::Map)
                    .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put metadata: {e}")))?;
                crate::pipeline::hydrate::hydrate_metadata_into(doc, &meta_obj, metadata)?;
                Ok(())
            }),
            crate::common::diff::PipelineChange::IoConfigChanged(io) => self.mutate_raw_for_storage(|doc| {
                let io_obj = doc
                    .put_object(&automerge::ROOT, crate::pipeline::schema::IO, automerge::ObjType::Map)
                    .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put io: {e}")))?;
                crate::pipeline::hydrate::hydrate_io_config_into(doc, &io_obj, io)?;
                Ok(())
            }),
            crate::common::diff::PipelineChange::ExecutionConfigChanged(exec) => self.mutate_raw_for_storage(|doc| {
                let exec_obj = doc
                    .put_object(&automerge::ROOT, crate::pipeline::schema::EXECUTION, automerge::ObjType::Map)
                    .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put execution: {e}")))?;
                crate::pipeline::hydrate::hydrate_execution_config_into(doc, &exec_obj, exec)?;
                Ok(())
            }),
            crate::common::diff::PipelineChange::ValidationConfigChanged(val) => self.mutate_raw_for_storage(|doc| {
                let val_obj = doc
                    .put_object(&automerge::ROOT, crate::pipeline::schema::VALIDATION, automerge::ObjType::Map)
                    .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put validation: {e}")))?;
                crate::pipeline::hydrate::hydrate_validation_config_into(doc, &val_obj, val)?;
                Ok(())
            }),
        }
    }

    fn apply_node_added(&mut self, node: &seaglass_types::pipeline::node::Node) -> Result<(), crate::common::error::DocumentError> {
        validate_node_added(self.doc(), node)?;

        self.mutate_raw_for_storage(|doc| {
            let pipeline_list = match get_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)? {
                Some(list) => list,
                None => doc
                    .put_object(&automerge::ROOT, crate::pipeline::schema::PIPELINE, automerge::ObjType::List)
                    .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("put pipeline list: {e}")))?,
            };
            let len = doc.length(&pipeline_list);
            let node_obj = doc
                .insert_object(&pipeline_list, len, automerge::ObjType::Map)
                .map_err(|e| crate::common::error::DocumentError::HydrateError(format!("insert node: {e}")))?;
            crate::pipeline::hydrate::hydrate_node_into(doc, &node_obj, node)?;
            Ok(())
        })
    }

    fn apply_node_removed(&mut self, node_id: &str) -> Result<(), crate::common::error::DocumentError> {
        self.mutate_raw_for_storage(|doc| {
            let pipeline_list = get_list(doc, &automerge::ROOT, crate::pipeline::schema::PIPELINE)?
                .ok_or_else(|| crate::common::error::DocumentError::NotFound("pipeline list".into()))?;
            let len = doc.length(&pipeline_list);
            let mut target_index = None;
            for i in 0..len {
                let Some(obj) = get_list_map(doc, &pipeline_list, i)? else {
                    return Err(malformed_pipeline_node_error(i, "must be a map"));
                };
                let id = required_pipeline_node_id(doc, &obj, i)?;
                if id == node_id {
                    target_index = Some(i);
                }
            }
            let Some(index) = target_index else {
                return Err(crate::common::error::DocumentError::NotFound(format!("node '{node_id}'")));
            };
            doc.delete(&pipeline_list, index)
                .map_err(|e| crate::common::error::DocumentError::MaterializeError(format!("delete node: {e}")))?;
            Ok(())
        })
    }
}
