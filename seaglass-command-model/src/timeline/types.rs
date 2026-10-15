type UiHistoryActionType = seaglass_ui_model::history::HistoryActionType;

/// Command-model-owned history action vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandActionKind {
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

impl CommandActionKind {
    /// Adapt an existing UI history action into command-model facts.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "stable UI compatibility vocabulary requires every published action variant to map explicitly"
        )
    )]
    pub fn from_ui_action_type(action_type: UiHistoryActionType) -> Self {
        match action_type {
            UiHistoryActionType::NodeAdded => Self::NodeAdded,
            UiHistoryActionType::NodeRemoved => Self::NodeRemoved,
            UiHistoryActionType::NodeModified => Self::NodeModified,
            UiHistoryActionType::NodeMoved => Self::NodeMoved,
            UiHistoryActionType::TransformationAdded => Self::TransformationAdded,
            UiHistoryActionType::TransformationRemoved => Self::TransformationRemoved,
            UiHistoryActionType::TransformationModified => Self::TransformationModified,
            UiHistoryActionType::ConnectionCreated => Self::ConnectionCreated,
            UiHistoryActionType::ConnectionRemoved => Self::ConnectionRemoved,
            UiHistoryActionType::ValidationModified => Self::ValidationModified,
            UiHistoryActionType::FileLoaded => Self::FileLoaded,
            UiHistoryActionType::DataImported => Self::DataImported,
            UiHistoryActionType::PipelineImported => Self::PipelineImported,
            UiHistoryActionType::Initial => Self::Initial,
        }
    }

    /// Adapt command-model history facts to the existing UI vocabulary.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::fragile_exhaustive_enum_match,
            reason = "stable command action vocabulary requires every published action variant to map explicitly"
        )
    )]
    pub fn to_ui_action_type(self) -> UiHistoryActionType {
        match self {
            Self::NodeAdded => UiHistoryActionType::NodeAdded,
            Self::NodeRemoved => UiHistoryActionType::NodeRemoved,
            Self::NodeModified => UiHistoryActionType::NodeModified,
            Self::NodeMoved => UiHistoryActionType::NodeMoved,
            Self::TransformationAdded => UiHistoryActionType::TransformationAdded,
            Self::TransformationRemoved => UiHistoryActionType::TransformationRemoved,
            Self::TransformationModified => UiHistoryActionType::TransformationModified,
            Self::ConnectionCreated => UiHistoryActionType::ConnectionCreated,
            Self::ConnectionRemoved => UiHistoryActionType::ConnectionRemoved,
            Self::ValidationModified => UiHistoryActionType::ValidationModified,
            Self::FileLoaded => UiHistoryActionType::FileLoaded,
            Self::DataImported => UiHistoryActionType::DataImported,
            Self::PipelineImported => UiHistoryActionType::PipelineImported,
            Self::Initial => UiHistoryActionType::Initial,
        }
    }
}

/// Command-model-owned facts for one history entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandEntryFacts {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub description: String,
    pub action_kind: CommandActionKind,
    pub affected_node_id: Option<String>,
}

impl CommandEntryFacts {
    /// Create command-owned history facts from a command.
    pub fn new(command: &dyn crate::Command) -> Self {
        Self {
            timestamp: crate::CommandMetadata::command_timestamp(command),
            description: crate::CommandMetadata::command_description(command),
            action_kind: crate::CommandMetadata::command_action_kind(command),
            affected_node_id: crate::CommandAffectedEntity::command_affected_node_id(command),
        }
    }

    /// Adapt command-owned facts to the existing public UI-compatible entry.
    pub fn to_compat_entry(&self) -> CommandEntry {
        CommandEntry {
            timestamp: self.timestamp,
            description: self.description.clone(),
            action_type: self.action_kind.to_ui_action_type(),
            affected_node_id: self.affected_node_id.clone(),
        }
    }
}

/// Compatibility wrapper for commands with UI metadata.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandEntry {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub description: String,
    pub action_type: UiHistoryActionType,
    pub affected_node_id: Option<String>,
}

impl CommandEntry {
    /// Create a new compatibility entry from a command.
    pub fn new(command: &dyn crate::Command) -> Self {
        CommandEntryFacts::new(command).to_compat_entry()
    }
}

/// State of the command history.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryState {
    /// Whether undo is available.
    pub can_undo: bool,
    /// Whether redo is available.
    pub can_redo: bool,
    /// Description of the next undo operation.
    pub undo_description: Option<String>,
    /// Description of the next redo operation.
    pub redo_description: Option<String>,
    /// Current history size.
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::numeric_units,
            reason = "published compatibility field preserves the established history_size API name for frontend consumers"
        )
    )]
    pub history_size: usize,
    /// Current position in history.
    pub current_index: usize,
}

/// Entry on the undo or redo stack.
///
/// Stores the command (for metadata + re-execution on redo), command-owned
/// metadata facts, and an opaque state snapshot taken *before* the command was
/// executed. Undo restores the snapshot; redo re-executes the command from the
/// current state.
pub(super) struct HistoryEntry {
    pub(super) command: Box<dyn crate::Command>,
    pub(super) facts: CommandEntryFacts,
    /// State captured immediately before this command ran.
    pub(super) snapshot: crate::PipelineSnapshot,
}

impl std::fmt::Debug for HistoryEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryEntry")
            .field("command", &self.command)
            .field("facts", &self.facts)
            .finish_non_exhaustive()
    }
}
