/// Run request used by MCP and native RPC.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentRunRequest {
    #[serde(default = "default_run_scope")]
    pub scope: AgentRunScope,
    #[serde(default = "default_false")]
    pub dry_run: bool,
}

impl Default for AgentRunRequest {
    fn default() -> Self {
        Self {
            scope: AgentRunScope::FullPipeline,
            dry_run: false,
        }
    }
}

/// Dry-run execution plan returned before scoped execution.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentRunPlan {
    pub request: AgentRunRequest,
    pub affected_node_ids: Vec<String>,
    pub skipped_node_ids: Vec<String>,
    pub expected_artifact_handles: Vec<String>,
    pub blocking_errors: Vec<AgentError>,
    pub summary: Option<String>,
}

/// Bounded run progress.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentRunProgress {
    pub completed_nodes: u32,
    pub total_nodes: u32,
    pub current_node_id: Option<String>,
}

/// Bounded artifact metadata visible to agents.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentArtifactObservation {
    pub handle: String,
    pub kind: String,
    pub summary: Option<String>,
    pub node_id: Option<String>,
    #[serde(default = "default_none")]
    pub mime_type: Option<String>,
    #[serde(default = "default_none")]
    pub row_count: Option<u64>,
    #[serde(default = "default_none")]
    pub byte_count: Option<u64>,
}

/// Artifact query mode for bounded MCP/RPC reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentArtifactQueryMode {
    #[default]
    Metadata,
    Schema,
    Sample,
    Stats,
    ValidationFindings,
    Page,
    FullBounded,
}

impl AgentArtifactQueryMode {
    /// Return whether this mode reads serialized row content.
    pub const fn reads_rows(self) -> bool {
        matches!(self, Self::Sample | Self::Page | Self::FullBounded)
    }
}

/// Bounded artifact query.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentArtifactQuery {
    pub handles: Vec<String>,
    #[serde(default = "default_artifact_query_mode")]
    pub mode: AgentArtifactQueryMode,
    #[serde(default = "default_artifact_row_limit", rename = "row_limit")]
    pub maximum_row_count: u32,
    #[serde(default = "default_artifact_byte_limit", rename = "byte_limit")]
    pub byte_limit_bytes: u64,
    #[serde(default = "default_none")]
    pub cursor: Option<String>,
}

impl Default for AgentArtifactQuery {
    fn default() -> Self {
        Self {
            handles: Vec::new(),
            mode: AgentArtifactQueryMode::Metadata,
            maximum_row_count: default_artifact_row_limit(),
            byte_limit_bytes: default_artifact_byte_limit(),
            cursor: None,
        }
    }
}

/// Artifact query facts after transport-neutral validation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedAgentArtifactQuery {
    handles: Vec<String>,
    mode: AgentArtifactQueryMode,
    maximum_row_count: u32,
    byte_limit_bytes: u64,
    page_index: u64,
}

impl ValidatedAgentArtifactQuery {
    /// Validated artifact handles in caller order.
    pub fn handles(&self) -> &[String] {
        &self.handles
    }

    /// Validated query mode.
    pub const fn mode(&self) -> AgentArtifactQueryMode {
        self.mode
    }

    /// Validated nonzero row limit.
    pub const fn row_limit(&self) -> u32 {
        self.maximum_row_count
    }

    /// Validated nonzero aggregate row-content byte limit.
    pub const fn byte_limit(&self) -> u64 {
        self.byte_limit_bytes
    }

    /// Validated page index, or zero when the cursor is absent.
    pub const fn page_index(&self) -> u64 {
        self.page_index
    }
}

impl AgentArtifactQuery {
    /// Validate all caller-owned artifact query facts.
    // r[impl mcp-integration.agent-artifact-query-contract-completion]
    // r[impl mcp-integration.agent-artifact-query-contract-completion.scenario.canonical-query]
    // r[impl mcp-integration.agent-artifact-query-contract-completion.scenario.cursor]
    pub fn validate(&self) -> AgentResult<ValidatedAgentArtifactQuery> {
        if self.maximum_row_count == 0 {
            return Err(AgentError::validation(
                "artifact query row_limit must be greater than zero",
                Some("row_limit"),
            ));
        }
        if self.byte_limit_bytes == 0 {
            return Err(AgentError::validation(
                "artifact query byte_limit must be greater than zero",
                Some("byte_limit"),
            ));
        }
        if self.handles.iter().any(|handle| handle.is_empty()) {
            return Err(AgentError::validation(
                "artifact query handles must not contain an empty value",
                Some("handles"),
            ));
        }
        if self.cursor.is_some() && !self.mode.reads_rows() {
            return Err(AgentError::validation(
                "artifact query cursor requires a row-reading mode",
                Some("cursor"),
            ));
        }
        let page_index = self
            .cursor
            .as_deref()
            .map(parse_artifact_page_cursor)
            .transpose()?
            .unwrap_or_default();
        Ok(ValidatedAgentArtifactQuery {
            handles: self.handles.clone(),
            mode: self.mode,
            maximum_row_count: self.maximum_row_count,
            byte_limit_bytes: self.byte_limit_bytes,
            page_index,
        })
    }

    /// Compatibility validator for callers that do not need checked facts.
    pub fn validate_bounds(&self) -> AgentResult<()> {
        self.validate().map(|_| ())
    }
}

fn parse_artifact_page_cursor(cursor: &str) -> AgentResult<u64> {
    require_decimal_cursor(cursor)?;
    let page_index = cursor.parse::<u64>().map_err(|error| {
        AgentError::validation(
            format!("artifact query cursor is out of range: {error}"),
            Some("cursor"),
        )
    })?;
    require_canonical_cursor(cursor, page_index)?;
    Ok(page_index)
}

fn require_decimal_cursor(cursor: &str) -> AgentResult<()> {
    if cursor.is_empty() || !cursor.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(AgentError::validation(
            "artifact query cursor must be canonical unsigned decimal text",
            Some("cursor"),
        ));
    }
    Ok(())
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "canonical cursor validation formats owned decimal text through non-const APIs"
    )
)]
fn require_canonical_cursor(cursor: &str, page_index: u64) -> AgentResult<()> {
    if page_index.to_string() != cursor {
        return Err(AgentError::validation(
            "artifact query cursor must not contain signs, whitespace, or leading zeroes",
            Some("cursor"),
        ));
    }
    Ok(())
}

const DEFAULT_ARTIFACT_ROW_LIMIT: u32 = 20;
const DEFAULT_ARTIFACT_BYTE_LIMIT_BYTES: u64 = 65_536;

const fn default_artifact_row_limit() -> u32 {
    DEFAULT_ARTIFACT_ROW_LIMIT
}
const fn default_artifact_byte_limit() -> u64 {
    DEFAULT_ARTIFACT_BYTE_LIMIT_BYTES
}

include!("run/payload.rs");
/// Pipeline run status visible to agents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RunStatus {
    NotStarted,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

/// Bounded audit observation.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AuditObservation {
    pub recent_events: Vec<AgentEventSummary>,
    pub has_more: bool,
}

/// Compact event summary for observation payloads.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentEventSummary {
    pub kind: AgentEventKind,
    pub message: String,
}
