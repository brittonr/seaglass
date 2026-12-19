//! Command for executing the entire pipeline in topological order.
//!
//! Imperative shell: walks the DAG, applies transformations per-node,
//! and updates execution states. Errors on individual nodes do not
//! abort the run — dependent nodes are skipped. Runs are incremental: pure nodes
//! with unchanged configuration, input frame identity, and output frame identity
//! keep their output. Enabled Export and file-backed Mapping nodes execute on
//! each Run because external artifacts and source bytes are not frame identities.

use super::{Command, CommandError, CommandResult};
use crate::state_access::StateAccess;

use chrono::{DateTime, Utc};
use seaglass_command_model::execution::{
    can_reuse_last_run, forget_unsuccessful_runs, record_successful_run, NodeInputFrames,
    PlannedNode,
};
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

    /// Execute one planned node, or reuse its last successful execution.
    fn run_planned_node(
        &mut self,
        state: &mut dyn StateAccess,
        planned: &PlannedNode,
    ) -> Result<NodeOutcome, CommandError> {
        debug_assert!(!planned.node_id.is_empty());
        let inputs = NodeInputFrames::resolve(state.read(), planned);
        if can_reuse_last_run(state.read(), planned, &inputs) {
            set_node_result(state, NodeStateUpdate::completed(&planned.node_id))?;
            return Ok(NodeOutcome::Succeeded);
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
            Ok(_) => {
                record_successful_run(state.write(), planned, &inputs);
                set_node_result(state, NodeStateUpdate::completed(&planned.node_id))?;
                Ok(NodeOutcome::Succeeded)
            }
            Err(error) => {
                set_node_result(
                    state,
                    NodeStateUpdate {
                        node_id: &planned.node_id,
                        execution_state: NodeExecutionState::Error(error.to_string()),
                        should_clear_dirty: false,
                    },
                )?;
                Ok(NodeOutcome::Failed)
            }
        }
    }
}

/// Whether a planned node left a usable output for its dependents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NodeOutcome {
    Succeeded,
    Failed,
}

struct NodeStateUpdate<'a> {
    node_id: &'a str,
    execution_state: NodeExecutionState,
    should_clear_dirty: bool,
}

impl<'a> NodeStateUpdate<'a> {
    fn completed(node_id: &'a str) -> Self {
        Self {
            node_id,
            execution_state: NodeExecutionState::Completed,
            should_clear_dirty: true,
        }
    }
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
        let pipeline = state.write();
        forget_unsuccessful_runs(pipeline);
        for node in &mut pipeline.pipeline {
            node.execution_state = NodeExecutionState::Idle;
        }

        let mut failed_node_ids = Vec::with_capacity(plan.nodes.len());
        for planned in plan.nodes {
            if let Some(dependency) = planned.failed_dependency(&failed_node_ids) {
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

            if self.run_planned_node(state, &planned)? == NodeOutcome::Failed {
                failed_node_ids.push(planned.node_id);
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
    use crate::commands::transformation_application_command::ApplyTransformationsCommand;
    use crate::state_access::DirectStateAccess;
    use polars::prelude::*;
    use seaglass_kernel::pipeline::InputSource;
    use seaglass_types::pipeline::{Node, Pipeline, Transformation};
    use seaglass_types::shared_df::{IntoSharedDataFrame, SharedDataFrame};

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

    const TRUE_E2E_NORMALIZE_NODE_ID: &str = "normalize_customer_records";
    const TRUE_E2E_VALIDATE_NODE_ID: &str = "validate_demo_export_readiness";
    const EXPECTED_DEMO_ROW_COUNT: usize = seaglass_runtime::export::TRUE_E2E_DEMO_ROW_COUNT;
    const EXPECTED_DEMO_VALIDATION_WARNINGS: usize =
        seaglass_runtime::export::TRUE_E2E_DEMO_EXPECTED_VALIDATION_ISSUES;
    const FIRST_DEMO_ROW_INDEX: usize = 0;
    const SECOND_DEMO_ROW_INDEX: usize = 1;
    const THIRD_DEMO_ROW_INDEX: usize = 2;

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
        let node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
        let mut pipeline = Pipeline::with_nodes(vec![node]);
        pipeline.file_loaded = false;
        let mut state = DirectStateAccess::new(pipeline);

        let mut cmd = command();
        let result = cmd.execute(&mut state);
        assert!(result.is_err());
    }

    #[test]
    fn single_node_completes() {
        let node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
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
        let node_a = Node::new(("node_a").try_into().expect("valid fixture ID"), "A");
        let mut node_b = Node::new(("node_b").try_into().expect("valid fixture ID"), "B");
        node_b.input_source =
            InputSource::Node(("node_a".to_string()).try_into().expect("valid fixture ID"));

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
        let node = Node::new(("node_1").try_into().expect("valid fixture ID"), "Node 1");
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
        let node_a = Node::new(("node_a").try_into().expect("valid fixture ID"), "A");
        let mut node_b = Node::new(("node_b").try_into().expect("valid fixture ID"), "B");
        node_b.input_source =
            InputSource::Node(("node_a".to_string()).try_into().expect("valid fixture ID"));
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
        let mut node = Node::new(("node_a").try_into().expect("valid fixture ID"), "A");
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
    fn true_e2e_demo_full_run_normalizes_output_and_reports_one_issue() {
        let mut state = DirectStateAccess::new(seaglass_runtime::export::with_true_e2e_demo_data());
        let mut cmd = command();

        let result = cmd.execute(&mut state);

        assert!(result.is_ok());
        let pipeline = state.read();
        let normalize_node = pipeline
            .get_node_by_id(TRUE_E2E_NORMALIZE_NODE_ID)
            .expect("demo normalize node should exist");
        let normalize_output = normalize_node
            .output_df
            .as_ref()
            .expect("demo normalize node should produce output");
        assert_eq!(normalize_output.height(), EXPECTED_DEMO_ROW_COUNT);
        assert_eq!(
            normalize_output
                .column("name")
                .unwrap()
                .str()
                .unwrap()
                .get(FIRST_DEMO_ROW_INDEX),
            Some("ADA LOVELACE")
        );
        assert_eq!(
            normalize_output
                .column("email")
                .unwrap()
                .str()
                .unwrap()
                .get(SECOND_DEMO_ROW_INDEX),
            Some("grace@example.com")
        );
        assert_eq!(
            normalize_output
                .column("status")
                .unwrap()
                .str()
                .unwrap()
                .get(THIRD_DEMO_ROW_INDEX),
            Some("inactive")
        );

        let validation_node = pipeline
            .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
            .expect("demo validation node should exist");
        let validation_output = validation_node
            .output_df
            .as_ref()
            .expect("demo validation node should produce output");
        assert_eq!(validation_output.height(), EXPECTED_DEMO_ROW_COUNT);
        assert_eq!(
            validation_output
                .column("notes")
                .unwrap()
                .str()
                .unwrap()
                .get(THIRD_DEMO_ROW_INDEX),
            Some("archive candidate")
        );
        let validation_report = validation_node
            .validation_report
            .as_ref()
            .expect("demo validation node should produce a report");
        assert_eq!(
            validation_report.warnings.len(),
            EXPECTED_DEMO_VALIDATION_WARNINGS
        );
    }

    #[test]
    fn missing_validation_report_reruns_only_affected_demo_node() {
        let mut state = DirectStateAccess::new(seaglass_runtime::export::with_true_e2e_demo_data());
        assert_eq!(
            run_recording(&mut state),
            [TRUE_E2E_NORMALIZE_NODE_ID, TRUE_E2E_VALIDATE_NODE_ID]
        );
        let normalize_output = state
            .read()
            .get_node_by_id(TRUE_E2E_NORMALIZE_NODE_ID)
            .unwrap()
            .output_df
            .as_ref()
            .unwrap()
            .clone();
        let validation_output = state
            .read()
            .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
            .unwrap()
            .output_df
            .as_ref()
            .unwrap()
            .clone();
        let first_report = state
            .read()
            .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
            .unwrap()
            .validation_report
            .as_ref()
            .unwrap()
            .clone();
        assert_eq!(
            first_report.warnings.len(),
            EXPECTED_DEMO_VALIDATION_WARNINGS
        );
        assert!(first_report.warnings[0]
            .contains("Inactive customer remains as the intentional demo validation moment"));

        assert!(run_recording(&mut state).is_empty());
        assert!(SharedDataFrame::ptr_eq(
            &validation_output,
            state
                .read()
                .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
                .unwrap()
                .output_df
                .as_ref()
                .unwrap(),
        ));

        // Retain output and configuration: only the derived report disappears.
        state
            .write()
            .get_node_by_id_mut(TRUE_E2E_VALIDATE_NODE_ID)
            .unwrap()
            .validation_report = None;
        assert_eq!(run_recording(&mut state), [TRUE_E2E_VALIDATE_NODE_ID]);
        let pipeline = state.read();
        assert!(SharedDataFrame::ptr_eq(
            &normalize_output,
            pipeline
                .get_node_by_id(TRUE_E2E_NORMALIZE_NODE_ID)
                .unwrap()
                .output_df
                .as_ref()
                .unwrap(),
        ));
        assert_eq!(
            pipeline
                .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
                .unwrap()
                .validation_report
                .as_ref()
                .unwrap(),
            &first_report,
        );
    }

    #[test]
    fn changed_validation_report_content_reruns_only_affected_demo_node() {
        let mut state = DirectStateAccess::new(seaglass_runtime::export::with_true_e2e_demo_data());
        assert_eq!(
            run_recording(&mut state),
            [TRUE_E2E_NORMALIZE_NODE_ID, TRUE_E2E_VALIDATE_NODE_ID]
        );
        let normalize_output = state
            .read()
            .get_node_by_id(TRUE_E2E_NORMALIZE_NODE_ID)
            .unwrap()
            .output_df
            .as_ref()
            .unwrap()
            .clone();
        let true_report = state
            .read()
            .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
            .unwrap()
            .validation_report
            .as_ref()
            .unwrap()
            .clone();
        assert_eq!(
            true_report.warnings.len(),
            EXPECTED_DEMO_VALIDATION_WARNINGS
        );
        let warning = &true_report.warnings[0];
        assert!(
            warning.contains("Inactive customer remains as the intentional demo validation moment")
        );

        // Replace Some(report) with a different Some(report) of the same size.
        let mut tampered = true_report.clone();
        tampered.warnings[0].replace_range(0..1, "X");
        state
            .write()
            .get_node_by_id_mut(TRUE_E2E_VALIDATE_NODE_ID)
            .unwrap()
            .validation_report = Some(tampered);
        assert_eq!(run_recording(&mut state), [TRUE_E2E_VALIDATE_NODE_ID]);
        let pipeline = state.read();
        assert!(SharedDataFrame::ptr_eq(
            &normalize_output,
            pipeline
                .get_node_by_id(TRUE_E2E_NORMALIZE_NODE_ID)
                .unwrap()
                .output_df
                .as_ref()
                .unwrap(),
        ));
        assert_eq!(
            pipeline
                .get_node_by_id(TRUE_E2E_VALIDATE_NODE_ID)
                .unwrap()
                .validation_report
                .as_ref()
                .unwrap(),
            &true_report,
        );
    }

    #[test]
    fn description_and_metadata() {
        let cmd = command();
        assert_eq!(cmd.description(), "Run pipeline");
        assert_eq!(cmd.action_type(), HistoryActionType::NodeModified);
        assert!(cmd.affected_node_id().is_none());
    }

    const CHAIN_NODE_A: &str = "node_a";
    const CHAIN_NODE_B: &str = "node_b";
    const CHAIN_NODE_C: &str = "node_c";
    const CHAIN_NODE_B_POSITION: usize = 1;
    const REJECTED_REASON: &str = "rejected";

    /// Runtime-backed port that records which nodes actually executed.
    #[derive(Debug)]
    struct RecordingRuntimePort {
        executed: Arc<Mutex<Vec<String>>>,
    }

    impl seaglass_command_model::execution::Port for RecordingRuntimePort {
        fn initialize(&mut self) -> Result<(), seaglass_command_model::execution::Error> {
            let mut runtime = crate::adapters::execution::RuntimeAdapter;
            seaglass_command_model::execution::Port::initialize(&mut runtime)
        }

        fn execute_node(
            &mut self,
            state: &mut dyn StateAccess,
            request: &seaglass_command_model::execution::NodeRequest,
        ) -> Result<
            seaglass_command_model::execution::NodeResult,
            seaglass_command_model::execution::Error,
        > {
            self.executed
                .lock()
                .expect("execution log lock")
                .push(request.node_id.clone());
            let mut runtime = crate::adapters::execution::RuntimeAdapter;
            seaglass_command_model::execution::Port::execute_node(&mut runtime, state, request)
        }
    }

    /// Run the pipeline once and return the IDs of nodes that executed.
    fn run_recording(state: &mut DirectStateAccess) -> Vec<String> {
        let executed = Arc::new(Mutex::new(Vec::new()));
        let port = RecordingRuntimePort {
            executed: Arc::clone(&executed),
        };
        let mut cmd = RunPipelineCommand::new_at(fixed_timestamp(), Box::new(port));
        cmd.execute(state).expect("pipeline run should succeed");
        let mut log = executed.lock().expect("execution log lock");
        std::mem::take(&mut *log)
    }

    /// A -> B -> C chain of real runtime transformations over `name`.
    fn chain_pipeline() -> DirectStateAccess {
        let mut node_a = Node::new((CHAIN_NODE_A).try_into().expect("valid fixture ID"), "A");
        node_a
            .transformations
            .push(Transformation::new("Trim", "name", "trim names"));
        let mut node_b = Node::new((CHAIN_NODE_B).try_into().expect("valid fixture ID"), "B");
        node_b.input_source = InputSource::Node(
            (CHAIN_NODE_A.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        node_b
            .transformations
            .push(Transformation::new("UpperCase", "name", "upper names"));
        let mut node_c = Node::new((CHAIN_NODE_C).try_into().expect("valid fixture ID"), "C");
        node_c.input_source = InputSource::Node(
            (CHAIN_NODE_B.to_string())
                .try_into()
                .expect("valid fixture ID"),
        );
        node_c
            .transformations
            .push(Transformation::new("Trim", "name", "trim upper names"));
        pipeline_with_data(vec![node_a, node_b, node_c])
    }

    fn output_frames(state: &DirectStateAccess) -> Vec<Option<SharedDataFrame>> {
        state
            .read()
            .pipeline
            .iter()
            .map(|node| node.output_df.clone())
            .collect()
    }

    /// Per node: does it still hold the same output allocation as before?
    fn kept_outputs(
        before: &[Option<SharedDataFrame>],
        after: &[Option<SharedDataFrame>],
    ) -> Vec<bool> {
        before
            .iter()
            .zip(after)
            .map(|pair| match pair {
                (Some(old), Some(new)) => SharedDataFrame::ptr_eq(old, new),
                _ => false,
            })
            .collect()
    }

    #[test]
    fn rerunning_unchanged_pipeline_executes_no_nodes() {
        let mut state = chain_pipeline();
        assert_eq!(
            run_recording(&mut state),
            [CHAIN_NODE_A, CHAIN_NODE_B, CHAIN_NODE_C]
        );
        let first_outputs = output_frames(&state);

        assert!(run_recording(&mut state).is_empty());

        assert_eq!(
            kept_outputs(&first_outputs, &output_frames(&state)),
            [true, true, true]
        );
        let pipeline = state.read();
        assert!(pipeline.pipeline.iter().all(Node::is_completed));
        assert!(pipeline.pipeline.iter().all(|node| !node.dirty));
    }

    fn sql_additional_table_pipeline() -> DirectStateAccess {
        let primary = Node::new(("primary").try_into().expect("valid fixture ID"), "Primary");
        let mut secondary = Node::new(
            ("secondary").try_into().expect("valid fixture ID"),
            "Secondary",
        );
        secondary
            .transformations
            .push(Transformation::new("UpperCase", "name", "uppercase names"));
        let mut query = Node::new(("query").try_into().expect("valid fixture ID"), "Query");
        let mut sql = Transformation::new("SqlQuery", "", "read secondary");
        sql.set_param("query".to_string(), "SELECT name FROM ref".to_string());
        sql.set_param(
            "additional_tables".to_string(),
            r#"{"ref":"secondary"}"#.to_string(),
        );
        query.transformations.push(sql);
        let mut downstream = Node::new(
            ("downstream").try_into().expect("valid fixture ID"),
            "Downstream",
        );
        downstream.input_source =
            InputSource::Node(("query".to_string()).try_into().expect("valid fixture ID"));
        pipeline_with_data(vec![primary, secondary, query, downstream])
    }

    fn query_first_name(state: &DirectStateAccess) -> String {
        state
            .read()
            .get_node_by_id("query")
            .unwrap()
            .output_df
            .as_ref()
            .unwrap()
            .column("name")
            .unwrap()
            .str()
            .unwrap()
            .get(0)
            .unwrap()
            .to_string()
    }

    #[test]
    fn sql_additional_table_change_updates_second_run_result() {
        let mut state = sql_additional_table_pipeline();
        let mut cmd = command();
        cmd.execute(&mut state).expect("first run");
        let query = state.read().get_node_by_id("query").expect("query node");
        assert!(
            query.is_completed(),
            "first query run: {:?}",
            query.execution_state
        );
        assert_eq!(query_first_name(&state), "ALICE");

        state
            .write()
            .get_node_by_id_mut("secondary")
            .unwrap()
            .transformations[0] = Transformation::new("LowerCase", "name", "lowercase names");
        let mut cmd = command();
        cmd.execute(&mut state).expect("second run");
        assert_eq!(query_first_name(&state), "alice");
        assert!(
            run_recording(&mut state).is_empty(),
            "unchanged SQL run should reuse all outputs"
        );
    }

    #[test]
    fn failed_sql_table_source_skips_query_with_old_output() {
        let mut state = sql_additional_table_pipeline();
        let mut cmd = command();
        cmd.execute(&mut state).expect("first run");
        assert_eq!(query_first_name(&state), "ALICE");

        state
            .write()
            .get_node_by_id_mut("secondary")
            .unwrap()
            .transformations[0] = Transformation::new("UpperCase", "missing", "invalid column");
        assert_eq!(run_recording(&mut state), ["secondary"]);
        let pipeline = state.read();
        assert!(matches!(
            &pipeline.get_node_by_id("secondary").unwrap().execution_state,
            NodeExecutionState::Error(message) if message.contains("missing")
        ));
        for id in ["query", "downstream"] {
            assert!(matches!(
                &pipeline.get_node_by_id(id).unwrap().execution_state,
                NodeExecutionState::Error(message) if message.contains("dependency")
            ));
        }
        // The old frame remains retained, but must never be exposed as a
        // successful query result when its table source failed.
        assert_eq!(query_first_name(&state), "ALICE");
        let error = seaglass_runtime::export::reapply_node_transformations_at(
            state.write(),
            2,
            fixed_timestamp(),
        )
        .expect_err("direct reapply must reject a failed table source");
        assert!(error.to_string().contains("Node 'secondary' not found"));
        state
            .write()
            .get_node_by_id_mut("secondary")
            .unwrap()
            .transformations[0] = Transformation::new("LowerCase", "name", "repaired source");
        let mut cmd = command();
        cmd.execute(&mut state).expect("repaired run");
        assert_eq!(query_first_name(&state), "alice");
        assert!(state
            .read()
            .get_node_by_id("downstream")
            .unwrap()
            .is_completed());
    }

    #[test]
    fn failed_primary_source_cannot_be_reapplied_from_retained_rows_and_recovers() {
        let mut state = chain_pipeline();
        state
            .write()
            .get_node_by_id_mut(CHAIN_NODE_B)
            .unwrap()
            .transformations[0] = Transformation::new("Trim", "name", "preserve names");
        assert_eq!(
            run_recording(&mut state),
            [CHAIN_NODE_A, CHAIN_NODE_B, CHAIN_NODE_C]
        );
        let old_output = state
            .read()
            .get_node_by_id(CHAIN_NODE_B)
            .unwrap()
            .output_df
            .clone()
            .unwrap();
        assert_eq!(
            old_output.column("name").unwrap().str().unwrap().get(0),
            Some("Alice")
        );

        state
            .write()
            .get_node_by_id_mut(CHAIN_NODE_A)
            .unwrap()
            .transformations[0] = Transformation::new("UpperCase", "missing", "invalid column");
        assert_eq!(run_recording(&mut state), [CHAIN_NODE_A]);
        for id in [CHAIN_NODE_A, CHAIN_NODE_B, CHAIN_NODE_C] {
            assert!(matches!(
                &state.read().get_node_by_id(id).unwrap().execution_state,
                NodeExecutionState::Error(_)
            ));
        }

        let error = seaglass_runtime::export::reapply_node_transformations_at(
            state.write(),
            1,
            fixed_timestamp(),
        )
        .expect_err("failed primary source cannot provide retained output");
        assert!(error.to_string().contains("Source node 'node_a' failed"));
        let mut apply = ApplyTransformationsCommand::new_at(
            1,
            CHAIN_NODE_B.to_string(),
            fixed_timestamp(),
            Box::new(crate::adapters::execution::RuntimeAdapter),
        );
        let error = apply
            .execute(&mut state)
            .expect_err("apply command must surface failed primary source");
        assert!(error.to_string().contains("Source node 'node_a' failed"));
        assert!(SharedDataFrame::ptr_eq(
            &old_output,
            state
                .read()
                .get_node_by_id(CHAIN_NODE_B)
                .unwrap()
                .output_df
                .as_ref()
                .unwrap(),
        ));

        state
            .write()
            .get_node_by_id_mut(CHAIN_NODE_A)
            .unwrap()
            .transformations[0] = Transformation::new("LowerCase", "name", "repaired source");
        let mut cmd = command();
        cmd.execute(&mut state).expect("repaired run");
        let recovered = state
            .read()
            .get_node_by_id(CHAIN_NODE_B)
            .unwrap()
            .output_df
            .clone()
            .unwrap();
        assert_eq!(
            recovered.column("name").unwrap().str().unwrap().get(0),
            Some("alice")
        );
        assert!(state.read().pipeline.iter().all(Node::is_completed));
    }

    #[test]
    fn failed_split_cannot_supply_retained_primary_unmatched_rows_and_recovers() {
        let mut split = Node::new(("split").try_into().expect("valid fixture ID"), "Split");
        let mut transformation = Transformation::new("ConditionalSplit", "*", "split adults");
        transformation.set_param("where_clause".into(), "age >= 30".into());
        split.transformations.push(transformation);
        let mut consumer = Node::new(
            ("unmatched").try_into().expect("valid fixture ID"),
            "Unmatched",
        );
        consumer.input_source =
            InputSource::NodeUnmatched(("split").try_into().expect("valid fixture ID"));
        consumer.transformations.push(Transformation::new(
            "UpperCase",
            "name",
            "uppercase unmatched",
        ));
        let mut state = pipeline_with_data(vec![split, consumer]);
        assert_eq!(run_recording(&mut state), ["split", "unmatched"]);
        let old_unmatched = state.read().pipeline[0]
            .split_unmatched_df
            .as_ref()
            .expect("initial unmatched branch")
            .clone();
        let old_consumer = state.read().pipeline[1].output_df.clone().unwrap();
        assert_eq!(
            old_consumer.column("name").unwrap().str().unwrap().get(0),
            Some("BOB")
        );

        state.write().pipeline[0].transformations[0]
            .set_param("where_clause".into(), "missing >= 30".into());
        assert_eq!(run_recording(&mut state), ["split"]);
        assert!(matches!(
            &state.read().pipeline[0].execution_state,
            NodeExecutionState::Error(_)
        ));
        assert!(matches!(
            &state.read().pipeline[1].execution_state,
            NodeExecutionState::Error(message) if message.contains("dependency")
        ));
        assert!(SharedDataFrame::ptr_eq(
            &old_unmatched,
            state.read().pipeline[0]
                .split_unmatched_df
                .as_ref()
                .unwrap()
        ));
        let error = seaglass_runtime::export::reapply_node_transformations_at(
            state.write(),
            1,
            fixed_timestamp(),
        )
        .expect_err("failed split cannot provide retained unmatched branch");
        assert!(error.to_string().contains("Source node 'split' failed"));
        assert!(SharedDataFrame::ptr_eq(
            &old_consumer,
            state.read().pipeline[1].output_df.as_ref().unwrap()
        ));

        state.write().pipeline[0].transformations[0]
            .set_param("where_clause".into(), "age >= 35".into());
        let mut cmd = command();
        cmd.execute(&mut state).expect("repaired split run");
        let recovered = state.read().pipeline[1].output_df.clone().unwrap();
        assert_eq!(recovered.height(), 2);
        assert_eq!(
            recovered.column("name").unwrap().str().unwrap().get(0),
            Some("ALICE")
        );
        assert!(state.read().pipeline.iter().all(Node::is_completed));
    }

    fn join_pipeline() -> DirectStateAccess {
        let left = Node::new(("left").try_into().expect("valid fixture ID"), "Left");
        let mut right = Node::new(("right").try_into().expect("valid fixture ID"), "Right");
        right.transformations.push(Transformation::new(
            "UpperCase",
            "name",
            "uppercase right names",
        ));
        let mut joined = Node::new(("joined").try_into().expect("valid fixture ID"), "Joined");
        joined.input_source = InputSource::Node(("left").try_into().expect("valid fixture ID"));
        joined.join_source = Some(InputSource::Node(
            ("right").try_into().expect("valid fixture ID"),
        ));
        let mut join = Transformation::new("Join", "*", "join on age");
        join.set_param("join_type".into(), "inner".into());
        join.set_param("left_on".into(), r#"["age"]"#.into());
        join.set_param("right_on".into(), r#"["age"]"#.into());
        join.set_param("suffix".into(), "_right".into());
        joined.transformations.push(join);
        pipeline_with_data(vec![left, right, joined])
    }

    fn joined_right_names(state: &DirectStateAccess) -> Vec<String> {
        let pipeline = state.read();
        let names = pipeline
            .get_node_by_id("joined")
            .expect("joined node")
            .output_df
            .as_ref()
            .expect("joined rows")
            .column("name_right")
            .expect("right-hand names")
            .str()
            .expect("string names");
        (0..names.len())
            .map(|index| {
                names
                    .get(index)
                    .expect("non-null right-hand name")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn join_reads_right_rows_and_invalidates_when_right_frame_changes() {
        let mut state = join_pipeline();
        assert_eq!(run_recording(&mut state), ["left", "right", "joined"]);
        assert_eq!(joined_right_names(&state), ["ALICE", "BOB"]);
        let first_output = state
            .read()
            .get_node_by_id("joined")
            .unwrap()
            .output_df
            .clone()
            .unwrap();
        assert!(run_recording(&mut state).is_empty());
        assert!(SharedDataFrame::ptr_eq(
            &first_output,
            state
                .read()
                .get_node_by_id("joined")
                .unwrap()
                .output_df
                .as_ref()
                .unwrap(),
        ));

        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0] = Transformation::new("LowerCase", "name", "lowercase right names");
        assert_eq!(run_recording(&mut state), ["right", "joined"]);
        assert_eq!(joined_right_names(&state), ["alice", "bob"]);
        assert!(run_recording(&mut state).is_empty());
    }

    #[test]
    fn disabled_join_ignores_failed_right_source_until_reenabled() {
        let mut state = join_pipeline();
        {
            let pipeline = state.write();
            let joined = pipeline.get_node_by_id_mut("joined").unwrap();
            joined.transformations[0].enabled = false;
            joined.transformations.push(Transformation::new(
                "LowerCase",
                "name",
                "lowercase primary names",
            ));
            pipeline
                .get_node_by_id_mut("right")
                .unwrap()
                .transformations[0] =
                Transformation::new("UpperCase", "missing", "invalid right column");
        }

        command()
            .execute(&mut state)
            .expect("run should finish despite failed right source");
        assert!(matches!(
            &state
                .read()
                .get_node_by_id("right")
                .unwrap()
                .execution_state,
            NodeExecutionState::Error(_)
        ));
        let pipeline = state.read();
        let joined = pipeline.get_node_by_id("joined").unwrap();
        assert!(
            joined.is_completed(),
            "disabled Join must ignore right failure: {:?}",
            joined.execution_state
        );
        assert_eq!(
            joined
                .output_df
                .as_ref()
                .unwrap()
                .column("name")
                .unwrap()
                .str()
                .unwrap()
                .get(0),
            Some("alice")
        );

        // The right frame may change or become retained after failure without
        // invalidating the primary-only node's successful output allocation.
        let primary_only = joined.output_df.clone().unwrap();
        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0] = Transformation::new("UpperCase", "name", "repaired right names");
        command()
            .execute(&mut state)
            .expect("right recovery while Join is disabled");
        assert!(SharedDataFrame::ptr_eq(
            &primary_only,
            state
                .read()
                .get_node_by_id("joined")
                .unwrap()
                .output_df
                .as_ref()
                .unwrap()
        ));
        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0] =
            Transformation::new("UpperCase", "missing", "invalid right column");
        command()
            .execute(&mut state)
            .expect("right failure while Join is disabled");
        assert!(SharedDataFrame::ptr_eq(
            &primary_only,
            state
                .read()
                .get_node_by_id("joined")
                .unwrap()
                .output_df
                .as_ref()
                .unwrap()
        ));

        {
            let pipeline = state.write();
            let joined = pipeline.get_node_by_id_mut("joined").unwrap();
            joined.transformations[0].enabled = true;
            joined.transformations[1].enabled = false;
        }
        command()
            .execute(&mut state)
            .expect("enabled Join should propagate right failure");
        assert!(matches!(
            &state.read().get_node_by_id("joined").unwrap().execution_state,
            NodeExecutionState::Error(message) if message.contains("dependency 'right'")
        ));

        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0] = Transformation::new("UpperCase", "name", "repaired right names");
        command().execute(&mut state).expect("recovered join run");
        assert!(state
            .read()
            .get_node_by_id("joined")
            .unwrap()
            .is_completed());
        assert_eq!(joined_right_names(&state), ["ALICE", "BOB"]);
    }

    #[test]
    fn failed_join_source_skips_join_and_dependents_without_using_old_rows() {
        let mut state = join_pipeline();
        let mut dependent = Node::new(
            ("dependent").try_into().expect("valid fixture ID"),
            "Dependent",
        );
        dependent.input_source =
            InputSource::Node(("joined").try_into().expect("valid fixture ID"));
        state.write().pipeline.push(dependent);
        state.write().force_rebuild_index();
        assert_eq!(
            run_recording(&mut state),
            ["left", "right", "joined", "dependent"]
        );
        assert_eq!(joined_right_names(&state), ["ALICE", "BOB"]);

        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0] = Transformation::new("UpperCase", "missing", "invalid column");
        assert_eq!(run_recording(&mut state), ["right"]);
        for id in ["joined", "dependent"] {
            assert!(matches!(
                &state.read().get_node_by_id(id).unwrap().execution_state,
                NodeExecutionState::Error(message) if message.contains("dependency")
            ));
        }
        assert_eq!(joined_right_names(&state), ["ALICE", "BOB"]);
        let error = seaglass_runtime::export::reapply_node_transformations_at(
            state.write(),
            2,
            fixed_timestamp(),
        )
        .expect_err("direct reapply must reject failed right-hand source");
        assert!(error.to_string().contains("Join source 'right' not found"));
    }

    #[test]
    fn join_reads_conditional_split_unmatched_rows() {
        let mut state = join_pipeline();
        let mut split = Transformation::new("ConditionalSplit", "*", "split adults");
        split.set_param("where_clause".into(), "age >= 30".into());
        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations = vec![split];
        state
            .write()
            .get_node_by_id_mut("joined")
            .unwrap()
            .join_source = Some(InputSource::NodeUnmatched(
            ("right").try_into().expect("valid fixture ID"),
        ));

        assert_eq!(run_recording(&mut state), ["left", "right", "joined"]);
        assert_eq!(joined_right_names(&state), ["Bob"]);
        assert!(run_recording(&mut state).is_empty());
        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0]
            .set_param("where_clause".into(), "age >= 35".into());
        assert_eq!(run_recording(&mut state), ["right", "joined"]);
        assert_eq!(joined_right_names(&state), ["Alice", "Bob"]);
        assert!(run_recording(&mut state).is_empty());
        state
            .write()
            .get_node_by_id_mut("right")
            .unwrap()
            .transformations[0]
            .set_param("where_clause".into(), "missing >= 35".into());
        assert_eq!(run_recording(&mut state), ["right"]);
        assert!(matches!(
            &state.read().get_node_by_id("joined").unwrap().execution_state,
            NodeExecutionState::Error(message) if message.contains("dependency")
        ));
        assert_eq!(joined_right_names(&state), ["Alice", "Bob"]);
        let error = seaglass_runtime::export::reapply_node_transformations_at(
            state.write(),
            2,
            fixed_timestamp(),
        )
        .expect_err("failed split cannot supply stale unmatched rows");
        assert!(error.to_string().contains("no split unmatched output"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn unchanged_export_recreates_externally_removed_file_without_reexecuting_pure_node() {
        use std::path::Path;

        let output_path = format!("target/tmp/incremental-export-{}.csv", std::process::id());
        std::fs::create_dir_all("target/tmp").expect("create test output directory");
        if Path::new(&output_path).exists() {
            std::fs::remove_file(&output_path).expect("remove stale test output");
        }

        let mut export = Transformation::export(&output_path, "csv", false);
        export.set_param("csv_delimiter".to_string(), "comma".to_string());
        let mut export_node = Node::new(("export").try_into().expect("valid fixture ID"), "Export");
        export_node.transformations.push(export);
        let mut pure_node = Node::new(("pure").try_into().expect("valid fixture ID"), "Pure");
        pure_node
            .transformations
            .push(Transformation::new("Trim", "name", "trim"));
        let mut state = pipeline_with_data(vec![export_node, pure_node]);

        command().execute(&mut state).expect("first run");
        assert!(std::fs::read_to_string(&output_path)
            .expect("first export artifact")
            .contains("Alice"));
        let first_outputs = output_frames(&state);
        std::fs::remove_file(&output_path).expect("remove export artifact externally");
        assert!(!Path::new(&output_path).exists());
        assert!(SharedDataFrame::ptr_eq(
            first_outputs[0].as_ref().expect("export output"),
            state.read().pipeline[0]
                .output_df
                .as_ref()
                .expect("unchanged export output"),
        ));

        command().execute(&mut state).expect("second run");
        assert!(std::fs::read_to_string(&output_path)
            .expect("second export must recreate artifact")
            .contains("Alice"));
        assert!(SharedDataFrame::ptr_eq(
            first_outputs[1].as_ref().expect("pure output"),
            state.read().pipeline[1]
                .output_df
                .as_ref()
                .expect("reused pure output"),
        ));
        command()
            .execute(&mut state)
            .expect("third run records per-node export error");
        assert!(matches!(
            &state.read().pipeline[0].execution_state,
            NodeExecutionState::Error(reason) if reason.contains("existing output requires explicit overwrite policy")
        ));
        assert!(SharedDataFrame::ptr_eq(
            first_outputs[1].as_ref().expect("pure output"),
            state.read().pipeline[1]
                .output_df
                .as_ref()
                .expect("reused pure output"),
        ));
        std::fs::remove_file(&output_path).expect("clean up test export");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn file_backed_mapping_reloads_changed_bytes_while_inline_mapping_reuses_output() {
        fn mapping_document(value: &str) -> String {
            format!(
                r#"{{"metadata":{{"name":"incremental mapping","version":"1.0"}},"source":{{"format":"csv"}},"target":{{"format":"csv"}},"mappings":[{{"source_field":"name","target_field":"display","transformation_type":"FillNull","params":{{"value":"{value}"}}}}]}}"#
            )
        }
        fn mapped_name(state: &DirectStateAccess) -> Option<&str> {
            state.read().pipeline[0]
                .output_df
                .as_ref()?
                .column("name")
                .ok()?
                .str()
                .ok()?
                .get(0)
        }

        static REGISTER_MAPPING: std::sync::Once = std::sync::Once::new();
        REGISTER_MAPPING.call_once(|| {
            seaglass_transformations::init::init_builtin_transformations();
            seaglass_mapping::bridge::register_mapping_transformations()
                .expect("register mapping runtime");
        });
        let path = std::env::temp_dir().join(format!(
            "seaglass-incremental-mapping-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, mapping_document("before")).expect("initial mapping");
        let mut mapping = Transformation::new("Mapping", "name", "File-backed mapping");
        mapping.params = Some(std::collections::HashMap::from([
            ("mapping_source".to_string(), "file".to_string()),
            ("mapping_path".to_string(), path.display().to_string()),
            ("field".to_string(), "name".to_string()),
        ]));
        let mut node = Node::new(("mapping").try_into().expect("valid fixture ID"), "Mapping");
        node.transformations.push(mapping);
        let pure = Node::new(
            ("unrelated").try_into().expect("valid fixture ID"),
            "Unrelated",
        );
        let mut pipeline = Pipeline::with_nodes(vec![node, pure]);
        pipeline.file_loaded = true;
        pipeline.original_df = df!("name" => [None::<&str>])
            .expect("nullable input")
            .into_shared();
        let mut state = DirectStateAccess::new(pipeline);

        command().execute(&mut state).expect("first mapping run");
        assert_eq!(mapped_name(&state), Some("before"));
        let pure_output = state.read().pipeline[1]
            .output_df
            .as_ref()
            .expect("pure output")
            .clone();
        std::fs::write(&path, mapping_document("after")).expect("change mapping bytes in place");
        command().execute(&mut state).expect("second mapping run");
        assert_eq!(mapped_name(&state), Some("after"));
        assert!(SharedDataFrame::ptr_eq(
            &pure_output,
            state.read().pipeline[1]
                .output_df
                .as_ref()
                .expect("reused pure output"),
        ));
        std::fs::remove_file(&path).expect("clean up mapping file");

        let params = state.write().pipeline[0].transformations[0]
            .params
            .as_mut()
            .expect("mapping params");
        params.insert("mapping_source".to_string(), "inline".to_string());
        params.remove("mapping_path");
        params.insert("mapping_content".to_string(), mapping_document("inline"));
        command().execute(&mut state).expect("first inline run");
        assert_eq!(mapped_name(&state), Some("inline"));
        let inline_output = state.read().pipeline[0]
            .output_df
            .as_ref()
            .expect("inline output")
            .clone();
        command().execute(&mut state).expect("unchanged inline run");
        assert!(SharedDataFrame::ptr_eq(
            &inline_output,
            state.read().pipeline[0]
                .output_df
                .as_ref()
                .expect("reused inline output"),
        ));
        state.write().pipeline[0].transformations[0]
            .params
            .as_mut()
            .expect("mapping params")
            .insert(
                "mapping_content".to_string(),
                mapping_document("inline_changed"),
            );
        command().execute(&mut state).expect("changed inline run");
        assert_eq!(mapped_name(&state), Some("inline_changed"));
    }

    #[test]
    fn disabled_export_does_not_prevent_pure_node_reuse() {
        let mut node = Node::new(
            ("disabled_export").try_into().expect("valid fixture ID"),
            "Pure",
        );
        node.transformations
            .push(Transformation::new("Trim", "name", "trim"));
        let mut export = Transformation::new("Export", "", "disabled export");
        export.enabled = false;
        node.transformations.push(export);
        let mut state = pipeline_with_data(vec![node]);

        command().execute(&mut state).expect("first run");
        let original = state.read().pipeline[0]
            .output_df
            .as_ref()
            .expect("output")
            .clone();
        command().execute(&mut state).expect("second run");
        assert!(SharedDataFrame::ptr_eq(
            &original,
            state.read().pipeline[0]
                .output_df
                .as_ref()
                .expect("reused output"),
        ));
    }

    #[test]
    fn editing_a_node_reexecutes_it_and_its_downstream_only() {
        let mut state = chain_pipeline();
        run_recording(&mut state);
        let first_outputs = output_frames(&state);
        // Direct field edit: neither the dirty flag nor the execution state
        // changes, so reuse must be decided by the configuration fingerprint.
        let extra = Transformation::new("Trim", "name", "trim again");
        let node_b = &mut state.write().pipeline[CHAIN_NODE_B_POSITION];
        node_b.transformations.push(extra);

        assert_eq!(run_recording(&mut state), [CHAIN_NODE_B, CHAIN_NODE_C]);
        assert_eq!(
            kept_outputs(&first_outputs, &output_frames(&state)),
            [true, false, false]
        );
    }

    #[test]
    fn replacing_input_data_reexecutes_every_node() {
        let mut state = chain_pipeline();
        run_recording(&mut state);
        let same_contents = DataFrame::clone(&state.read().original_df);
        state.write().original_df = same_contents.into_shared();

        assert_eq!(
            run_recording(&mut state),
            [CHAIN_NODE_A, CHAIN_NODE_B, CHAIN_NODE_C]
        );
    }

    #[test]
    fn changed_or_missing_split_unmatched_output_reexecutes_split_and_consumer() {
        let mut split = Node::new(("split").try_into().expect("valid fixture ID"), "Split");
        let mut transformation = Transformation::new("ConditionalSplit", "*", "split adults");
        transformation.params = Some(std::collections::HashMap::from([(
            "where_clause".to_string(),
            "age >= 30".to_string(),
        )]));
        split.transformations.push(transformation);
        let mut consumer = Node::new(
            ("unmatched").try_into().expect("valid fixture ID"),
            "Unmatched",
        );
        consumer.input_source =
            InputSource::NodeUnmatched(("split").try_into().expect("valid fixture ID"));
        consumer.transformations.push(Transformation::new(
            "UpperCase",
            "name",
            "uppercase unmatched",
        ));
        let mut state = pipeline_with_data(vec![split, consumer]);

        assert_eq!(run_recording(&mut state), ["split", "unmatched"]);
        let original_unmatched = state.read().pipeline[0]
            .split_unmatched_df
            .as_ref()
            .expect("split should produce unmatched rows")
            .clone();
        assert_eq!(original_unmatched.height(), 1);
        let original_matched = state.read().pipeline[0]
            .output_df
            .as_ref()
            .expect("split should produce matched rows")
            .clone();
        assert!(run_recording(&mut state).is_empty());
        assert!(SharedDataFrame::ptr_eq(
            &original_matched,
            state.read().pipeline[0]
                .output_df
                .as_ref()
                .expect("matched rows remain"),
        ));

        // Replacing only the secondary frame must invalidate the split's stamp,
        // even while the matched frame retains its original allocation.
        state.write().pipeline[0].split_unmatched_df = Some(
            df!("name" => &["Mallory"], "age" => &[42i32])
                .expect("replacement frame")
                .into_shared(),
        );
        let executed = run_recording(&mut state);
        let restored_unmatched = state.read().pipeline[0]
            .split_unmatched_df
            .as_ref()
            .expect("split should restore unmatched rows")
            .clone();
        assert_eq!(restored_unmatched.height(), 1);
        assert_eq!(
            restored_unmatched
                .column("name")
                .expect("name column")
                .str()
                .expect("string names")
                .get(0),
            Some("Bob")
        );
        assert_eq!(executed, ["split", "unmatched"]);
        assert_eq!(
            state.read().pipeline[1]
                .output_df
                .as_ref()
                .expect("consumer output")
                .column("name")
                .expect("name column")
                .str()
                .expect("string names")
                .get(0),
            Some("BOB")
        );
        assert!(!SharedDataFrame::ptr_eq(
            &original_matched,
            state.read().pipeline[0]
                .output_df
                .as_ref()
                .expect("matched rows are recomputed"),
        ));

        state.write().pipeline[0].split_unmatched_df = None;
        assert_eq!(run_recording(&mut state), ["split", "unmatched"]);
        assert_eq!(
            state.read().pipeline[0]
                .split_unmatched_df
                .as_ref()
                .expect("unmatched rows restored")
                .height(),
            1
        );
    }

    #[test]
    fn previously_failed_node_reexecutes_even_when_unchanged() {
        let mut state = chain_pipeline();
        run_recording(&mut state);
        let failed = NodeExecutionState::Error(REJECTED_REASON.to_string());
        state.write().pipeline[CHAIN_NODE_B_POSITION].execution_state = failed;

        assert_eq!(run_recording(&mut state), [CHAIN_NODE_B, CHAIN_NODE_C]);
    }

    const SQL_NOW_NODE: &str = "sql_now";
    const SQL_NOW_QUERY: &str = "SELECT name, NOW() AS run_at FROM input";
    const SQL_TABLE_NAME: &str = "input";

    #[test]
    fn unchanged_clock_dependent_node_reexecutes_on_every_run() {
        let params = std::collections::HashMap::from([
            ("query".to_string(), SQL_NOW_QUERY.to_string()),
            ("table_name".to_string(), SQL_TABLE_NAME.to_string()),
        ]);
        let mut query = Transformation::new("SqlQuery", "", "select with now");
        query.params = Some(params);
        let mut sql_now = Node::new(
            (SQL_NOW_NODE).try_into().expect("valid fixture ID"),
            "SQL now",
        );
        sql_now.transformations.push(query);
        let trim_names = Transformation::new("Trim", "name", "trim names");
        let mut trim_node = Node::new((CHAIN_NODE_A).try_into().expect("valid fixture ID"), "A");
        trim_node.transformations.push(trim_names);
        let mut state = pipeline_with_data(vec![sql_now, trim_node]);
        run_recording(&mut state);

        assert_eq!(run_recording(&mut state), [SQL_NOW_NODE]);
        assert!(state.read().pipeline.iter().all(Node::is_completed));
    }
}
