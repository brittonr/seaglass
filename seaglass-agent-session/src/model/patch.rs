// Patch planning and validation retain product authority after extraction review.
// r[verify seaglass.change_admission_extraction.alignment]
// r[verify seaglass.change_admission_extraction.alignment.scenario.lossless]
// r[verify seaglass.change_admission_extraction.alignment.scenario.lossy]
// r[impl seaglass.change_admission_extraction.boundary]
// r[verify seaglass.change_admission_extraction.boundary.scenario.admit]
// r[verify seaglass.change_admission_extraction.boundary.scenario.deny]
// r[verify seaglass.change_admission_extraction.pilot]
// r[verify seaglass.change_admission_extraction.pilot.scenario.accepted]
// r[verify seaglass.change_admission_extraction.pilot.scenario.rejected]
// r[verify seaglass.change_admission_extraction.publication]
// r[verify seaglass.change_admission_extraction.publication.scenario.blocked]
// r[verify seaglass.change_admission_extraction.publication.scenario.non-claim]

/// Key/value parameter for agent-provided specs.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentParameter {
    pub key: String,
    pub value: String,
}

/// Agent-proposed patch containing semantic commands.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentPatch {
    pub summary: String,
    #[serde(default = "default_none")]
    pub base_revision: Option<String>,
    pub commands: Vec<AgentCommand>,
}

impl AgentPatch {
    /// Validate patch shape and commands.
    pub fn validate(&self) -> AgentResult<()> {
        require_non_empty(RequiredText {
            path: "patch.summary",
            value: &self.summary,
        })?;
        if self.commands.is_empty() {
            return Err(AgentError::validation(
                "patch must include at least one command",
                Some("commands"),
            ));
        }
        for command in &self.commands {
            command.validate()?;
        }
        Ok(())
    }

    /// Validate patch commands against known session state.
    pub fn validate_with_context(&self, context: &AgentValidationContext) -> AgentResult<()> {
        require_non_empty(RequiredText {
            path: "patch.summary",
            value: &self.summary,
        })?;
        if self.commands.is_empty() {
            return Err(AgentError::validation(
                "patch must include at least one command",
                Some("commands"),
            ));
        }
        let mut seen_new_nodes = std::collections::BTreeSet::new();
        for command in &self.commands {
            command.validate_with_context(context)?;
            if let AgentCommand::AddNode { node } = command {
                if !seen_new_nodes.insert(node.id.clone()) {
                    return Err(AgentError::validation(
                        format!("node '{}' is added more than once", node.id),
                        Some("commands"),
                    ));
                }
            }
        }
        Ok(())
    }
}

/// Preview result for an agent patch.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentPatchPreview {
    pub patch_id: AgentPatchId,
    pub summary: String,
    pub changed_entities: Vec<AgentChangedEntity>,
    #[serde(default = "default_vec")]
    pub semantic_diffs: Vec<AgentSemanticDiff>,
    pub validation: Option<ValidationObservation>,
    pub execution_impact: Option<String>,
    #[serde(default = "default_vec")]
    pub expected_artifact_changes: Vec<String>,
    #[serde(default = "default_none")]
    pub base_revision: Option<String>,
    #[serde(default = "default_none")]
    pub conflict: Option<AgentPatchConflict>,
    pub blocking_errors: Vec<AgentError>,
}

/// Semantic before/after diff for a patch preview.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentSemanticDiff {
    pub entity_type: String,
    pub entity_id: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// Conflict metadata for stale patch previews.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentPatchConflict {
    pub current_revision: Option<String>,
    pub required_base_revision: Option<String>,
    pub repreview_required: bool,
    pub message: String,
}

/// Entity changed by a patch.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentChangedEntity {
    pub entity_type: String,
    pub entity_id: String,
    pub change: String,
}

/// Agent transaction state.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentTransaction {
    pub transaction_id: AgentTransactionId,
    pub patches: Vec<AgentPatchId>,
    pub state: AgentTransactionState,
}

/// Lifecycle state for an agent transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AgentTransactionState {
    Open,
    Previewed,
    Committed,
    Discarded,
    RolledBack,
}

/// Event emitted by an agent host.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentEvent {
    pub kind: AgentEventKind,
    pub message: String,
    pub affected_entities: Vec<AgentChangedEntity>,
    #[serde(default = "default_none")]
    pub sequence: Option<u64>,
    #[serde(default = "default_none")]
    pub revision: Option<String>,
}

/// Event kind emitted by an agent host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AgentEventKind {
    Observed,
    CommandApplied,
    PatchPreviewed,
    PatchCommitted,
    PatchDiscarded,
    TransactionRolledBack,
    ValidationRun,
    PipelineRun,
    SelectionChanged,
    GraphChanged,
    ArtifactProduced,
    Denied,
    Failed,
}

/// Transport-neutral event emitted for reactive agent sessions.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentSessionEvent {
    pub sequence: u64,
    pub revision: Option<String>,
    pub kind: AgentEventKind,
    pub summary: String,
    pub affected_entities: Vec<AgentChangedEntity>,
    pub resource_handles: Vec<String>,
}

/// Context used for structural validation against a session snapshot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgentValidationContext {
    existing_node_ids: std::collections::BTreeSet<String>,
    transformation_counts: std::collections::BTreeMap<String, u32>,
}

impl AgentValidationContext {
    /// Create a context from existing node IDs.
    pub fn new<I, S>(node_ids: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            existing_node_ids: node_ids.into_iter().map(Into::into).collect(),
            transformation_counts: std::collections::BTreeMap::new(),
        }
    }

    /// Create a context from node IDs and per-node transformation counts.
    pub fn with_transformation_counts<I, S, C, N>(node_ids: I, transformation_counts: C) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
        C: IntoIterator<Item = (N, u32)>,
        N: Into<String>,
    {
        Self {
            existing_node_ids: node_ids.into_iter().map(Into::into).collect(),
            transformation_counts: transformation_counts
                .into_iter()
                .map(|(node_id, count)| (node_id.into(), count))
                .collect(),
        }
    }

    /// Require an existing node ID.
    pub fn require_existing_node(&self, node_id: &str) -> AgentResult<()> {
        let admitted_node_id = AgentNodeId::parse(AgentNodeIdInput { path: "node_id", value: node_id })?;
        if self.existing_node_ids.contains(admitted_node_id.as_str()) {
            return Ok(());
        }
        Err(AgentError::validation(
            format!("node '{admitted_node_id}' does not exist"),
            Some("node_id"),
        ))
    }

    /// Require a new node ID.
    pub fn require_new_node(&self, node_id: &str) -> AgentResult<()> {
        let admitted_node_id = AgentNodeId::parse(AgentNodeIdInput { path: "node.id", value: node_id })?;
        if self.existing_node_ids.contains(admitted_node_id.as_str()) {
            return Err(AgentError::validation(
                format!("node '{admitted_node_id}' already exists"),
                Some("node.id"),
            ));
        }
        Ok(())
    }

    /// Require a transformation index to exist for a known node when counts are available.
    pub fn require_transformation_index(&self, node_id: &str, index: u32) -> AgentResult<()> {
        let admitted_node_id = AgentNodeId::parse(AgentNodeIdInput { path: "node_id", value: node_id })?;
        let Some(count) = self.transformation_counts.get(admitted_node_id.as_str()) else {
            return Ok(());
        };
        if index < *count {
            return Ok(());
        }
        Err(AgentError::validation(
            format!(
                "transformation index {index} is out of range for node '{admitted_node_id}' with {count} transformations"
            ),
            Some("transformation_index"),
        ))
    }
}
