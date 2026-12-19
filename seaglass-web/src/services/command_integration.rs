//! Integration layer between existing operations and the command system

use crate::commands::{execute_command, node_commands::*, CommandHistory};
use crate::models::DataChannel;
use dioxus_radio::prelude::*;
use seaglass_kernel::pipeline::input::InputSource;
use seaglass_types::common_errors::ServiceError;
use seaglass_types::pipeline::Pipeline;

/// Create a connection using the command system
pub fn create_connection_with_command(
    from_node_id: String,
    to_node_id: String,
    pipeline_radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), ServiceError> {
    let command = Box::new(CreateConnectionCommand::new_at(
        &from_node_id,
        &to_node_id,
        crate::time::command_timestamp(),
    ));
    execute_command(command, pipeline_radio, history_radio)
        .map_err(|e| ServiceError::StateManagement(e.to_string()))
}

pub fn create_join_connection_with_command(
    from_node_id: String,
    to_node_id: String,
    unmatched: bool,
    pipeline_radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), ServiceError> {
    let from_node_id = seaglass_kernel::pipeline::NodeId::try_from(from_node_id)
        .map_err(|error| ServiceError::StateManagement(error.to_string()))?;
    let source = if unmatched {
        InputSource::NodeUnmatched(from_node_id)
    } else {
        InputSource::Node(from_node_id)
    };
    let command = Box::new(ChangeJoinSourceCommand::new_at(
        &to_node_id,
        Some(source),
        crate::time::command_timestamp(),
    ));
    execute_command(command, pipeline_radio, history_radio)
        .map_err(|error| ServiceError::StateManagement(error.to_string()))
}

pub fn create_unmatched_connection_with_command(
    from_node_id: String,
    to_node_id: String,
    pipeline_radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), ServiceError> {
    let command = Box::new(CreateConnectionCommand::new_unmatched_at(
        &from_node_id,
        &to_node_id,
        crate::time::command_timestamp(),
    ));
    execute_command(command, pipeline_radio, history_radio)
        .map_err(|e| ServiceError::StateManagement(e.to_string()))
}

