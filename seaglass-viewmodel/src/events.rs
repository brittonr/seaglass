//! Framework-agnostic state change events.
//!
//! Functional core: defines what changed in the pipeline state.
//! Frontend adapters map these to framework-specific notification
//! mechanisms (e.g., `DataChannel` for dioxus-radio).

/// Logical state change events for the pipeline.
///
/// Commands produce these to indicate what kind of mutation occurred.
/// Each frontend maps `StateEvent` to its own notification system:
///
/// - Dioxus: `impl From<StateEvent> for DataChannel`
/// - Ratatui: triggers terminal redraw
/// - CLI: no-op (batch execution)
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum StateEvent {
    /// A new node was added to the pipeline.
    #[default]
    NodeCreated,
    /// A node was removed from the pipeline.
    NodeRemoved,
    /// A node's properties were updated (name, position, etc.).
    NodeUpdated,
    /// The selected node changed.
    NodeSelectionChanged,
    /// A transformation was added to a node.
    TransformationAdded,
    /// A transformation was removed from a node.
    TransformationRemoved,
    /// A transformation's parameters were updated.
    TransformationUpdated,
    /// Pipeline execution completed successfully.
    ExecutionComplete,
    /// Pipeline execution encountered an error.
    ExecutionError,
    /// Command history changed (undo/redo).
    AppHistory,
    /// Drag-and-drop zone state changed.
    DropZone,
}
