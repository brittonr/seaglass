//! Framework-agnostic state access trait.
//!
//! Functional core: abstracts over command state through narrow ports.
//! Dioxus frontends implement this via a Radio adapter.
//! CLI and TUI frontends implement this via direct ownership.

/// Opaque state snapshot token used by command history.
///
/// Compatibility adapters still capture a `Pipeline` internally, but history
/// core code passes this token through `StateAccess` instead of directly
/// cloning or restoring raw mutable pipeline state.
#[derive(Clone, Debug)]
pub struct PipelineSnapshot {
    pipeline: seaglass_types::pipeline::Pipeline,
}

impl PipelineSnapshot {
    fn capture(pipeline: &seaglass_types::pipeline::Pipeline) -> Self {
        Self {
            pipeline: pipeline.clone(),
        }
    }
}

/// Explicit failure from a document-backed undo capability.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DocumentUndoError {
    #[error("document undo adapter failed during {operation}: {reason}")]
    Adapter {
        operation: &'static str,
        reason: String,
    },
    #[error("document checkpoint was rejected by the configured budget")]
    BudgetRejected,
}

/// Trait for state accessors that support document-level undo.
///
/// Implemented by an outward document adapter. `DirectStateAccess` does not
/// implement this capability because it has no document layer.
pub trait DocumentUndoSupport {
    /// Save the current document state as an undo checkpoint.
    fn checkpoint(&mut self, description: &str) -> Result<(), DocumentUndoError>;

    /// Undo to the previous checkpoint. Returns false if nothing can be undone.
    fn undo(&mut self) -> Result<bool, DocumentUndoError>;

    /// Redo the last undone change. Returns false if nothing can be redone.
    fn redo(&mut self) -> Result<bool, DocumentUndoError>;

    /// Whether undo is available.
    fn can_undo(&self) -> bool;

    /// Whether redo is available.
    fn can_redo(&self) -> bool;
}

/// Trait for reading and writing pipeline state.
///
/// Commands use this instead of framework-specific types like
/// `Radio<Pipeline, DataChannel>`. Each frontend provides its
/// own implementation:
///
/// - `DirectStateAccess`: owns a `Pipeline` directly (CLI, tests, Ratatui)
/// - `RadioStateAccess`: wraps `Radio<Pipeline, DataChannel>` (Dioxus web)
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::defaulting_trait_method,
        reason = "state compatibility defaults are fully defined by the required read and write methods and preserve every implementor contract"
    )
)]
pub trait StateAccess {
    /// Read the current pipeline state.
    fn read(&self) -> &seaglass_types::pipeline::Pipeline;

    /// Get a mutable reference to the pipeline state.
    fn write(&mut self) -> &mut seaglass_types::pipeline::Pipeline;

    /// Capture command-history state without exposing raw snapshot details.
    fn capture_snapshot(&self) -> PipelineSnapshot {
        PipelineSnapshot::capture(self.read())
    }

    /// Restore command-history state from a previously captured snapshot.
    fn restore_snapshot(&mut self, snapshot: &PipelineSnapshot) {
        *self.write() = snapshot.pipeline.clone();
    }
}

/// Direct pipeline access for non-framework consumers.
///
/// Owns a `Pipeline` and provides direct read/write access.
/// Used in CLI, unit tests, and future Ratatui frontend.
pub struct DirectStateAccess {
    pipeline: seaglass_types::pipeline::Pipeline,
}

impl DirectStateAccess {
    /// Create a new `DirectStateAccess` with the given pipeline.
    pub fn new(pipeline: seaglass_types::pipeline::Pipeline) -> Self {
        Self { pipeline }
    }

    /// Create a new `DirectStateAccess` with an empty pipeline.
    pub fn empty() -> Self {
        Self {
            pipeline: seaglass_types::pipeline::Pipeline::new(),
        }
    }

    /// Consume the accessor and return the owned pipeline.
    pub fn into_pipeline(self) -> seaglass_types::pipeline::Pipeline {
        self.pipeline
    }
}

impl StateAccess for DirectStateAccess {
    fn read(&self) -> &seaglass_types::pipeline::Pipeline {
        &self.pipeline
    }

    fn write(&mut self) -> &mut seaglass_types::pipeline::Pipeline {
        &mut self.pipeline
    }
}
