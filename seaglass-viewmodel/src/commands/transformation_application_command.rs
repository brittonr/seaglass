//! Command for applying transformations to a node
//!
//! Imperative shell: applies transformations and mutates pipeline state.

use super::{Command, CommandError, CommandResult};
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};

use seaglass_ui_model::history::HistoryActionType;
use std::fmt::Debug;

/// Command to apply transformations to a node
#[derive(Debug)]
pub struct ApplyTransformationsCommand {
    node_index: u64,
    node_id: String,
    timestamp: DateTime<Utc>,
    port: Box<dyn seaglass_command_model::execution::Port>,
}

impl ApplyTransformationsCommand {
    pub fn new_at(
        node_index: u64,
        node_id: String,
        timestamp: DateTime<Utc>,
        port: Box<dyn seaglass_command_model::execution::Port>,
    ) -> Self {
        Self {
            node_index,
            node_id,
            timestamp,
            port,
        }
    }
}

impl Command for ApplyTransformationsCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let request = seaglass_command_model::execution::prepare_node(
            state.read(),
            self.node_index,
            &self.node_id,
            self.timestamp,
        )
        .map_err(|error| CommandError::InvalidState(error.to_string()))?;
        self.port
            .initialize()
            .map_err(|error| CommandError::ExecutionFailed(error.to_string()))?;
        self.port
            .execute_node(state, &request)
            .map(|_| ())
            .map_err(|error| CommandError::ExecutionFailed(error.to_string()))
    }

    fn description(&self) -> String {
        format!("Apply transformations to node {}", self.node_id)
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::NodeModified
    }

    fn affected_node_id(&self) -> Option<String> {
        Some(self.node_id.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::state_access::DirectStateAccess;
    use seaglass_types::pipeline::{Node, Pipeline};

    const FIXED_TIMESTAMP: &str = "2026-01-01T00:00:00Z";
    const NODE_ALPHA: &str = "node_alpha";
    const NODE_BRAVO: &str = "node_bravo";
    const NODE_CHARLIE: &str = "node_charlie";
    const CAPTURED_INDEX_ZERO: u64 = 0;
    const OUT_OF_BOUNDS_INDEX: u64 = 9;

    #[derive(Debug)]
    struct FakePort {
        calls: Arc<Mutex<Vec<&'static str>>>,
        should_fail: bool,
    }

    impl seaglass_command_model::execution::Port for FakePort {
        fn initialize(&mut self) -> Result<(), seaglass_command_model::execution::Error> {
            self.calls.lock().expect("call log lock").push("initialize");
            Ok(())
        }

        fn execute_node(
            &mut self,
            _state: &mut dyn StateAccess,
            request: &seaglass_command_model::execution::NodeRequest,
        ) -> Result<
            seaglass_command_model::execution::NodeResult,
            seaglass_command_model::execution::Error,
        > {
            self.calls.lock().expect("call log lock").push("execute");
            if self.should_fail {
                return Err(seaglass_command_model::execution::Error::Node {
                    node_id: request.node_id.clone(),
                    reason: "rejected".to_string(),
                });
            }
            Ok(seaglass_command_model::execution::NodeResult {
                node_id: request.node_id.clone(),
                output_changed: false,
            })
        }
    }

    fn command(
        node_index: u64,
        node_id: &str,
        calls: Arc<Mutex<Vec<&'static str>>>,
        should_fail: bool,
    ) -> ApplyTransformationsCommand {
        ApplyTransformationsCommand::new_at(
            node_index,
            node_id.to_string(),
            fixed_timestamp(),
            Box::new(FakePort { calls, should_fail }),
        )
    }

    #[test]
    fn stale_index_is_rejected_without_port_calls() {
        let pipeline = Pipeline::with_nodes(vec![node(NODE_ALPHA), node(NODE_BRAVO)]);
        let mut state = DirectStateAccess::new(pipeline.clone());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut command = command(CAPTURED_INDEX_ZERO, NODE_BRAVO, calls.clone(), false);

        let error = command
            .execute(&mut state)
            .expect_err("stale captured index should fail closed");

        assert!(error.to_string().contains("Node ID mismatch"));
        assert!(calls.lock().expect("call log lock").is_empty());
        assert_eq!(state.read(), &pipeline);
    }

    #[test]
    fn deleted_index_is_rejected_without_port_calls() {
        let pipeline = Pipeline::with_nodes(vec![node(NODE_ALPHA), node(NODE_CHARLIE)]);
        let mut state = DirectStateAccess::new(pipeline.clone());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut command = command(OUT_OF_BOUNDS_INDEX, NODE_BRAVO, calls.clone(), false);

        let error = command
            .execute(&mut state)
            .expect_err("deleted captured index should fail closed");

        assert!(error.to_string().contains("out of bounds"));
        assert!(calls.lock().expect("call log lock").is_empty());
        assert_eq!(state.read(), &pipeline);
    }

    #[test]
    fn accepted_request_calls_port_in_order() {
        let pipeline = Pipeline::with_nodes(vec![node(NODE_ALPHA)]);
        let mut state = DirectStateAccess::new(pipeline);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut command = command(CAPTURED_INDEX_ZERO, NODE_ALPHA, calls.clone(), false);

        assert!(command.execute(&mut state).is_ok());
        assert_eq!(
            calls.lock().expect("call log lock").as_slice(),
            ["initialize", "execute"]
        );
    }

    #[test]
    fn port_failure_is_returned_without_hidden_retry() {
        let pipeline = Pipeline::with_nodes(vec![node(NODE_ALPHA)]);
        let mut state = DirectStateAccess::new(pipeline);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut command = command(CAPTURED_INDEX_ZERO, NODE_ALPHA, calls.clone(), true);

        let error = command.execute(&mut state).expect_err("port should reject");
        assert!(error.to_string().contains("rejected"));
        assert_eq!(
            calls.lock().expect("call log lock").as_slice(),
            ["initialize", "execute"]
        );
    }

    fn node(id: &str) -> Node {
        Node::new((id).try_into().expect("valid fixture ID"), id)
    }

    fn fixed_timestamp() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(FIXED_TIMESTAMP)
            .expect("fixed timestamp parses")
            .with_timezone(&Utc)
    }
}
