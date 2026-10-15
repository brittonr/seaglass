//! Node execution state for visual progress indicators

use serde::{Deserialize, Serialize};

/// Node execution state for visual progress indicators
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum NodeExecutionState {
    /// Node is idle (default state)
    #[default]
    Idle,
    /// Node is currently executing transformations
    Running,
    /// Node has completed execution successfully
    Completed,
    /// Node execution failed with error
    Error(String),
    /// Node output is from cache
    Cached,
}

impl NodeExecutionState {
    /// Check if the state represents a successful completion
    pub const fn is_success(&self) -> bool {
        matches!(
            self,
            NodeExecutionState::Completed | NodeExecutionState::Cached
        )
    }

    /// Check if the state represents an error
    pub const fn is_error(&self) -> bool {
        matches!(self, NodeExecutionState::Error(_))
    }

    /// Get error message if in error state
    pub fn error_message(&self) -> Option<&str> {
        match self {
            NodeExecutionState::Error(msg) => Some(msg),
            _ => None,
        }
    }
}
