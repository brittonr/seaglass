//! Pipeline diff: compute changes between two Pipeline snapshots.
//!
//! Functional core: pure comparison, no I/O or Automerge operations.

const CONFIG_CHANGE_VARIANT_COUNT: usize = 4;

/// A single change between two Pipeline snapshots.
#[derive(Debug, Clone)]
pub enum PipelineChange {
    /// A node was added.
    NodeAdded(Box<seaglass_types::pipeline::node::Node>),
    /// A node was removed (by ID).
    NodeRemoved(String),
    /// A node's display name changed.
    NodeNameChanged { node_id: String, name: String },
    /// A node's declared execution role changed.
    NodeRoleChanged {
        node_id: String,
        role: Option<seaglass_types::pipeline::node_role::NodeRoleKind>,
    },
    /// A node's position changed.
    NodePositionChanged {
        node_id: String,
        position: Option<seaglass_types::pipeline::position::Position>,
    },
    /// A node's input source changed.
    NodeInputSourceChanged {
        node_id: String,
        source: seaglass_types::pipeline::input_source::InputSource,
    },
    /// A node's optional join source changed.
    NodeJoinSourceChanged {
        node_id: String,
        source: Option<seaglass_types::pipeline::input_source::InputSource>,
    },
    /// A node's transformation list changed (full replacement).
    TransformationsReplaced {
        node_id: String,
        transformations: Vec<seaglass_types::pipeline::transformation::Transformation>,
    },
    /// A node's validation list changed (full replacement).
    ValidationsReplaced {
        node_id: String,
        validations: Vec<seaglass_types::pipeline::validation_item::Validation>,
    },
    /// Pipeline metadata changed.
    MetadataChanged(seaglass_types::pipeline::config::Metadata),
    /// IO configuration changed.
    IoConfigChanged(Box<seaglass_types::pipeline::config::IoConfig>),
    /// Execution configuration changed.
    ExecutionConfigChanged(seaglass_types::pipeline::config::ExecutionConfig),
    /// Validation configuration changed.
    ValidationConfigChanged(seaglass_types::pipeline::config::ValidationConfig),
}

/// Compute the diff between two Pipeline snapshots.
///
/// Returns an empty vec if the pipelines are identical (modulo runtime
/// fields like `dirty`, `input_df`, `output_df`, `execution_state`).
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
pub fn compute_diff(
    before: &seaglass_types::pipeline::pipeline::Pipeline,
    after: &seaglass_types::pipeline::pipeline::Pipeline,
) -> Vec<PipelineChange> {
    let mut changes = diff_nodes(&before.pipeline, &after.pipeline);
    changes.extend(diff_configs(before, after));
    changes
}

/// Diff the node lists. Detects added, removed, and modified nodes.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::assertion_density,
        reason = "functional document core returns typed errors while caller-owned tests assert outcomes"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
fn diff_nodes(
    before: &[seaglass_types::pipeline::node::Node],
    after: &[seaglass_types::pipeline::node::Node],
) -> Vec<PipelineChange> {
    let before_map: std::collections::BTreeMap<&str, &seaglass_types::pipeline::node::Node> =
        before.iter().map(|n| (n.id.as_str(), n)).collect();
    let after_map: std::collections::BTreeMap<&str, &seaglass_types::pipeline::node::Node> =
        after.iter().map(|n| (n.id.as_str(), n)).collect();
    let reserved_change_entries = before.len().saturating_add(after.len());
    let mut changes = Vec::with_capacity(reserved_change_entries);

    // Removed nodes
    for id in before_map.keys() {
        if !after_map.contains_key(id) {
            changes.push(PipelineChange::NodeRemoved(id.to_string()));
        }
    }

    // Added and modified nodes
    for (id, after_node) in &after_map {
        match before_map.get(id) {
            None => {
                changes.push(PipelineChange::NodeAdded(Box::new((*after_node).clone())));
            }
            Some(before_node) => {
                changes.extend(diff_single_node(before_node, after_node));
            }
        }
    }

    changes
}

/// Diff a single node's mutable fields.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
fn diff_single_node(
    before: &seaglass_types::pipeline::node::Node,
    after: &seaglass_types::pipeline::node::Node,
) -> Vec<PipelineChange> {
    debug_assert_eq!(
        before.id, after.id,
        "diff_single_node called with mismatched IDs"
    );

    let id = &after.id;
    let mut changes = Vec::new();

    if before.name != after.name {
        changes.push(PipelineChange::NodeNameChanged {
            node_id: id.to_string(),
            name: after.name.clone(),
        });
    }

    if before.role != after.role {
        changes.push(PipelineChange::NodeRoleChanged {
            node_id: id.to_string(),
            role: after.role,
        });
    }

    if before.position != after.position {
        changes.push(PipelineChange::NodePositionChanged {
            node_id: id.to_string(),
            position: after.position,
        });
    }

    if before.input_source != after.input_source {
        changes.push(PipelineChange::NodeInputSourceChanged {
            node_id: id.to_string(),
            source: after.input_source.clone(),
        });
    }

    if before.join_source != after.join_source {
        changes.push(PipelineChange::NodeJoinSourceChanged {
            node_id: id.to_string(),
            source: after.join_source.clone(),
        });
    }

    if before.transformations != after.transformations {
        changes.push(PipelineChange::TransformationsReplaced {
            node_id: id.to_string(),
            transformations: after.transformations.clone(),
        });
    }

    if before.validations != after.validations {
        changes.push(PipelineChange::ValidationsReplaced {
            node_id: id.to_string(),
            validations: after.validations.clone(),
        });
    }

    changes
}

/// Diff top-level config sections.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for required iterator, string, allocation, or trait operations"
    )
)]
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::path_segment_repetition,
        reason = "compatibility API preserves the established domain-qualified public name"
    )
)]
fn diff_configs(
    before: &seaglass_types::pipeline::pipeline::Pipeline,
    after: &seaglass_types::pipeline::pipeline::Pipeline,
) -> Vec<PipelineChange> {
    let mut changes = Vec::new();
    if before.metadata != after.metadata {
        changes.push(PipelineChange::MetadataChanged(after.metadata.clone()));
    }

    if before.io != after.io {
        changes.push(PipelineChange::IoConfigChanged(Box::new(after.io.clone())));
    }

    if before.execution != after.execution {
        changes.push(PipelineChange::ExecutionConfigChanged(
            after.execution.clone(),
        ));
    }

    if before.validation != after.validation {
        changes.push(PipelineChange::ValidationConfigChanged(
            after.validation.clone(),
        ));
    }

    debug_assert!(changes.len() <= CONFIG_CHANGE_VARIANT_COUNT);
    debug_assert!(changes.iter().all(|change| matches!(
        change,
        PipelineChange::MetadataChanged(_)
            | PipelineChange::IoConfigChanged(_)
            | PipelineChange::ExecutionConfigChanged(_)
            | PipelineChange::ValidationConfigChanged(_)
    )));
    changes
}
