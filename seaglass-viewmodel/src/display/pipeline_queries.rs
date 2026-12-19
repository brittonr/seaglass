//! Pure pipeline query helpers.
//!
//! Functional core: read-only queries against Pipeline state.
//! No framework dependencies — takes `&Pipeline`, returns plain data.

use crate::numeric_casts::usize_to_u64;
use seaglass_types::pipeline::Pipeline;

/// Get node ID for a node index.
/// Pure function: takes pipeline and index, returns node ID if the index is valid.
pub fn get_node_id(pipeline: &Pipeline, node_n: u64) -> Option<String> {
    pipeline.get_node(node_n).map(|n| n.id.to_string())
}

/// Get validation reports for all nodes that have them.
///
/// Returns `(node_id, report)` pairs.
pub fn get_validation_reports(
    pipeline: &Pipeline,
) -> Vec<(String, seaglass_types::pipeline::ValidationReport)> {
    pipeline
        .pipeline
        .iter()
        .filter_map(|node| {
            node.validation_report
                .as_ref()
                .map(|report| (node.id.to_string(), report.clone()))
        })
        .collect()
}

/// Get available column names from the selected node's output DataFrame.
///
/// Returns an empty vec if no node is selected or the node has no output.
pub fn get_available_columns(pipeline: &Pipeline) -> Vec<String> {
    if let Some(node_id) = &pipeline.selected_node_id {
        if let Some(node) = pipeline.pipeline.iter().find(|n| &n.id == node_id) {
            if let Some(dataframe) = &node.output_df {
                return dataframe
                    .get_column_names()
                    .into_iter()
                    .map(|s| s.to_string())
                    .collect();
            }
        }
    }
    vec![]
}

/// Check if the pipeline has any nodes.
pub fn has_nodes(pipeline: &Pipeline) -> bool {
    !pipeline.pipeline.is_empty()
}

/// Get the number of nodes in the pipeline.
pub fn get_nodes_count(pipeline: &Pipeline) -> u64 {
    usize_to_u64(pipeline.pipeline.len(), "pipeline node count")
}

/// Get the selected node ID, if any.
pub fn get_selected_node_id(pipeline: &Pipeline) -> Option<String> {
    pipeline.selected_node_id.clone()
}
