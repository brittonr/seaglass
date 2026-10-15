//! Agent artifact query port for viewmodel shell logic.

use seaglass_agent_session::model_owner::{AgentArtifactPayload, AgentArtifactQuery, AgentResult};

/// Narrow port for resolving agent artifact payloads from runtime-owned data.
pub trait AgentArtifactQueryPort {
    fn query_artifacts(&self, query: AgentArtifactQuery) -> AgentResult<Vec<AgentArtifactPayload>>;
}
