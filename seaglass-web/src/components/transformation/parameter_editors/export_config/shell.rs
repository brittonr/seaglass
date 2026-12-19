//! Export-config persistence shell.

use dioxus_radio::prelude::Radio;

pub(super) type PipelineRadio =
    Radio<seaglass_types::pipeline::Pipeline, crate::models::DataChannel>;
pub(super) type HistoryRadio = Radio<crate::commands::CommandHistory, crate::models::DataChannel>;

pub(super) struct SaveArgs {
    pub(super) node_index: usize,
    pub(super) transformation_index: usize,
    pub(super) plan: super::model::ExportConfigSavePlan,
}

pub(super) fn save(
    node_radio: PipelineRadio,
    command_history_radio: HistoryRadio,
    params: SaveArgs,
) {
    debug_assert!(params.plan.output_path.len() <= params.plan.output_path.capacity());
    debug_assert_ne!(params.plan.format.len(), 0);

    let Some(node_index) = node_index(params.node_index) else {
        tracing::error!(
            "export config node index {} does not fit in u64",
            params.node_index
        );
        return;
    };
    let node_id =
        seaglass_viewmodel::display::pipeline_queries::get_node_id(&node_radio.read(), node_index);
    if let Err(error) = crate::services::state::apply_command(
        &mut command_history_radio.clone(),
        &mut node_radio.clone(),
        crate::services::state::Change {
            description: params.plan.command_description.clone(),
            action_type:
                seaglass_viewmodel::display::domain_types::HistoryActionType::TransformationModified,
            affected_node_id: node_id,
            change_fn: move |pipeline: &mut seaglass_types::pipeline::Pipeline| {
                apply_params(pipeline, &params);
            },
        },
    ) {
        tracing::error!("Failed to update export config: {error}");
    }
}

fn node_index(index: usize) -> Option<u64> {
    u64::try_from(index).ok()
}

fn apply_params(pipeline: &mut seaglass_types::pipeline::Pipeline, params: &SaveArgs) {
    let Some(node_index) = node_index(params.node_index) else {
        return;
    };
    if let Some(node) = pipeline.get_node_mut(node_index) {
        if let Some(transform) = node.transformations.get_mut(params.transformation_index) {
            let transformation_params = transform
                .params
                .get_or_insert_with(std::collections::HashMap::<String, String>::new);
            transformation_params.insert(
                super::model::PARAM_OUTPUT_PATH.to_string(),
                params.plan.output_path.clone(),
            );
            transformation_params.insert(
                super::model::PARAM_FORMAT.to_string(),
                params.plan.format.clone(),
            );
            transformation_params.insert(
                super::model::PARAM_OVERWRITE.to_string(),
                params.plan.is_overwrite.to_string(),
            );
            transformation_params.insert(
                super::model::PARAM_CSV_DELIMITER.to_string(),
                params.plan.csv_delimiter.clone(),
            );
            transform.description = params.plan.transformation_description.clone();
        }
        node.dirty = true;
    }
}
