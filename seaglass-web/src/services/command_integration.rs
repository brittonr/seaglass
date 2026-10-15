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

// r[impl testing.architecture-dependency-enforcement-completion.scenario.selected-budgets]
fn join_input_source(from_node_id: String, unmatched: bool) -> InputSource {
    if unmatched {
        return InputSource::NodeUnmatched(from_node_id);
    }
    InputSource::Node(from_node_id)
}

fn join_connection_command_at(
    from_node_id: String,
    to_node_id: &str,
    unmatched: bool,
    timestamp: chrono::DateTime<chrono::Utc>,
) -> ChangeJoinSourceCommand {
    let source = join_input_source(from_node_id, unmatched);
    ChangeJoinSourceCommand::new_at(to_node_id, Some(source), timestamp)
}

pub fn create_join_connection_with_command(
    from_node_id: String,
    to_node_id: String,
    unmatched: bool,
    pipeline_radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), ServiceError> {
    let command = Box::new(join_connection_command_at(
        from_node_id,
        &to_node_id,
        unmatched,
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

#[cfg(test)]
mod join_command_tests {
    use super::*;
    use crate::commands::Command;

    const SOURCE_NODE_ID: &str = "node_source";
    const TARGET_NODE_ID: &str = "node_target";
    const EMPTY_NODE_ID: &str = "";
    const FIXED_TIMESTAMP: &str = "2024-01-02T03:04:05Z";

    fn fixed_timestamp() -> chrono::DateTime<chrono::Utc> {
        FIXED_TIMESTAMP
            .parse()
            .expect("fixed command timestamp should be valid")
    }

    #[test]
    fn matched_join_dispatch_builds_change_join_source_command() {
        let source = join_input_source(SOURCE_NODE_ID.to_string(), false);
        let command = join_connection_command_at(
            SOURCE_NODE_ID.to_string(),
            TARGET_NODE_ID,
            false,
            fixed_timestamp(),
        );

        assert_eq!(source, InputSource::Node(SOURCE_NODE_ID.to_string()));
        assert!(source.is_valid_node_ref());
        assert_eq!(command.affected_node_id(), Some(TARGET_NODE_ID.to_string()));
        assert!(command.description().contains(SOURCE_NODE_ID));
        assert_eq!(command.timestamp(), fixed_timestamp());
    }

    #[test]
    fn unmatched_join_dispatch_preserves_unmatched_source_role() {
        let source = join_input_source(SOURCE_NODE_ID.to_string(), true);
        let command = join_connection_command_at(
            SOURCE_NODE_ID.to_string(),
            TARGET_NODE_ID,
            true,
            fixed_timestamp(),
        );

        assert_eq!(
            source,
            InputSource::NodeUnmatched(SOURCE_NODE_ID.to_string())
        );
        assert!(source.is_unmatched());
        assert!(command.description().contains("unmatched"));
        assert!(command.description().contains(SOURCE_NODE_ID));
    }

    #[test]
    fn malformed_join_source_remains_an_invalid_owner_fact() {
        let source = join_input_source(EMPTY_NODE_ID.to_string(), false);

        assert_eq!(source, InputSource::Node(String::new()));
        assert!(!source.is_valid_node_ref());
    }
}
