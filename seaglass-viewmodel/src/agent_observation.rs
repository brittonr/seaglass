//! Read-only adapter from Seaglass viewmodel/document state into agent observations.
//!
//! This module is intentionally observation-only. Mutating agent commands are
//! mapped later through the existing command-pattern APIs so undo/redo,
//! document validation, and runtime boundaries remain centralized.

use seaglass_agent_session::model_owner::{
    AgentActionKind, AgentArtifactObservation, AgentAvailableAction, AgentDeniedAction, AgentError,
    AgentErrorKind, AgentEventCursor, AgentObservation, AgentObservationOmitted, AgentPermission,
    AgentPolicy, AgentRunProgress, AgentSessionObservation, AuditObservation, GraphObservation,
    NodeObservation, PipelineObservation, ProjectObservation, RunObservation, RunStatus,
    SelectedNodeObservation, ValidationObservation, ValidationStatus,
};
use seaglass_types::pipeline::editor_graph::EditorGraph;
use seaglass_types::pipeline::pipeline::Pipeline;

use seaglass_document_state_adapter::DocumentStateAccess;

/// Default maximum number of nodes included in a single agent observation.
pub const DEFAULT_AGENT_OBSERVATION_NODE_LIMIT: u32 = 64;

/// Read-only observation configuration for an agent session.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentObservationOptions {
    /// Policy echoed into the observation and used to derive available actions.
    pub policy: AgentPolicy,
    /// Optional host/project identity supplied by the shell embedding this adapter.
    pub project: Option<ProjectObservation>,
    /// Maximum graph nodes serialized into the bounded observation payload.
    pub max_graph_nodes: u32,
}

impl Default for AgentObservationOptions {
    fn default() -> Self {
        Self {
            policy: AgentPolicy::read_only(),
            project: None,
            max_graph_nodes: DEFAULT_AGENT_OBSERVATION_NODE_LIMIT,
        }
    }
}

/// Materialize document-backed state into a bounded agent observation.
pub fn observe_agent_session(
    state: &mut DocumentStateAccess,
    options: &AgentObservationOptions,
) -> Result<AgentObservation, AgentError> {
    state.sync().map_err(|error| AgentError {
        kind: AgentErrorKind::Internal,
        message: format!("failed to sync project document: {error}"),
        path: None,
        entity: Some("project_document".to_string()),
        retryable: true,
    })?;
    let snapshot = state
        .document_mut()
        .materialize()
        .map_err(|error| AgentError {
            kind: AgentErrorKind::Internal,
            message: format!("failed to materialize project document: {error}"),
            path: None,
            entity: Some("project_document".to_string()),
            retryable: true,
        })?;

    Ok(observe_pipeline(
        &snapshot.pipeline,
        Some(&snapshot.editor_graph),
        options,
    ))
}

/// Convert the current pipeline/viewmodel state into a bounded agent observation.
pub fn observe_pipeline(
    pipeline: &Pipeline,
    editor_graph: Option<&EditorGraph>,
    options: &AgentObservationOptions,
) -> AgentObservation {
    let selected_node_id = pipeline
        .selected_node_id
        .as_ref()
        .filter(|id| pipeline.get_node_by_id(id).is_some())
        .cloned();
    let graph = observe_graph(pipeline, editor_graph, options.max_graph_nodes);
    let pipeline_observation = observe_pipeline_summary(pipeline);
    let latest_validation = observe_validation(pipeline);
    let mut available_actions = options.policy.available_actions();
    constrain_actions_for_state(&mut available_actions, pipeline);

    let selected_node = selected_node_id
        .as_ref()
        .and_then(|id| selected_node_observation(pipeline, id));
    let omitted_nodes = pipeline
        .node_count()
        .saturating_sub(saturating_u32(graph.nodes.len()));
    assert!(graph.node_count >= saturating_u32(graph.nodes.len()));
    assert_eq!(pipeline_observation.node_count, graph.node_count);
    AgentObservation {
        session: AgentSessionObservation {
            session_id: options.project.as_ref().map(|project| project.id.clone()),
            revision: options
                .project
                .as_ref()
                .and_then(|project| project.revision.clone()),
            command_watermark: None,
            dirty: pipeline_observation.dirty_node_count > 0,
            summary: pipeline_observation.summary.clone(),
            omitted: AgentObservationOmitted {
                graph_nodes: omitted_nodes,
                audit_events: 0,
                artifacts: 0,
                bytes: 0,
            },
        },
        project: options.project.clone(),
        selected_node_id,
        selected_node,
        graph,
        pipeline: pipeline_observation,
        latest_validation,
        latest_run: observe_run(pipeline),
        available_actions,
        denied_actions: denied_actions(&options.policy),
        policy: options.policy.clone(),
        audit: empty_audit_observation(),
        event_cursor: Some(AgentEventCursor {
            next_sequence: 0,
            has_more: false,
        }),
    }
}

fn observe_graph(
    pipeline: &Pipeline,
    editor_graph: Option<&EditorGraph>,
    max_graph_nodes: u32,
) -> GraphObservation {
    let max_nodes = match usize::try_from(max_graph_nodes) {
        Ok(max_nodes) => max_nodes,
        Err(_) => pipeline.pipeline.len(),
    };
    let mut nodes = pipeline
        .pipeline
        .iter()
        .map(node_observation)
        .collect::<Vec<_>>();
    assert_eq!(nodes.len(), pipeline.pipeline.len());
    nodes.sort_by_key(|node| node.id.clone());
    nodes.truncate(max_nodes);
    assert!(nodes.len() <= max_nodes);

    GraphObservation {
        node_count: pipeline.node_count(),
        edge_count: editor_graph
            .map(|graph| saturating_u64_to_u32(graph.edge_count()))
            .unwrap_or(0),
        nodes,
    }
}

fn node_observation(node: &seaglass_types::pipeline::node::Node) -> NodeObservation {
    NodeObservation {
        id: node.id.to_string(),
        name: if node.name.is_empty() {
            None
        } else {
            Some(node.name.clone())
        },
        kind: node
            .transformations
            .first()
            .map(|transformation| transformation.type_name.as_str().to_string()),
        transformation_count: saturating_u32(node.transformations.len()),
        validation_count: saturating_u32(node.validations.len()),
    }
}

fn observe_pipeline_summary(pipeline: &Pipeline) -> PipelineObservation {
    let dirty_node_count = pipeline.pipeline.iter().filter(|node| node.dirty).count();
    let node_count = pipeline.node_count();
    let summary = if node_count == 0 {
        Some("empty pipeline".to_string())
    } else {
        Some(format!(
            "{node_count} node(s), {dirty_node_count} dirty node(s)"
        ))
    };

    PipelineObservation {
        node_count,
        dirty_node_count: saturating_u32(dirty_node_count),
        has_input_data: pipeline.file_loaded,
        summary,
    }
}

fn observe_validation(pipeline: &Pipeline) -> Option<ValidationObservation> {
    let is_validation_state_present = pipeline
        .pipeline
        .iter()
        .any(|node| node.validation_report.is_some());
    if !is_validation_state_present {
        return None;
    }

    let validation_data = pipeline.get_merged_validation_report();
    let error_count = saturating_u32(validation_data.errors.len());
    let warning_count = saturating_u32(validation_data.warnings.len());
    assert!(is_validation_state_present);
    assert_eq!(error_count, saturating_u32(validation_data.errors.len()));
    let status = match (error_count, warning_count) {
        (0, 0) => ValidationStatus::Passed,
        (0, _) => ValidationStatus::Warning,
        _ => ValidationStatus::Failed,
    };

    Some(ValidationObservation {
        status,
        error_count,
        warning_count,
        summary: Some(format!(
            "{error_count} error(s), {warning_count} warning(s)"
        )),
    })
}

struct RunObservationScan {
    has_running_node: bool,
    has_successful_node: bool,
    errors: Vec<(String, String)>,
    artifacts: Vec<AgentArtifactObservation>,
}

fn observe_run(pipeline: &Pipeline) -> Option<RunObservation> {
    let scan = scan_run_observation(pipeline);
    if scan.is_empty() {
        return None;
    }

    assert!(scan.artifacts.len() <= pipeline.pipeline.len().saturating_mul(2));
    assert!(scan.errors.len() <= pipeline.pipeline.len());
    Some(run_observation_from_scan(pipeline, scan))
}

fn scan_run_observation(pipeline: &Pipeline) -> RunObservationScan {
    use seaglass_types::pipeline::NodeExecutionState;

    let mut scan = RunObservationScan {
        has_running_node: false,
        has_successful_node: false,
        errors: Vec::with_capacity(pipeline.pipeline.len()),
        artifacts: Vec::with_capacity(pipeline.pipeline.len().saturating_mul(2)),
    };
    assert!(scan.errors.capacity() >= pipeline.pipeline.len());
    assert!(scan.artifacts.capacity() >= pipeline.pipeline.len());
    for node in &pipeline.pipeline {
        match &node.execution_state {
            NodeExecutionState::Running => scan.has_running_node = true,
            NodeExecutionState::Completed | NodeExecutionState::Cached => {
                scan.has_successful_node = true;
            }
            NodeExecutionState::Error(message) => {
                scan.errors.push((node.id.to_string(), message.clone()));
            }
            NodeExecutionState::Idle => {}
        }
        push_node_artifacts(&mut scan.artifacts, node);
    }
    scan
}

fn push_node_artifacts(
    artifacts: &mut Vec<AgentArtifactObservation>,
    node: &seaglass_types::pipeline::node::Node,
) {
    assert!(artifacts.capacity() >= artifacts.len());
    if let Some(df) = &node.output_df {
        artifacts.push(AgentArtifactObservation {
            handle: format!("latest:{}:output", node.id),
            kind: "node_output".to_string(),
            summary: Some(format!("output dataframe for node '{}'", node.id)),
            node_id: Some(node.id.to_string()),
            mime_type: Some("application/vnd.seaglass.dataframe+json".to_string()),
            row_count: Some(df.height() as u64),
            byte_count: None,
        });
    }
    if let Some(df) = &node.split_unmatched_df {
        artifacts.push(AgentArtifactObservation {
            handle: format!("latest:{}:split_unmatched", node.id),
            kind: "node_split_unmatched".to_string(),
            summary: Some(format!("unmatched split dataframe for node '{}'", node.id)),
            node_id: Some(node.id.to_string()),
            mime_type: Some("application/vnd.seaglass.dataframe+json".to_string()),
            row_count: Some(df.height() as u64),
            byte_count: None,
        });
    }
}

impl RunObservationScan {
    fn is_empty(&self) -> bool {
        let has_run_state = self.has_running_node || self.has_successful_node;
        if has_run_state {
            return false;
        }
        if !self.errors.is_empty() {
            return false;
        }
        self.artifacts.is_empty()
    }
}

fn run_observation_from_scan(pipeline: &Pipeline, scan: RunObservationScan) -> RunObservation {
    assert!(scan.artifacts.len() <= pipeline.pipeline.len().saturating_mul(2));
    assert!(scan.errors.len() <= pipeline.pipeline.len());
    let status = if scan.has_running_node {
        RunStatus::Running
    } else if scan.errors.is_empty() {
        RunStatus::Succeeded
    } else {
        RunStatus::Failed
    };
    let total = pipeline.pipeline.len();
    let error_count = scan.errors.len();
    let mut artifacts = scan.artifacts;
    artifacts.sort_by_key(|artifact| artifact.handle.clone());
    let artifact_count = saturating_u32(artifacts.len());
    let summary = run_summary(
        status,
        RunSummaryCounts {
            total,
            errors: error_count,
            artifacts: artifact_count,
        },
    );
    RunObservation {
        status,
        run_id: None,
        summary,
        scope: None,
        progress: Some(run_progress(pipeline, total)),
        artifact_count,
        artifacts,
    }
}

struct RunSummaryCounts {
    total: usize,
    errors: usize,
    artifacts: u32,
}

fn run_summary(status: RunStatus, counts: RunSummaryCounts) -> Option<String> {
    match status {
        RunStatus::Running => Some("pipeline run in progress".to_string()),
        RunStatus::Succeeded => Some(format!(
            "pipeline run succeeded across {} node(s); {} artifact(s) available",
            counts.total, counts.artifacts
        )),
        RunStatus::Failed => Some(format!(
            "pipeline run failed on {} node(s); {} artifact(s) available",
            counts.errors, counts.artifacts
        )),
        RunStatus::NotStarted | RunStatus::Cancelled => None,
    }
}

fn run_progress(pipeline: &Pipeline, total: usize) -> AgentRunProgress {
    AgentRunProgress {
        completed_nodes: saturating_u32(
            pipeline
                .pipeline
                .iter()
                .filter(|node| {
                    matches!(
                        node.execution_state,
                        seaglass_types::pipeline::NodeExecutionState::Completed
                            | seaglass_types::pipeline::NodeExecutionState::Cached
                    )
                })
                .count(),
        ),
        total_nodes: saturating_u32(total),
        current_node_id: pipeline
            .pipeline
            .iter()
            .filter(|node| {
                matches!(
                    node.execution_state,
                    seaglass_types::pipeline::NodeExecutionState::Running
                )
            })
            .map(|node| &node.id)
            .min()
            .map(ToString::to_string),
    }
}
fn selected_node_observation(
    pipeline: &Pipeline,
    selected_node_id: &str,
) -> Option<SelectedNodeObservation> {
    pipeline
        .pipeline
        .iter()
        .find(|node| node.id == selected_node_id)
        .map(|node| {
            let artifact_handle = node
                .output_df
                .as_ref()
                .map(|_| format!("latest:{}:output", node.id));
            SelectedNodeObservation {
                node: Some(node_observation(node)),
                input_artifacts: Vec::new(),
                output_artifacts: artifact_handle.into_iter().collect(),
                upstream_node_ids: Vec::new(),
                downstream_node_ids: Vec::new(),
                latest_execution_state: Some(format!("{:?}", node.execution_state)),
            }
        })
}

fn denied_actions(policy: &AgentPolicy) -> Vec<AgentDeniedAction> {
    let profile = policy.trust_profile();
    let denied = [
        (AgentActionKind::PreviewPatch, AgentPermission::PreviewPatch),
        (AgentActionKind::AddNode, AgentPermission::Edit),
        (AgentActionKind::RunPipeline, AgentPermission::RunPipeline),
        (
            AgentActionKind::ReadArtifacts,
            AgentPermission::ReadArtifacts,
        ),
    ]
    .into_iter()
    .filter(|(_, permission)| !policy.allows(*permission))
    .map(|(kind, permission)| AgentDeniedAction {
        kind,
        permission,
        reason: format!(
            "current {:?} profile does not allow {:?}",
            profile, permission
        ),
        trust_profile: profile,
    })
    .collect::<Vec<_>>();
    assert!(denied.len() <= 4);
    assert!(denied
        .iter()
        .all(|action| !policy.allows(action.permission)));
    denied
}

fn constrain_actions_for_state(actions: &mut Vec<AgentAvailableAction>, pipeline: &Pipeline) {
    if pipeline.node_count() == 0 {
        for action in actions {
            match action.kind {
                AgentActionKind::SelectNode
                | AgentActionKind::DeleteNode
                | AgentActionKind::MoveNode
                | AgentActionKind::ConnectNodes
                | AgentActionKind::UpdateTransformation
                | AgentActionKind::AddValidation => {
                    action.reason = Some("no pipeline nodes are available".to_string());
                }
                _ => {}
            }
        }
    }
}

fn saturating_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(count) => count,
        Err(_) => 0,
    }
}

fn saturating_u64_to_u32(value: u64) -> u32 {
    match u32::try_from(value) {
        Ok(count) => count,
        Err(_) => u32::MAX,
    }
}

fn empty_audit_observation() -> AuditObservation {
    AuditObservation {
        recent_events: Vec::new(),
        has_more: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state_access::StateAccess;
    use polars::df;
    use seaglass_agent_session::model_owner::{plan_from_observation, AgentRunRequest};
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
    use seaglass_types::pipeline::node::Node;
    use seaglass_types::pipeline::transformation::Transformation;
    use seaglass_types::pipeline::NodeExecutionState;

    #[test]
    fn observes_empty_pipeline_as_bounded_read_only_snapshot() {
        let pipeline = Pipeline::new();
        let observation = observe_pipeline(&pipeline, None, &AgentObservationOptions::default());

        assert_eq!(observation.pipeline.node_count, 0);
        assert_eq!(observation.pipeline.dirty_node_count, 0);
        assert_eq!(observation.graph.node_count, 0);
        assert_eq!(observation.graph.edge_count, 0);
        assert_eq!(observation.graph.nodes.len(), 0);
        assert_eq!(observation.selected_node_id, None);
        assert_eq!(observation.latest_validation, None);
        assert_eq!(observation.policy, AgentPolicy::read_only());
    }

    #[test]
    fn observes_pipeline_nodes_selection_and_validation_counts() {
        let mut node = Node::new(
            ("node_a").try_into().expect("valid fixture ID"),
            "Normalize A",
        );
        node.add_transformation(Transformation::new("trim", "a", "trim a"));
        node.dirty = true;

        let mut pipeline = Pipeline::with_nodes(vec![node]);
        assert!(pipeline.select_node("node_a"));
        let graph = EditorGraph::try_from_pipeline(&pipeline).expect("observed graph projects");
        let observation =
            observe_pipeline(&pipeline, Some(&graph), &AgentObservationOptions::default());

        assert_eq!(observation.selected_node_id.as_deref(), Some("node_a"));
        assert_eq!(observation.pipeline.node_count, 1);
        assert_eq!(observation.pipeline.dirty_node_count, 1);
        assert_eq!(observation.graph.node_count, 1);
        assert_eq!(observation.graph.nodes.len(), 1);
        assert_eq!(observation.graph.nodes[0].id, "node_a");
        assert_eq!(
            observation.graph.nodes[0].name.as_deref(),
            Some("Normalize A")
        );
        assert_eq!(observation.graph.nodes[0].kind.as_deref(), Some("trim"));
        assert_eq!(observation.graph.nodes[0].transformation_count, 1);
    }

    #[test]
    fn observes_latest_run_status_and_artifact_handles() {
        let mut completed = Node::new(("node_a").try_into().expect("valid fixture ID"), "Node A");
        completed.execution_state = NodeExecutionState::Completed;
        completed.output_df = Some(
            df!("value" => &[1i32, 2])
                .expect("dataframe fixture")
                .into_shared(),
        );

        let mut failed = Node::new(("node_b").try_into().expect("valid fixture ID"), "Node B");
        failed.execution_state = NodeExecutionState::Error("boom".to_string());

        let pipeline = Pipeline::with_nodes(vec![completed, failed]);
        let observation = observe_pipeline(&pipeline, None, &AgentObservationOptions::default());
        let run = observation.latest_run.expect("run observation");

        assert_eq!(run.status, RunStatus::Failed);
        assert_eq!(run.artifact_count, 1);
        assert_eq!(run.artifacts.len(), 1);
        assert_eq!(run.artifacts[0].handle, "latest:node_a:output");
        assert_eq!(run.artifacts[0].kind, "node_output");
        assert_eq!(run.artifacts[0].node_id.as_deref(), Some("node_a"));
        assert!(run
            .summary
            .as_deref()
            .expect("summary")
            .contains("failed on 1 node"));
    }

    #[test]
    fn observes_running_status_without_artifacts() {
        let mut node = Node::new(("node_a").try_into().expect("valid fixture ID"), "Node A");
        node.execution_state = NodeExecutionState::Running;

        let pipeline = Pipeline::with_nodes(vec![node]);
        let observation = observe_pipeline(&pipeline, None, &AgentObservationOptions::default());
        let run = observation.latest_run.expect("run observation");

        assert_eq!(run.status, RunStatus::Running);
        assert_eq!(run.artifact_count, 0);
        assert!(run.artifacts.is_empty());
    }

    #[test]
    fn document_adapter_observes_without_writing_pipeline_state() {
        let node = Node::new(("node_a").try_into().expect("valid fixture ID"), "Input A");
        let pipeline = Pipeline::with_nodes(vec![node]);
        let mut state = DocumentStateAccess::from_pipeline(pipeline)
            .expect("document state should materialize");

        let before = state.read().node_count();
        let observation = observe_agent_session(&mut state, &AgentObservationOptions::default())
            .expect("document observation materializes");
        let after = state.read().node_count();

        assert_eq!(before, after);
        assert_eq!(observation.pipeline.node_count, 1);
        assert_eq!(observation.graph.node_count, 1);
    }

    #[test]
    fn observation_respects_node_limit_but_preserves_total_count() {
        let nodes: Vec<_> = (0..3)
            .map(|index| {
                Node::new(
                    format!("node_{index}")
                        .try_into()
                        .expect("valid fixture ID"),
                    format!("Node {index}"),
                )
            })
            .collect();
        let pipeline = Pipeline::with_nodes(nodes);
        let options = AgentObservationOptions {
            max_graph_nodes: 2,
            ..AgentObservationOptions::default()
        };

        let observation = observe_pipeline(&pipeline, None, &options);

        assert_eq!(observation.graph.node_count, 3);
        assert_eq!(observation.graph.nodes.len(), 2);
    }

    #[test]
    fn observation_orders_graph_nodes_before_bounded_serialization() {
        let pipeline = Pipeline::with_nodes(vec![
            Node::new("node_z".try_into().expect("valid fixture ID"), "Node Z"),
            Node::new("node_a".try_into().expect("valid fixture ID"), "Node A"),
            Node::new("node_m".try_into().expect("valid fixture ID"), "Node M"),
        ]);
        let options = AgentObservationOptions {
            max_graph_nodes: 2,
            ..AgentObservationOptions::default()
        };

        let observation = observe_pipeline(&pipeline, None, &options);
        let node_ids = observation
            .graph
            .nodes
            .iter()
            .map(|node| node.id.as_str())
            .collect::<Vec<_>>();
        let node_json = serde_json::to_string(&observation.graph.nodes).expect("graph nodes JSON");

        assert_eq!(node_ids, vec!["node_a", "node_m"]);
        assert!(
            node_json.find("node_a").expect("node_a serialized")
                < node_json.find("node_m").expect("node_m serialized")
        );
        assert!(!node_json.contains("node_z"));
    }

    #[test]
    fn observation_orders_run_artifacts_and_current_node_by_stable_id() {
        let mut zeta = Node::new(("node_z").try_into().expect("valid fixture ID"), "Node Z");
        zeta.execution_state = NodeExecutionState::Running;
        zeta.output_df = Some(
            df!("value" => &[3i32])
                .expect("zeta dataframe fixture")
                .into_shared(),
        );

        let mut alpha = Node::new(("node_a").try_into().expect("valid fixture ID"), "Node A");
        alpha.execution_state = NodeExecutionState::Running;
        alpha.output_df = Some(
            df!("value" => &[1i32, 2])
                .expect("alpha dataframe fixture")
                .into_shared(),
        );

        let pipeline = Pipeline::with_nodes(vec![zeta, alpha]);
        let observation = observe_pipeline(&pipeline, None, &AgentObservationOptions::default());
        let run = observation.latest_run.expect("run observation");
        let artifact_handles = run
            .artifacts
            .iter()
            .map(|artifact| artifact.handle.as_str())
            .collect::<Vec<_>>();
        let plan = plan_from_observation(
            &AgentObservation {
                latest_run: Some(run.clone()),
                ..observation
            },
            AgentRunRequest::default(),
        );

        assert_eq!(
            run.progress.expect("progress").current_node_id.as_deref(),
            Some("node_a")
        );
        assert_eq!(
            artifact_handles,
            vec!["latest:node_a:output", "latest:node_z:output"]
        );
        assert_eq!(
            plan.affected_node_ids,
            vec!["node_a".to_string(), "node_z".to_string()]
        );
        assert_eq!(
            plan.expected_artifact_handles,
            vec![
                "latest:node_a:output".to_string(),
                "latest:node_z:output".to_string()
            ]
        );
    }
}
