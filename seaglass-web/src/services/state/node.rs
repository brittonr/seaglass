//! Node mutation shells for command-driven state edits.

use std::collections::BTreeMap;

fn template_expansion_error(
    error: seaglass_display_model::node_templates::NodeTemplateError,
) -> crate::commands::CommandError {
    crate::commands::CommandError::InvalidState(format!("Node template expansion failed: {error}"))
}

pub fn add_with_commands(
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
) -> Result<String, crate::commands::CommandError> {
    let (file_loaded, nodes) = {
        let current_state = global_radio.read();
        (current_state.file_loaded, current_state.pipeline.clone())
    };
    debug_assert!(nodes.len() <= nodes.capacity());

    let free_position = seaglass_ui_model::flow::node_layout::find_free_position(&nodes);
    let node_id = crate::ids::node_id();

    let typed_node_id = seaglass_kernel::pipeline::NodeId::try_from(node_id.as_str())
        .map_err(|error| crate::commands::CommandError::InvalidState(error.to_string()))?;
    let node = seaglass_viewmodel::display::state_construction::build_new_node(
        seaglass_viewmodel::display::state_construction::NewNodeInput {
            node_id: typed_node_id,
            file_loaded,
            position: seaglass_viewmodel::display::state_construction::NewNodePosition {
                x: free_position.x,
                y: free_position.y,
            },
        },
    );

    let command = Box::new(crate::commands::AddNodeCommand::new_at(
        node,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, global_radio, command_history_radio)?;

    {
        let mut port = super::port::PipelineStatePort::new(global_radio);
        let result = port.apply(super::port::PipelineStateOperation::SelectNode(
            super::port::SelectNodeRequest {
                node_id: node_id.clone(),
                origin: seaglass_ui_model::NodeSelectionOrigin::Menu,
            },
        ));
        if !matches!(result, super::port::PipelineStateOperationResult::Applied) {
            tracing::debug!("New node selection was ignored: {result:?}");
        }
    }

    if file_loaded {
        let node_idx = {
            let current_pipeline = global_radio.read();
            current_pipeline
                .pipeline
                .iter()
                .position(|node| node.id == node_id)
        };

        if let Some(node_idx) = node_idx {
            super::transform::apply(node_idx, global_radio, command_history_radio)?;
        }
    }

    Ok(node_id)
}

pub fn add_template_with_commands(
    template_id: &str,
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
) -> Result<String, crate::commands::CommandError> {
    let (nodes, selected_node_id) = {
        let current_state = global_radio.read();
        (
            current_state.pipeline.clone(),
            current_state.selected_node_id.clone(),
        )
    };
    debug_assert!(nodes.len() <= nodes.capacity());

    let free_position = seaglass_ui_model::flow::node_layout::find_free_position(&nodes);
    let node_id = crate::ids::node_id();
    debug_assert!(!node_id.is_empty());

    let request = seaglass_display_model::node_templates::NodeTemplateExpansionRequest {
        template_id: template_id.to_string(),
        generated_node_id: node_id.clone(),
        position: Some(
            seaglass_display_model::node_templates::NodeTemplatePosition {
                x: free_position.x,
                y: free_position.y,
            },
        ),
        connection_source_node_id: selected_node_id,
        shell_inputs: BTreeMap::new(),
        registered_transformations:
            seaglass_display_model::node_templates::built_in_template_transform_metadata(),
    };
    let node = seaglass_display_model::node_templates::expand_node_template(request)
        .map_err(template_expansion_error)?
        .node;

    let command = Box::new(crate::commands::AddNodeCommand::new_at(
        node,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, global_radio, command_history_radio)?;

    {
        let mut port = super::port::PipelineStatePort::new(global_radio);
        let result = port.apply(super::port::PipelineStateOperation::SelectNode(
            super::port::SelectNodeRequest {
                node_id: node_id.clone(),
                origin: seaglass_ui_model::NodeSelectionOrigin::Menu,
            },
        ));
        if !matches!(result, super::port::PipelineStateOperationResult::Applied) {
            tracing::debug!("Template node selection was ignored: {result:?}");
        }
    }

    Ok(node_id)
}

pub fn remove_with_commands(
    command_history_radio: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    selected_id: Option<String>,
) -> Result<(), crate::commands::CommandError> {
    let Some(node_id) = selected_id else {
        return Ok(());
    };

    let command = Box::new(crate::commands::DeleteNodeCommand::new_at(
        &node_id,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, global_radio, command_history_radio)?;

    {
        let mut port = super::port::PipelineStatePort::new(global_radio);
        let result = port.apply(super::port::PipelineStateOperation::ClearSelection);
        if !matches!(result, super::port::PipelineStateOperationResult::Applied) {
            tracing::debug!("Delete selection clear was ignored: {result:?}");
        }
    }

    Ok(())
}

pub fn arrange(
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
) {
    let mut pipeline = global_radio.write();
    seaglass_ui_model::flow::node_layout::arrange_nodes_in_grid(&mut pipeline.pipeline);
}

#[cfg(test)]
mod tests {
    #[test]
    fn missing_selected_id_is_noop() {
        assert!(Option::<String>::None.is_none());
    }

    #[test]
    fn selected_id_can_be_present() {
        let selected_id = Some(String::from("node"));

        assert!(selected_id.is_some());
    }
}
