/// Schema column returned by artifact sampling.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AgentArtifactColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: Option<bool>,
}

/// Column statistic returned by artifact sampling.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentArtifactColumnStats {
    pub column: String,
    pub null_count: Option<u64>,
    pub distinct_count: Option<u64>,
    pub min: Option<serde_json::Value>,
    pub max: Option<serde_json::Value>,
}

/// Bounded artifact payload returned by host/RPC layers.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AgentArtifactPayload {
    pub handle: String,
    pub kind: String,
    pub summary: Option<String>,
    pub node_id: Option<String>,
    pub mime_type: Option<String>,
    pub query_mode: AgentArtifactQueryMode,
    pub schema: Vec<AgentArtifactColumn>,
    pub sample_rows: Vec<serde_json::Value>,
    pub stats: Vec<AgentArtifactColumnStats>,
    pub validation_findings: Vec<serde_json::Value>,
    pub row_count: Option<u64>,
    pub byte_count: Option<u64>,
    pub truncated: bool,
    pub next_cursor: Option<String>,
    pub content_available: bool,
}

impl AgentArtifactPayload {
    pub fn from_observation(
        artifact: &AgentArtifactObservation,
        mode: AgentArtifactQueryMode,
    ) -> Self {
        Self {
            handle: artifact.handle.clone(),
            kind: artifact.kind.clone(),
            summary: artifact.summary.clone(),
            node_id: artifact.node_id.clone(),
            mime_type: artifact.mime_type.clone(),
            query_mode: mode,
            schema: Vec::new(),
            sample_rows: Vec::new(),
            stats: Vec::new(),
            validation_findings: Vec::new(),
            row_count: artifact.row_count,
            byte_count: artifact.byte_count,
            truncated: false,
            next_cursor: None,
            content_available: !matches!(mode, AgentArtifactQueryMode::Metadata),
        }
    }
}
