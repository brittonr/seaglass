//! Explicit adapter and port error translation.

/// Explicit document adapter failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DocumentStateAccessError {
    #[error("invalid document undo budget: {reason}")]
    InvalidBudget { reason: String },
    #[error("failed to decode project document: {reason}")]
    Decode { reason: String },
    #[error("failed to materialize project document: {reason}")]
    Materialize { reason: String },
    #[error("document state was dirty without a pre-write snapshot")]
    MissingSyncSnapshot,
    #[error("failed to apply project document changes: {reason}")]
    Apply { reason: String },
    #[error("failed to rebuild project document: {reason}")]
    Rehydrate { reason: String },
    #[error("failed to restore {operation} checkpoint: {reason}")]
    Restore {
        operation: &'static str,
        reason: String,
    },
    #[error("{stack} checkpoint rejected: {reason}")]
    Checkpoint { stack: &'static str, reason: String },
}

pub(crate) fn invalid_budget_error(error: crate::policy::StackError) -> DocumentStateAccessError {
    DocumentStateAccessError::InvalidBudget {
        reason: error.to_string(),
    }
}

pub(crate) fn undo_error(
    operation: &'static str,
    error: DocumentStateAccessError,
) -> seaglass_command_model::DocumentUndoError {
    seaglass_command_model::DocumentUndoError::Adapter {
        operation,
        reason: error.to_string(),
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::fragile_exhaustive_enum_match,
        reason = "each checkpoint policy failure requires explicit application-port translation"
    )
)]
pub(crate) fn checkpoint_error(
    stack: &'static str,
    error: crate::policy::StackError,
) -> seaglass_command_model::DocumentUndoError {
    match error {
        crate::policy::StackError::CheckpointOversized { .. }
        | crate::policy::StackError::ZeroBudget => {
            seaglass_command_model::DocumentUndoError::BudgetRejected
        }
        other => seaglass_command_model::DocumentUndoError::Adapter {
            operation: "checkpoint",
            reason: DocumentStateAccessError::Checkpoint {
                stack,
                reason: other.to_string(),
            }
            .to_string(),
        },
    }
}
