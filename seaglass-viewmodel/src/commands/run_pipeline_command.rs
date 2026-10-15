//! Command for executing the entire pipeline in topological order.
//!
//! Imperative shell: walks the DAG, applies transformations per-node,
//! and updates execution states. Errors on individual nodes do not
//! abort the run — dependent nodes are skipped.

use super::{Command, CommandError, CommandResult};
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};
use seaglass_types::pipeline::NodeExecutionState;
use seaglass_ui_model::history::HistoryActionType;

/// Command to execute all pipeline nodes in dependency order.
#[derive(Debug)]
pub struct RunPipelineCommand {
    timestamp: DateTime<Utc>,
    port: Box<dyn seaglass_command_model::execution::Port>,
}

impl RunPipelineCommand {
    pub fn new_at(
        timestamp: DateTime<Utc>,
        port: Box<dyn seaglass_command_model::execution::Port>,
    ) -> Self {
        Self { timestamp, port }
    }
}

struct NodeStateUpdate<'a> {
    node_id: &'a str,
    execution_state: NodeExecutionState,
    should_clear_dirty: bool,
}

fn set_node_result(state: &mut dyn StateAccess, update: NodeStateUpdate<'_>) -> CommandResult {
    debug_assert!(!update.node_id.is_empty());
    debug_assert!(!update.node_id.contains('\0'));
    let pipeline = state.write();
    let node = pipeline.get_node_by_id_mut(update.node_id).ok_or_else(|| {
        CommandError::InvalidState(format!(
            "planned node disappeared during execution: {}",
            update.node_id
        ))
    })?;
    node.execution_state = update.execution_state;
    if update.should_clear_dirty {
        node.dirty = false;
    }
    Ok(())
}

impl Command for RunPipelineCommand {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn execute(&mut self, state: &mut dyn StateAccess) -> CommandResult {
        let plan = match seaglass_command_model::execution::prepare_run(state.read()) {
            Ok(plan) => plan,
            Err(seaglass_command_model::execution::PlanError::Cycle) => {
                for node in &mut state.write().pipeline {
                    node.execution_state =
                        NodeExecutionState::Error("Circular dependency detected".to_string());
                }
                return Err(CommandError::ExecutionFailed(
                    "Pipeline contains circular dependencies".to_string(),
                ));
            }
            Err(error) => return Err(CommandError::InvalidState(error.to_string())),
        };

        self.port
            .initialize()
            .map_err(|error| CommandError::ExecutionFailed(error.to_string()))?;
        for node in &mut state.write().pipeline {
            node.execution_state = NodeExecutionState::Idle;
        }

        let mut failed_node_ids = Vec::with_capacity(plan.nodes.len());
        for planned in plan.nodes {
            if seaglass_command_model::execution::dependency_failed(
                &failed_node_ids,
                planned.input_node_id.as_deref(),
            ) {
                let Some(dependency) = planned.input_node_id.as_deref() else {
                    return Err(CommandError::InvalidState(
                        "failed dependency decision lacked a dependency ID".to_string(),
                    ));
                };
                set_node_result(
                    state,
                    NodeStateUpdate {
                        node_id: &planned.node_id,
                        execution_state: NodeExecutionState::Error(format!(
                            "Skipped: dependency '{dependency}' failed"
                        )),
                        should_clear_dirty: false,
                    },
                )?;
                failed_node_ids.push(planned.node_id);
                continue;
            }

            set_node_result(
                state,
                NodeStateUpdate {
                    node_id: &planned.node_id,
                    execution_state: NodeExecutionState::Running,
                    should_clear_dirty: false,
                },
            )?;
            let request = seaglass_command_model::execution::NodeRequest {
                node_id: planned.node_id.clone(),
                node_index: planned.node_index,
                timestamp: self.timestamp,
            };
            match self.port.execute_node(state, &request) {
                Ok(_) => set_node_result(
                    state,
                    NodeStateUpdate {
                        node_id: &planned.node_id,
                        execution_state: NodeExecutionState::Completed,
                        should_clear_dirty: true,
                    },
                )?,
                Err(error) => {
                    set_node_result(
                        state,
                        NodeStateUpdate {
                            node_id: &planned.node_id,
                            execution_state: NodeExecutionState::Error(error.to_string()),
                            should_clear_dirty: false,
                        },
                    )?;
                    failed_node_ids.push(planned.node_id);
                }
            }
        }
        Ok(())
    }

    fn description(&self) -> String {
        "Run pipeline".to_string()
    }

    fn timestamp(&self) -> DateTime<Utc> {
        self.timestamp
    }

    fn action_type(&self) -> HistoryActionType {
        HistoryActionType::NodeModified
    }

    fn affected_node_id(&self) -> Option<String> {
        None // affects all nodes
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::state_access::DirectStateAccess;
    use polars::prelude::*;
    use seaglass_kernel::pipeline::InputSource;
    use seaglass_types::pipeline::{Node, Pipeline};

    fn fixed_timestamp() -> DateTime<Utc> {
        chrono::DateTime::parse_from_rfc3339("2026-04-10T00:00:00Z")
            .expect("fixed timestamp should parse")
            .with_timezone(&Utc)
    }

    fn command() -> RunPipelineCommand {
        RunPipelineCommand::new_at(
            fixed_timestamp(),
            Box::new(crate::adapters::execution::RuntimeAdapter),
        )
    }

    #[derive(Debug)]
    struct FakePort {
        calls: Arc<Mutex<Vec<String>>>,
        failed_node_id: Option<String>,
        should_fail_initialization: bool,
    }

    impl seaglass_command_model::execution::Port for FakePort {
        fn initialize(&mut self) -> Result<(), seaglass_command_model::execution::Error> {
            self.calls
                .lock()
                .expect("call log lock")
                .push("initialize".to_string());
            if self.should_fail_initialization {
                return Err(seaglass_command_model::execution::Error::Initialization {
                    reason: "rejected".to_string(),
                });
            }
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
            self.calls
                .lock()
                .expect("call log lock")
                .push(request.node_id.clone());
            if self.failed_node_id.as_deref() == Some(request.node_id.as_str()) {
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

    fn fake_command(
        calls: Arc<Mutex<Vec<String>>>,
        failed_node_id: Option<&str>,
        should_fail_initialization: bool,
    ) -> RunPipelineCommand {
        RunPipelineCommand::new_at(
            fixed_timestamp(),
            Box::new(FakePort {
                calls,
                failed_node_id: failed_node_id.map(str::to_string),
                should_fail_initialization,
            }),
        )
    }

    fn pipeline_with_data(nodes: Vec<Node>) -> DirectStateAccess {
        let df = df! {
            "name" => &["Alice", "Bob"],
            "age" => &[30i32, 25],
        }
        .unwrap();

        let mut pipeline = Pipeline::with_nodes(nodes);
        pipeline.file_loaded = true;

        #[cfg(target_arch = "wasm32")]
        {
            pipeline.original_df = std::rc::Rc::new(df);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            pipeline.original_df = std::sync::Arc::new(df);
        }

        DirectStateAccess::new(pipeline)
    }

    #[test]
    fn rejects_empty_pipeline() {
        let mut state = pipeline_with_data(vec![]);
        let mut cmd = command();
        let result = cmd.execute(&mut state);
        assert!(result.is_err());
    }

    #[test]
    fn rejects_no_data_loaded() {
        let node = Node::new("node_1", "Node 1");
        let mut pipeline = Pipeline::with_nodes(vec![node]);
        pipeline.file_loaded = false;
        let mut state = DirectStateAccess::new(pipeline);

        let mut cmd = command();
        let result = cmd.execute(&mut state);
        assert!(result.is_err());
    }

    #[test]
    fn single_node_completes() {
        let node = Node::new("node_1", "Node 1");
        let mut state = pipeline_with_data(vec![node]);

        let mut cmd = command();
        let result = cmd.execute(&mut state);
        assert!(result.is_ok());

        let pipeline = state.read();
        assert!(pipeline.pipeline[0].execution_state.is_success());
        assert!(!pipeline.pipeline[0].dirty);
    }

    #[test]
    fn chain_executes_in_order() {
        let node_a = Node::new("node_a", "A");
        let mut node_b = Node::new("node_b", "B");
        node_b.input_source = InputSource::Node("node_a".to_string());

        let mut state = pipeline_with_data(vec![node_a, node_b]);

        let mut cmd = command();
        let result = cmd.execute(&mut state);
        assert!(result.is_ok());

        let pipeline = state.read();
        assert!(pipeline.pipeline[0].execution_state.is_success());
        assert!(pipeline.pipeline[1].execution_state.is_success());
    }

    #[test]
    fn rejected_plan_makes_no_port_calls() {
        let node = Node::new("node_1", "Node 1");
        let mut pipeline = Pipeline::with_nodes(vec![node]);
        pipeline.file_loaded = false;
        let mut state = DirectStateAccess::new(pipeline.clone());
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut cmd = fake_command(calls.clone(), None, false);

        assert!(cmd.execute(&mut state).is_err());
        assert!(calls.lock().expect("call log lock").is_empty());
        assert_eq!(state.read(), &pipeline);
    }

    #[test]
    fn failed_node_skips_dependent_without_second_port_call() {
        let node_a = Node::new("node_a", "A");
        let mut node_b = Node::new("node_b", "B");
        node_b.input_source = InputSource::Node("node_a".to_string());
        let mut state = pipeline_with_data(vec![node_a, node_b]);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut cmd = fake_command(calls.clone(), Some("node_a"), false);

        assert!(cmd.execute(&mut state).is_ok());
        assert_eq!(
            calls.lock().expect("call log lock").as_slice(),
            ["initialize", "node_a"]
        );
        assert!(matches!(
            &state.read().pipeline[0].execution_state,
            NodeExecutionState::Error(message) if message.contains("rejected")
        ));
        assert!(matches!(
            &state.read().pipeline[1].execution_state,
            NodeExecutionState::Error(message) if message.contains("dependency")
        ));
    }

    #[test]
    fn initialization_failure_preserves_existing_node_state() {
        let mut node = Node::new("node_a", "A");
        node.execution_state = NodeExecutionState::Completed;
        let mut state = pipeline_with_data(vec![node]);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let mut cmd = fake_command(calls.clone(), None, true);

        assert!(cmd.execute(&mut state).is_err());
        assert_eq!(
            calls.lock().expect("call log lock").as_slice(),
            ["initialize"]
        );
        assert!(matches!(
            state.read().pipeline[0].execution_state,
            NodeExecutionState::Completed
        ));
    }

    #[test]
    fn description_and_metadata() {
        let cmd = command();
        assert_eq!(cmd.description(), "Run pipeline");
        assert_eq!(cmd.action_type(), HistoryActionType::NodeModified);
        assert!(cmd.affected_node_id().is_none());
    }
}
