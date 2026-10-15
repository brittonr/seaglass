/// Bounded session observation for agent reasoning.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentObservation {
    #[serde(default = "default_session_observation")]
    pub session: AgentSessionObservation,
    pub project: Option<ProjectObservation>,
    pub selected_node_id: Option<String>,
    #[serde(default = "default_none")]
    pub selected_node: Option<SelectedNodeObservation>,
    pub graph: GraphObservation,
    pub pipeline: PipelineObservation,
    pub latest_validation: Option<ValidationObservation>,
    pub latest_run: Option<RunObservation>,
    pub available_actions: Vec<AgentAvailableAction>,
    #[serde(default = "default_vec")]
    pub denied_actions: Vec<AgentDeniedAction>,
    pub policy: AgentPolicy,
    pub audit: AuditObservation,
    #[serde(default = "default_none")]
    pub event_cursor: Option<AgentEventCursor>,
}

/// Diff-friendly top-level session metadata.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentSessionObservation {
    pub session_id: Option<String>,
    pub revision: Option<String>,
    pub command_watermark: Option<String>,
    pub dirty: bool,
    pub summary: Option<String>,
    pub omitted: AgentObservationOmitted,
}

/// Counts omitted from bounded observations.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentObservationOmitted {
    pub graph_nodes: u32,
    pub audit_events: u32,
    pub artifacts: u32,
    pub bytes: u64,
}

/// Selected-node detail optimized for agent workflows.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SelectedNodeObservation {
    pub node: Option<NodeObservation>,
    pub input_artifacts: Vec<String>,
    pub output_artifacts: Vec<String>,
    pub upstream_node_ids: Vec<String>,
    pub downstream_node_ids: Vec<String>,
    pub latest_execution_state: Option<String>,
}

/// Action that exists in the protocol but is denied by current policy/state.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentDeniedAction {
    pub kind: AgentActionKind,
    pub permission: AgentPermission,
    pub reason: String,
    pub trust_profile: AgentTrustProfile,
}

/// Cursor for incremental event consumption.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentEventCursor {
    pub next_sequence: u64,
    pub has_more: bool,
}

/// Project-level observation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectObservation {
    pub id: String,
    pub name: Option<String>,
    pub revision: Option<String>,
}

/// Bounded graph observation.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GraphObservation {
    pub node_count: u32,
    pub edge_count: u32,
    pub nodes: Vec<NodeObservation>,
}

/// Bounded node observation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NodeObservation {
    pub id: String,
    pub name: Option<String>,
    pub kind: Option<String>,
    pub transformation_count: u32,
    pub validation_count: u32,
}

/// Bounded pipeline observation.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PipelineObservation {
    pub node_count: u32,
    pub dirty_node_count: u32,
    pub has_input_data: bool,
    pub summary: Option<String>,
}

/// Bounded validation observation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ValidationObservation {
    pub status: ValidationStatus,
    pub error_count: u32,
    pub warning_count: u32,
    pub summary: Option<String>,
}

/// Validation status visible to agents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ValidationStatus {
    NotRun,
    Passed,
    Warning,
    Failed,
}

/// Bounded run observation.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RunObservation {
    pub status: RunStatus,
    pub run_id: Option<String>,
    pub summary: Option<String>,
    #[serde(default = "default_none")]
    pub scope: Option<AgentRunScope>,
    #[serde(default = "default_none")]
    pub progress: Option<AgentRunProgress>,
    pub artifact_count: u32,
    /// Stable handles for bounded run artifacts; full contents require explicit retrieval.
    #[serde(default = "default_vec")]
    pub artifacts: Vec<AgentArtifactObservation>,
}

/// Scoped run target for agent orchestration.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum AgentRunScope {
    #[default]
    FullPipeline,
    SelectedNode,
    Node {
        node_id: String,
    },
    Upstream {
        node_id: String,
    },
    Downstream {
        node_id: String,
    },
    ValidationOnly,
}
