//! Pure bulk node operation planning.
//!
//! Functional core only: shells provide selected IDs, graph facts, generated IDs,
//! permissions, and operation details. Command execution remains outside this
//! module.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use thiserror::Error;

/// Bulk failure policy selected by the shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BulkFailurePolicy {
    AllOrNothing,
    BestEffort,
}

/// Bulk operation requested for selected nodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BulkNodeOperation {
    Delete,
    Duplicate,
    Move { dx: i32, dy: i32 },
    SetEnabled { enabled: bool },
    AddTransform { transform_type: String },
    ClearTransforms,
    Validate,
    ExportSelected { output_path: String },
}

/// Minimal graph facts required by the bulk planner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkGraphFacts {
    pub node_ids: Vec<String>,
    pub edges: Vec<(String, String)>,
}

/// Bulk plan request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkNodePlanRequest {
    pub selected_node_ids: Vec<String>,
    pub operation: BulkNodeOperation,
    pub graph: BulkGraphFacts,
    pub generated_node_ids: Vec<String>,
    pub policy: BulkFailurePolicy,
    pub export_allowed: bool,
}

/// Deterministic plan action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BulkNodePlanAction {
    Delete {
        node_id: String,
    },
    Duplicate {
        node_id: String,
        generated_node_id: String,
    },
    Move {
        node_id: String,
        dx: i32,
        dy: i32,
    },
    SetEnabled {
        node_id: String,
        enabled: bool,
    },
    AddTransform {
        node_id: String,
        transform_type: String,
    },
    ClearTransforms {
        node_id: String,
    },
    Validate {
        node_id: String,
    },
    ExportSelected {
        node_id: String,
        output_path: String,
    },
}

/// Planned actions plus diagnostics for best-effort skips.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkNodePlan {
    pub actions: Vec<BulkNodePlanAction>,
    pub skipped_node_ids: Vec<String>,
    pub diagnostics: Vec<BulkNodePlanDiagnostic>,
}

/// Non-fatal best-effort diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BulkNodePlanDiagnostic {
    pub node_id: String,
    pub reason: BulkNodePlanError,
}

/// Fail-closed planner errors.
#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum BulkNodePlanError {
    #[error("bulk operation requires at least one selected node")]
    EmptySelection,
    #[error("selected node does not exist: {node_id}")]
    MissingNode { node_id: String },
    #[error("generated duplicate node id conflicts or repeats: {node_id}")]
    DuplicateGeneratedId { node_id: String },
    #[error("bulk transform type is invalid")]
    InvalidTransform,
    #[error("node {node_id} has downstream dependencies outside the selected set")]
    DependencyConflict { node_id: String },
    #[error("export selected is not permitted")]
    PermissionDenied,
    #[error("selection contains stale node id: {node_id}")]
    StaleSelection { node_id: String },
    #[error("export selected requires an output path")]
    MissingExportPath,
}

fn known_nodes(graph: &BulkGraphFacts) -> BTreeSet<String> {
    graph.node_ids.iter().cloned().collect()
}

fn selected_set(selected_node_ids: &[String]) -> BTreeSet<String> {
    selected_node_ids.iter().cloned().collect()
}

fn sorted_selected(selected_node_ids: &[String]) -> Vec<String> {
    let mut selected = selected_node_ids.to_vec();
    selected.sort();
    selected.dedup();
    selected
}

fn validate_selection(request: &BulkNodePlanRequest) -> Result<Vec<String>, BulkNodePlanError> {
    if request.selected_node_ids.is_empty() {
        return Err(BulkNodePlanError::EmptySelection);
    }

    let known = known_nodes(&request.graph);
    for node_id in &request.selected_node_ids {
        if node_id.trim().is_empty() || !known.contains(node_id) {
            return Err(BulkNodePlanError::StaleSelection {
                node_id: node_id.clone(),
            });
        }
    }

    Ok(sorted_selected(&request.selected_node_ids))
}

fn validate_generated_ids(
    request: &BulkNodePlanRequest,
    selected: &[String],
) -> Result<(), BulkNodePlanError> {
    if !matches!(request.operation, BulkNodeOperation::Duplicate) {
        return Ok(());
    }

    if request.generated_node_ids.len() != selected.len() {
        return Err(BulkNodePlanError::DuplicateGeneratedId {
            node_id: String::new(),
        });
    }

    let known = known_nodes(&request.graph);
    let mut generated = BTreeSet::new();
    for generated_id in &request.generated_node_ids {
        if generated_id.trim().is_empty()
            || known.contains(generated_id)
            || !generated.insert(generated_id.clone())
        {
            return Err(BulkNodePlanError::DuplicateGeneratedId {
                node_id: generated_id.clone(),
            });
        }
    }

    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "dependency checks traverse owned graph edges and selection sets through non-const APIs"
    )
)]
fn dependency_conflict(
    request: &BulkNodePlanRequest,
    node_id: &str,
    selected: &BTreeSet<String>,
) -> bool {
    matches!(request.operation, BulkNodeOperation::Delete)
        && request
            .graph
            .edges
            .iter()
            .any(|(source, target)| source == node_id && !selected.contains(target))
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "bulk operation validation normalizes owned text through non-const string APIs"
    )
)]
fn validate_operation(request: &BulkNodePlanRequest) -> Result<(), BulkNodePlanError> {
    match &request.operation {
        BulkNodeOperation::AddTransform { transform_type } if transform_type.trim().is_empty() => {
            Err(BulkNodePlanError::InvalidTransform)
        }
        BulkNodeOperation::ExportSelected { output_path } if output_path.trim().is_empty() => {
            Err(BulkNodePlanError::MissingExportPath)
        }
        BulkNodeOperation::ExportSelected { .. } if !request.export_allowed => {
            Err(BulkNodePlanError::PermissionDenied)
        }
        _ => Ok(()),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "bulk action planning clones owned node and operation values through non-const APIs"
    )
)]
fn action_for_node(
    request: &BulkNodePlanRequest,
    node_id: &str,
    duplicate_index: usize,
) -> BulkNodePlanAction {
    match &request.operation {
        BulkNodeOperation::Delete => BulkNodePlanAction::Delete {
            node_id: node_id.to_string(),
        },
        BulkNodeOperation::Duplicate => BulkNodePlanAction::Duplicate {
            node_id: node_id.to_string(),
            generated_node_id: request.generated_node_ids[duplicate_index].clone(),
        },
        BulkNodeOperation::Move { dx, dy } => BulkNodePlanAction::Move {
            node_id: node_id.to_string(),
            dx: *dx,
            dy: *dy,
        },
        BulkNodeOperation::SetEnabled { enabled } => BulkNodePlanAction::SetEnabled {
            node_id: node_id.to_string(),
            enabled: *enabled,
        },
        BulkNodeOperation::AddTransform { transform_type } => BulkNodePlanAction::AddTransform {
            node_id: node_id.to_string(),
            transform_type: transform_type.clone(),
        },
        BulkNodeOperation::ClearTransforms => BulkNodePlanAction::ClearTransforms {
            node_id: node_id.to_string(),
        },
        BulkNodeOperation::Validate => BulkNodePlanAction::Validate {
            node_id: node_id.to_string(),
        },
        BulkNodeOperation::ExportSelected { output_path } => BulkNodePlanAction::ExportSelected {
            node_id: node_id.to_string(),
            output_path: output_path.clone(),
        },
    }
}

/// Plan a deterministic bulk node operation.
pub fn plan_bulk_node_operation(
    request: BulkNodePlanRequest,
) -> Result<BulkNodePlan, BulkNodePlanError> {
    validate_operation(&request)?;
    let selected = validate_selection(&request)?;
    validate_generated_ids(&request, &selected)?;

    let selected_ids = selected_set(&selected);
    let mut plan = BulkNodePlan::default();

    for (index, node_id) in selected.iter().enumerate() {
        if dependency_conflict(&request, node_id, &selected_ids) {
            let reason = BulkNodePlanError::DependencyConflict {
                node_id: node_id.clone(),
            };
            if request.policy == BulkFailurePolicy::AllOrNothing {
                return Err(reason);
            }
            plan.skipped_node_ids.push(node_id.clone());
            plan.diagnostics.push(BulkNodePlanDiagnostic {
                node_id: node_id.clone(),
                reason,
            });
            continue;
        }

        plan.actions.push(action_for_node(&request, node_id, index));
    }

    Ok(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NODE_A: &str = "node-a";
    const NODE_B: &str = "node-b";
    const NODE_C: &str = "node-c";
    const NODE_D: &str = "node-d";
    const DUP_A: &str = "dup-a";
    const DUP_B: &str = "dup-b";
    const MISSING_NODE: &str = "missing-node";
    const TRANSFORM_TYPE: &str = "Uppercase";
    const EXPORT_PATH: &str = "out/selected.csv";
    const MOVE_DX: i32 = 8;
    const MOVE_DY: i32 = -4;

    fn graph() -> BulkGraphFacts {
        BulkGraphFacts {
            node_ids: vec![
                NODE_A.to_string(),
                NODE_B.to_string(),
                NODE_C.to_string(),
                NODE_D.to_string(),
            ],
            edges: vec![
                (NODE_A.to_string(), NODE_B.to_string()),
                (NODE_B.to_string(), NODE_C.to_string()),
            ],
        }
    }

    fn request(operation: BulkNodeOperation, selected: &[&str]) -> BulkNodePlanRequest {
        BulkNodePlanRequest {
            selected_node_ids: selected
                .iter()
                .map(|node_id| (*node_id).to_string())
                .collect(),
            operation,
            graph: graph(),
            generated_node_ids: Vec::new(),
            policy: BulkFailurePolicy::AllOrNothing,
            export_allowed: true,
        }
    }

    #[test]
    fn plans_delete_and_duplicate_actions() {
        let delete = request(BulkNodeOperation::Delete, &[NODE_C, NODE_D]);
        let mut duplicate = request(BulkNodeOperation::Duplicate, &[NODE_B, NODE_A]);
        duplicate.generated_node_ids = vec![DUP_A.to_string(), DUP_B.to_string()];

        assert!(matches!(
            plan_bulk_node_operation(delete).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::Delete { .. })
        ));
        assert_eq!(
            plan_bulk_node_operation(duplicate).map(|plan| plan.actions),
            Ok(vec![
                BulkNodePlanAction::Duplicate {
                    node_id: NODE_A.to_string(),
                    generated_node_id: DUP_A.to_string(),
                },
                BulkNodePlanAction::Duplicate {
                    node_id: NODE_B.to_string(),
                    generated_node_id: DUP_B.to_string(),
                },
            ])
        );
    }

    #[test]
    fn plans_move_enable_and_transform_actions() {
        let movement = request(
            BulkNodeOperation::Move {
                dx: MOVE_DX,
                dy: MOVE_DY,
            },
            &[NODE_A],
        );
        let set_enabled = request(BulkNodeOperation::SetEnabled { enabled: false }, &[NODE_A]);
        let add_transform = request(
            BulkNodeOperation::AddTransform {
                transform_type: TRANSFORM_TYPE.to_string(),
            },
            &[NODE_A],
        );

        assert!(matches!(
            plan_bulk_node_operation(movement).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::Move {
                dx: MOVE_DX,
                dy: MOVE_DY,
                ..
            })
        ));
        assert!(matches!(
            plan_bulk_node_operation(set_enabled).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::SetEnabled { enabled: false, .. })
        ));
        assert!(matches!(
            plan_bulk_node_operation(add_transform).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::AddTransform { .. })
        ));
    }

    #[test]
    fn plans_clear_validate_and_export_actions() {
        let clear = request(BulkNodeOperation::ClearTransforms, &[NODE_A]);
        let validate = request(BulkNodeOperation::Validate, &[NODE_A]);
        let export = request(
            BulkNodeOperation::ExportSelected {
                output_path: EXPORT_PATH.to_string(),
            },
            &[NODE_A],
        );

        assert!(matches!(
            plan_bulk_node_operation(clear).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::ClearTransforms { .. })
        ));
        assert!(matches!(
            plan_bulk_node_operation(validate).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::Validate { .. })
        ));
        assert!(matches!(
            plan_bulk_node_operation(export).map(|plan| plan.actions[0].clone()),
            Ok(BulkNodePlanAction::ExportSelected { .. })
        ));
    }

    #[test]
    fn rejects_empty_missing_duplicate_invalid_transform_and_permission_failures() {
        let empty = request(BulkNodeOperation::Delete, &[]);
        let missing = request(BulkNodeOperation::Delete, &[MISSING_NODE]);
        let mut duplicate_id = request(BulkNodeOperation::Duplicate, &[NODE_A, NODE_B]);
        duplicate_id.generated_node_ids = vec![DUP_A.to_string(), DUP_A.to_string()];
        let invalid_transform = request(
            BulkNodeOperation::AddTransform {
                transform_type: String::new(),
            },
            &[NODE_A],
        );
        let mut denied_export = request(
            BulkNodeOperation::ExportSelected {
                output_path: EXPORT_PATH.to_string(),
            },
            &[NODE_A],
        );
        denied_export.export_allowed = false;

        assert_eq!(
            plan_bulk_node_operation(empty),
            Err(BulkNodePlanError::EmptySelection)
        );
        assert_eq!(
            plan_bulk_node_operation(missing),
            Err(BulkNodePlanError::StaleSelection {
                node_id: MISSING_NODE.to_string(),
            })
        );
        assert!(matches!(
            plan_bulk_node_operation(duplicate_id),
            Err(BulkNodePlanError::DuplicateGeneratedId { .. })
        ));
        assert_eq!(
            plan_bulk_node_operation(invalid_transform),
            Err(BulkNodePlanError::InvalidTransform)
        );
        assert_eq!(
            plan_bulk_node_operation(denied_export),
            Err(BulkNodePlanError::PermissionDenied)
        );
    }

    #[test]
    fn all_or_nothing_delete_rejects_dependency_conflict() {
        let delete = request(BulkNodeOperation::Delete, &[NODE_A]);

        assert_eq!(
            plan_bulk_node_operation(delete),
            Err(BulkNodePlanError::DependencyConflict {
                node_id: NODE_A.to_string(),
            })
        );
    }

    #[test]
    fn best_effort_delete_skips_dependency_conflicts() {
        let mut delete = request(BulkNodeOperation::Delete, &[NODE_A, NODE_D]);
        delete.policy = BulkFailurePolicy::BestEffort;

        let plan = plan_bulk_node_operation(delete).expect("best effort plan");

        assert_eq!(
            plan.actions,
            vec![BulkNodePlanAction::Delete {
                node_id: NODE_D.to_string()
            }]
        );
        assert_eq!(plan.skipped_node_ids, vec![NODE_A.to_string()]);
        assert_eq!(plan.diagnostics.len(), 1);
    }
}
