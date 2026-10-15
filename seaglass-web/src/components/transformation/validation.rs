//! Validation logic for transformation components.
//!
//! This module contains imperative shell functions that orchestrate pure validation
//! logic and handle state changes. The pure validation functions have been moved
//! to seaglass-viewmodel for better separation of concerns.

type CommandResult = std::result::Result<(), crate::commands::CommandError>;
type Values = std::collections::HashMap<String, String>;
type PipelineRadio =
    dioxus_radio::prelude::Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
type HistoryRadio =
    dioxus_radio::prelude::Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

// Re-export pure functions for backward compatibility.
pub use seaglass_viewmodel::display::pipeline_queries::get_node_id;
pub use seaglass_viewmodel::display::transformation_validation::{
    build_filter_description, validate_where_clause,
};

pub(crate) struct WhereClauseSaveArgs<'a> {
    pub where_clause: String,
    pub node: usize,
    pub transformation: usize,
    pub node_radio: &'a PipelineRadio,
    pub command_history_radio: &'a HistoryRadio,
}

pub(crate) struct ParameterSaveArgs<'a> {
    pub new_params: Values,
    pub node: usize,
    pub transformation: usize,
    pub node_radio: &'a PipelineRadio,
    pub command_history_radio: &'a HistoryRadio,
}

fn node_index(n: usize) -> Result<u64, crate::commands::CommandError> {
    u64::try_from(n).map_err(|_| {
        crate::commands::CommandError::InvalidState(format!("node index {n} does not fit in u64"))
    })
}

fn trimmed_clause(where_clause: &str) -> String {
    where_clause.trim().to_string()
}

fn clause_payload(where_clause: String) -> Option<String> {
    if where_clause.is_empty() {
        None
    } else {
        Some(where_clause)
    }
}

fn params_payload(new_params: &Values) -> Option<Values> {
    if new_params.is_empty() {
        None
    } else {
        Some(new_params.clone())
    }
}

/// Validate and save WHERE clause changes for filter transformations.
pub(crate) fn validate_where_clause_and_save(args: WhereClauseSaveArgs<'_>) -> CommandResult {
    debug_assert!(args.where_clause.len() <= args.where_clause.capacity());
    debug_assert!(args.node <= args.node.saturating_add(1));

    let trimmed = trimmed_clause(&args.where_clause);
    if let Err(error) = validate_where_clause(&trimmed) {
        tracing::debug!("Saving in-progress WHERE clause with validation error: {error}");
    }

    let public_node_index = node_index(args.node)?;
    let pipeline_state = args.node_radio.read();
    let node_id = get_node_id(&pipeline_state, public_node_index);
    drop(pipeline_state);

    let description = build_filter_description(&trimmed);
    let payload = clause_payload(trimmed);
    crate::services::state::apply_command(
        &mut args.command_history_radio.clone(),
        &mut args.node_radio.clone(),
        crate::services::state::Change {
            description: format!(
                "Update WHERE clause for transformation {}",
                args.transformation
            ),
            action_type:
                seaglass_viewmodel::display::domain_types::HistoryActionType::TransformationModified,
            affected_node_id: node_id,
            change_fn: move |pipeline: &mut seaglass_types::pipeline::Pipeline| {
                if let Some(node) = pipeline.get_node_mut(public_node_index) {
                    if let Some(transform) = node.transformations.get_mut(args.transformation) {
                        transform.where_clause = payload.clone();
                        transform.description = description;
                    }
                    node.dirty = true;
                }
            },
        },
    )
}

/// Update parameters and save changes.
pub(crate) fn save_params(args: ParameterSaveArgs<'_>) -> CommandResult {
    debug_assert!(args.new_params.len() <= args.new_params.capacity());
    debug_assert!(args.node <= args.node.saturating_add(1));

    let public_node_index = node_index(args.node)?;
    let pipeline_state = args.node_radio.read();
    let node_id = get_node_id(&pipeline_state, public_node_index);
    drop(pipeline_state);

    let payload = params_payload(&args.new_params);
    crate::services::state::apply_command(
        &mut args.command_history_radio.clone(),
        &mut args.node_radio.clone(),
        crate::services::state::Change {
            description: format!(
                "Update parameters for transformation {}",
                args.transformation
            ),
            action_type:
                seaglass_viewmodel::display::domain_types::HistoryActionType::TransformationModified,
            affected_node_id: node_id,
            change_fn: move |pipeline: &mut seaglass_types::pipeline::Pipeline| {
                if let Some(node) = pipeline.get_node_mut(public_node_index) {
                    if let Some(transform) = node.transformations.get_mut(args.transformation) {
                        transform.params = payload.clone();
                        let actual_description =
                            seaglass_viewmodel::display::transformation_validation::build_param_description(
                                transform.type_name.as_str(),
                                &args.new_params,
                            );
                        if let Some(description) = actual_description {
                            transform.description = description;
                        }
                    }
                    node.dirty = true;
                }
            },
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW_WHERE_CLAUSE: &str = "  amount > 0  ";
    const TRIMMED_WHERE_CLAUSE: &str = "amount > 0";
    const PARAM_NAME: &str = "limit";
    const PARAM_VALUE: &str = "10";

    #[test]
    fn clause_payload_keeps_non_empty_clause() {
        let trimmed = trimmed_clause(RAW_WHERE_CLAUSE);

        assert_eq!(trimmed, TRIMMED_WHERE_CLAUSE);
        assert_eq!(
            clause_payload(trimmed),
            Some(TRIMMED_WHERE_CLAUSE.to_string())
        );
    }

    #[test]
    fn clause_payload_rejects_empty_clause() {
        assert_eq!(clause_payload(trimmed_clause("   ")), None);
    }

    #[test]
    fn params_payload_keeps_non_empty_params() {
        let mut params = Values::new();
        params.insert(PARAM_NAME.to_string(), PARAM_VALUE.to_string());

        assert_eq!(params_payload(&params), Some(params));
    }

    #[test]
    fn params_payload_rejects_empty_params() {
        assert_eq!(params_payload(&Values::new()), None);
    }
}
