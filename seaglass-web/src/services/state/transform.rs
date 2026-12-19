//! State shell helpers for applying transformations and validation runs.

use seaglass_kernel::pipeline::input::InputSource;

pub(crate) fn apply(
    node_index: usize,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Result<(), crate::commands::CommandError> {
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let node_id = global_radio
        .read()
        .pipeline
        .get(node_index)
        .map(|node| node.id.to_string())
        .ok_or_else(|| {
            crate::commands::CommandError::InvalidState(format!(
                "Node at index {node_index} not found",
            ))
        })?;

    let command = Box::new(crate::commands::ApplyTransformationsCommand::new_at(
        node_index_u64(node_index)?,
        node_id,
        crate::time::command_timestamp(),
        Box::new(seaglass_viewmodel::adapters::execution::RuntimeAdapter),
    ));
    crate::commands::execute_command(command, global_radio, command_history)
}

pub fn apply_validations_for_node(
    node_id: &str,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Result<(), crate::commands::CommandError> {
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let node_index = {
        let pipeline = global_radio.read();
        pipeline
            .pipeline
            .iter()
            .position(|node| node.id == node_id)
            .ok_or_else(|| {
                crate::commands::CommandError::InvalidState(format!("Node {node_id} not found"))
            })?
    };
    let command = crate::commands::ApplyTransformationsCommand::new_at(
        node_index_u64(node_index)?,
        node_id.to_string(),
        crate::time::command_timestamp(),
        Box::new(seaglass_viewmodel::adapters::execution::RuntimeAdapter),
    );
    crate::commands::execute_command(Box::new(command), global_radio, command_history)
}

pub(crate) fn change_input_source(
    node_id: &str,
    node_index: usize,
    new_source_value: &str,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Result<(), crate::commands::CommandError> {
    let _idle_guard = crate::services::app_idle_service::begin_command_application();
    let new_input = {
        let state = global_radio.read();
        crate::services::node_data_service::convert_source_value_to_source_id(
            new_source_value,
            &state,
        )
        .map_err(|error| crate::commands::CommandError::InvalidState(error.to_string()))?
    };

    let command = Box::new(crate::commands::ChangeNodeInputSourceCommand::new_at(
        node_id,
        new_input,
        crate::time::merge_instant(),
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, global_radio, command_history)?;

    apply(node_index, global_radio, command_history)
}

pub(crate) fn change_join_source(
    node_id: &str,
    new_source_value: &str,
    global_radio: &mut dioxus_radio::prelude::Radio<
        seaglass_types::pipeline::Pipeline,
        crate::models::DataChannel,
    >,
    command_history: &mut dioxus_radio::prelude::Radio<
        crate::commands::CommandHistory,
        crate::models::DataChannel,
    >,
) -> Result<(), crate::commands::CommandError> {
    let new_join_source = parse_join_source_value(new_source_value, &global_radio.read())?;
    let command = Box::new(crate::commands::ChangeJoinSourceCommand::new_at(
        node_id,
        new_join_source,
        crate::time::command_timestamp(),
    ));
    crate::commands::execute_command(command, global_radio, command_history)
}

fn parse_join_source_value(
    new_source_value: &str,
    pipeline: &seaglass_types::pipeline::Pipeline,
) -> Result<Option<InputSource>, crate::commands::CommandError> {
    if new_source_value.is_empty() {
        return Ok(None);
    }

    crate::services::node_data_service::convert_source_value_to_source_id(
        new_source_value,
        pipeline,
    )
    .map(Some)
    .map_err(|error| crate::commands::CommandError::InvalidState(error.to_string()))
}

fn node_index_u64(node_index: usize) -> Result<u64, crate::commands::CommandError> {
    let widened = u128::try_from(node_index).map_err(|_| {
        crate::commands::CommandError::InvalidState(format!(
            "Node index {node_index} does not fit in u128",
        ))
    })?;

    node_index_u64_from_u128(widened)
}

fn node_index_u64_from_u128(node_index: u128) -> Result<u64, crate::commands::CommandError> {
    u64::try_from(node_index).map_err(|_| {
        crate::commands::CommandError::InvalidState(format!(
            "Node index {node_index} does not fit in u64",
        ))
    })
}

#[cfg(test)]
mod tests {
    use seaglass_kernel::pipeline::input::InputSource;
    use seaglass_types::pipeline::{Node, Pipeline};

    const FIRST_INDEX: u128 = 1;
    const OVERSIZED_INDEX: u128 = u64::MAX as u128 + 1;
    const SOURCE_NODE_ID: &str = "node_source";
    const TARGET_NODE_ID: &str = "node_target";
    const STABLE_SOURCE_VALUE: &str = "node:node_source:matched";
    const MALFORMED_SOURCE_VALUE: &str = "node::matched";

    fn pipeline_with_source_and_target() -> Pipeline {
        Pipeline::with_nodes(vec![
            Node::new(SOURCE_NODE_ID.try_into().expect("valid fixture ID"), "Source"),
            Node::new(TARGET_NODE_ID.try_into().expect("valid fixture ID"), "Target"),
        ])
    }

    #[test]
    fn node_index_u64_accepts_small_index() {
        let actual = super::node_index_u64_from_u128(FIRST_INDEX).expect("small index should fit");

        assert_eq!(actual, u64::try_from(FIRST_INDEX).expect("constant fits"));
    }

    #[test]
    fn node_index_error_message_mentions_source_index() {
        let error = super::node_index_u64_from_u128(OVERSIZED_INDEX)
            .expect_err("oversized index should fail");
        let message = error.to_string();

        assert!(message.contains("Node index"));
    }

    #[test]
    fn parse_join_source_value_accepts_empty_selection_as_clear() {
        let source = super::parse_join_source_value("", &pipeline_with_source_and_target())
            .expect("empty selection should clear join source");

        assert_eq!(source, None);
    }

    #[test]
    fn parse_join_source_value_accepts_stable_node_value() {
        let source =
            super::parse_join_source_value(STABLE_SOURCE_VALUE, &pipeline_with_source_and_target())
                .expect("stable node value should parse");

        assert_eq!(source, Some(InputSource::Node(SOURCE_NODE_ID.try_into().expect("valid fixture ID"))));
    }

    #[test]
    fn parse_join_source_value_rejects_malformed_stable_value() {
        let error = super::parse_join_source_value(
            MALFORMED_SOURCE_VALUE,
            &pipeline_with_source_and_target(),
        )
        .expect_err("malformed stable value should fail closed");

        assert!(error.to_string().contains("missing a node id"));
    }
}
