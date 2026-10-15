//! Functional core: history and data model types
// src/models/data.rs - Core data models without UI dependencies

/// Describes the type of action that created a history entry
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum HistoryActionType {
    NodeAdded,
    NodeRemoved,
    NodeModified,
    NodeMoved,
    TransformationAdded,
    TransformationRemoved,
    TransformationModified,
    ConnectionCreated,
    ConnectionRemoved,
    ValidationModified,
    FileLoaded,
    DataImported,
    PipelineImported,
    Initial,
}
