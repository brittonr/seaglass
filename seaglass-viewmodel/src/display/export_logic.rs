//! Functional core for export selection and filename generation.

use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_dataframe_model::tabular_export::dataframe_to_tsv;
use seaglass_types::pipeline::Pipeline;
use std::collections::BTreeSet;
use thiserror::Error;

/// Errors from export selection and compatibility delegation.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum ExportDataError {
    #[error("No node selected")]
    NoNodeSelected,

    #[error("Node not found: {0}")]
    NodeNotFound(String),

    #[error("No data to export in selected node")]
    NoDataToExport,

    #[error("Invalid export node fact: {0}")]
    InvalidNodeFact(String),

    #[error("Dataframe export adapter failed: {0}")]
    DataframeAdapter(String),
}

/// Backend-neutral facts for one export candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeExportFact<'a> {
    pub node_id: &'a str,
    pub node_name: &'a str,
    pub has_data: bool,
}

/// Backend-neutral selected-node export request.
#[derive(Debug, Clone, Copy)]
pub struct SelectedNodeExportRequest<'a> {
    pub selected_node_id: Option<&'a str>,
    pub nodes: &'a [NodeExportFact<'a>],
}

/// Backend-neutral export plan for shell composition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeExportPlan {
    pub node_id: String,
    pub node_name: String,
}

/// Plan selected-node export from explicit node and data-availability facts.
pub fn plan_selected_node_export(
    request: SelectedNodeExportRequest<'_>,
) -> Result<NodeExportPlan, ExportDataError> {
    let selected_node_id = request
        .selected_node_id
        .ok_or(ExportDataError::NoNodeSelected)?;
    if selected_node_id.trim().is_empty() {
        return Err(ExportDataError::InvalidNodeFact(
            "selected node id is empty".to_string(),
        ));
    }

    let mut node_ids = BTreeSet::new();
    for node in request.nodes {
        if node.node_id.trim().is_empty() {
            return Err(ExportDataError::InvalidNodeFact(
                "candidate node id is empty".to_string(),
            ));
        }
        if node.node_name.trim().is_empty() {
            return Err(ExportDataError::InvalidNodeFact(format!(
                "candidate node '{}' has an empty name",
                node.node_id
            )));
        }
        if !node_ids.insert(node.node_id) {
            return Err(ExportDataError::InvalidNodeFact(format!(
                "duplicate candidate node id: {}",
                node.node_id
            )));
        }
    }

    let node = request
        .nodes
        .iter()
        .find(|node| node.node_id == selected_node_id)
        .ok_or_else(|| ExportDataError::NodeNotFound(selected_node_id.to_string()))?;
    if !node.has_data {
        return Err(ExportDataError::NoDataToExport);
    }

    Ok(NodeExportPlan {
        node_id: node.node_id.to_string(),
        node_name: node.node_name.to_string(),
    })
}

/// Compatibility data returned through the historical viewmodel path.
///
/// New shell callers should compose [`plan_selected_node_export`] with their
/// dataframe owner directly.
pub struct NodeExportData<'a> {
    pub node_id: &'a str,
    pub node_name: &'a str,
    pub dataframe: &'a SharedDataFrame,
}

/// Compatibility wrapper for selected pipeline export data.
///
/// The wrapper delegates selection to the backend-neutral planner and does not
/// process the dataframe.
pub fn extract_selected_node_data(
    pipeline: &Pipeline,
) -> Result<NodeExportData<'_>, ExportDataError> {
    let node_facts: Vec<NodeExportFact<'_>> = pipeline
        .pipeline
        .iter()
        .map(|node| NodeExportFact {
            node_id: &node.id,
            node_name: &node.name,
            has_data: node.output_df.is_some(),
        })
        .collect();
    let plan = plan_selected_node_export(SelectedNodeExportRequest {
        selected_node_id: pipeline.selected_node_id.as_deref(),
        nodes: &node_facts,
    })?;
    let node = pipeline
        .pipeline
        .iter()
        .find(|node| node.id == plan.node_id)
        .ok_or_else(|| ExportDataError::NodeNotFound(plan.node_id.clone()))?;
    let dataframe = node
        .output_df
        .as_ref()
        .ok_or(ExportDataError::NoDataToExport)?;

    Ok(NodeExportData {
        node_id: &node.id,
        node_name: &node.name,
        dataframe,
    })
}

/// Request for generating an export filename.
#[derive(Debug, Clone, Copy)]
pub struct ExportFilenameRequest<'a> {
    pub node_name: &'a str,
    pub extension: &'a str,
}

/// Generate an export filename from a node name and extension.
pub fn export_filename(request: ExportFilenameRequest<'_>) -> String {
    debug_assert!(!request.node_name.trim().is_empty());
    debug_assert!(!request.extension.trim().is_empty());

    let sanitized = request.node_name.replace(' ', "_").to_lowercase();
    format!("{sanitized}_export.{}", request.extension)
}

/// Resolve an explicit node id or fall back to the currently selected node id.
pub fn resolve_selected_node_id(
    explicit_node_id: Option<String>,
    current_node_id: Option<String>,
) -> Result<String, ExportDataError> {
    explicit_node_id
        .or(current_node_id)
        .ok_or(ExportDataError::NoNodeSelected)
}

/// Compatibility wrapper for selected-node TSV conversion.
///
/// New shell callers should use `seaglass_dataframe_model::tabular_export`
/// directly after applying the backend-neutral export plan.
pub fn selected_node_data_as_tsv(pipeline: &Pipeline) -> Result<String, ExportDataError> {
    let node_data = extract_selected_node_data(pipeline)?;
    dataframe_to_tsv(node_data.dataframe)
        .map_err(|error| ExportDataError::DataframeAdapter(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_dataframe_model::shared_df::empty_shared_dataframe;
    use seaglass_types::pipeline::{Node, Pipeline};

    const CREATED_AT: &str = "2026-08-14T00:00:00Z";
    const CURRENT_NODE_ID: &str = "current-node";
    const EXPLICIT_NODE_ID: &str = "explicit-node";
    const NODE_NAME: &str = "Sales Data";
    const UNKNOWN_NODE_ID: &str = "unknown-node";

    fn valid_facts(has_data: bool) -> Vec<NodeExportFact<'static>> {
        vec![NodeExportFact {
            node_id: CURRENT_NODE_ID,
            node_name: NODE_NAME,
            has_data,
        }]
    }

    #[test]
    fn plan_selected_node_export_accepts_valid_facts() {
        let facts = valid_facts(true);

        let plan = plan_selected_node_export(SelectedNodeExportRequest {
            selected_node_id: Some(CURRENT_NODE_ID),
            nodes: &facts,
        })
        .expect("valid export facts should plan");

        assert_eq!(plan.node_id, CURRENT_NODE_ID);
        assert_eq!(plan.node_name, NODE_NAME);
    }

    #[test]
    fn plan_selected_node_export_rejects_missing_selection() {
        let facts = valid_facts(true);

        let error = plan_selected_node_export(SelectedNodeExportRequest {
            selected_node_id: None,
            nodes: &facts,
        })
        .expect_err("missing selection should fail");

        assert_eq!(error, ExportDataError::NoNodeSelected);
    }

    #[test]
    fn plan_selected_node_export_rejects_stale_selection() {
        let facts = valid_facts(true);

        let error = plan_selected_node_export(SelectedNodeExportRequest {
            selected_node_id: Some(UNKNOWN_NODE_ID),
            nodes: &facts,
        })
        .expect_err("stale selection should fail");

        assert_eq!(
            error,
            ExportDataError::NodeNotFound(UNKNOWN_NODE_ID.to_string())
        );
    }

    #[test]
    fn plan_selected_node_export_rejects_missing_data_fact() {
        let facts = valid_facts(false);

        let error = plan_selected_node_export(SelectedNodeExportRequest {
            selected_node_id: Some(CURRENT_NODE_ID),
            nodes: &facts,
        })
        .expect_err("missing data should fail");

        assert_eq!(error, ExportDataError::NoDataToExport);
    }

    #[test]
    fn plan_selected_node_export_rejects_duplicate_node_facts() {
        let facts = vec![valid_facts(true)[0], valid_facts(true)[0]];

        let error = plan_selected_node_export(SelectedNodeExportRequest {
            selected_node_id: Some(CURRENT_NODE_ID),
            nodes: &facts,
        })
        .expect_err("duplicate node facts should fail");

        assert!(matches!(error, ExportDataError::InvalidNodeFact(_)));
    }

    #[test]
    fn compatibility_extract_uses_owner_wrapped_dataframe() {
        let mut pipeline = Pipeline::create_pipeline(CREATED_AT.to_string());
        let mut node = Node::new(
            (CURRENT_NODE_ID).try_into().expect("valid fixture ID"),
            NODE_NAME,
        );
        node.output_df = Some(empty_shared_dataframe());
        pipeline.pipeline.push(node);
        pipeline.selected_node_id = Some(CURRENT_NODE_ID.to_string());

        let selected = extract_selected_node_data(&pipeline)
            .expect("selected node with owner-wrapped data should resolve");

        assert_eq!(selected.node_id, CURRENT_NODE_ID);
        assert_eq!(selected.node_name, NODE_NAME);
        assert_eq!(selected.dataframe.height(), 0);
    }

    #[test]
    fn export_filename_preserves_accepted_shape() {
        let filename = export_filename(ExportFilenameRequest {
            node_name: NODE_NAME,
            extension: "tsv",
        });

        assert_eq!(filename, "sales_data_export.tsv");
    }

    #[test]
    fn resolve_selected_node_id_prefers_explicit_node() {
        let resolved = resolve_selected_node_id(
            Some(EXPLICIT_NODE_ID.to_string()),
            Some(CURRENT_NODE_ID.to_string()),
        )
        .expect("explicit node id should resolve");

        assert_eq!(resolved, EXPLICIT_NODE_ID);
    }

    #[test]
    fn resolve_selected_node_id_falls_back_to_current_selection() {
        let resolved = resolve_selected_node_id(None, Some(CURRENT_NODE_ID.to_string()))
            .expect("current node id should resolve");

        assert_eq!(resolved, CURRENT_NODE_ID);
    }

    #[test]
    fn resolve_selected_node_id_rejects_missing_selection() {
        let error = resolve_selected_node_id(None, None)
            .expect_err("missing explicit and current node ids should fail");

        assert_eq!(error, ExportDataError::NoNodeSelected);
    }
}
