fn default_none<T>() -> Option<T> {
    None
}

fn default_vec<T>() -> Vec<T> {
    Vec::new()
}

fn default_false() -> bool {
    false
}

fn default_session_observation() -> AgentSessionObservation {
    AgentSessionObservation::default()
}

fn default_run_scope() -> AgentRunScope {
    AgentRunScope::FullPipeline
}

fn default_artifact_query_mode() -> AgentArtifactQueryMode {
    AgentArtifactQueryMode::Metadata
}

/// Stable error returned by the agent-session layer.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, thiserror::Error)]
#[error("{kind:?}: {message}")]
pub struct AgentError {
    pub kind: AgentErrorKind,
    pub message: String,
    pub path: Option<String>,
    pub entity: Option<String>,
    pub retryable: bool,
}

impl AgentError {
    /// Build a validation error with optional path.
    pub fn validation(message: impl Into<String>, path: Option<&str>) -> Self {
        Self {
            kind: AgentErrorKind::Validation,
            message: message.into(),
            path: path.map(str::to_string),
            entity: None,
            retryable: false,
        }
    }

    /// Build a permission-denied error.
    pub fn permission_denied(message: impl Into<String>) -> Self {
        Self {
            kind: AgentErrorKind::PermissionDenied,
            message: message.into(),
            path: None,
            entity: None,
            retryable: false,
        }
    }

    /// Build a stale-state error.
    pub fn stale_state(message: impl Into<String>) -> Self {
        Self {
            kind: AgentErrorKind::StaleState,
            message: message.into(),
            path: None,
            entity: None,
            retryable: true,
        }
    }
}

/// Stable error kind returned by the agent-session layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AgentErrorKind {
    PermissionDenied,
    Validation,
    UnsupportedOperation,
    StaleState,
    Execution,
    Serialization,
    Internal,
}

struct RequiredText<'a> {
    path: &'static str,
    value: &'a str,
}

fn require_non_empty(field: RequiredText<'_>) -> AgentResult<()> {
    if field.value.trim().is_empty() {
        return Err(AgentError::validation(
            format!("{} must not be empty", field.path),
            Some(field.path),
        ));
    }
    Ok(())
}

fn require_unique_parameter_keys(parameters: &[AgentParameter]) -> AgentResult<()> {
    let mut keys = std::collections::BTreeSet::new();
    for parameter in parameters {
        require_non_empty(RequiredText {
            path: "parameter.key",
            value: &parameter.key,
        })?;
        if !keys.insert(parameter.key.clone()) {
            return Err(AgentError::validation(
                format!("parameter key '{}' is duplicated", parameter.key),
                Some("parameters"),
            ));
        }
    }
    Ok(())
}

fn validate_index_hint(path: &'static str, index: u32) -> AgentResult<()> {
    if index == u32::MAX {
        return Err(AgentError::validation(
            format!("{path} is reserved and cannot be used"),
            Some(path),
        ));
    }
    Ok(())
}
