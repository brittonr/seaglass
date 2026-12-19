#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceGraphFact {
    Original,
    File,
    Node(String),
    NodeUnmatched(String),
}

impl SourceGraphFact {
    const fn node_reference(&self) -> Option<&str> {
        match self {
            Self::Node(id) | Self::NodeUnmatched(id) => Some(id.as_str()),
            Self::Original | Self::File => None,
        }
    }

    const fn unmatched_reference(&self) -> Option<&str> {
        match self {
            Self::NodeUnmatched(id) => Some(id.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeGraphFact {
    pub id: String,
    pub input_source: Option<SourceGraphFact>,
    pub join_source: Option<SourceGraphFact>,
    pub transformation_indices: Vec<OrderingIndexFact>,
    pub validation_indices: Vec<OrderingIndexFact>,
    pub transformations: Vec<TransformationSemanticFact>,
    pub validations: Vec<ValidationSemanticFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkIntentFact {
    pub id: String,
    pub node_id: Option<String>,
    pub role_metadata: Option<SinkRoleMetadataFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkRoleMetadataFact {
    pub role: Option<String>,
    pub provider: Option<String>,
    pub authority: Option<String>,
    pub accepted_schema_columns: Vec<String>,
    pub compatibility_node_id: Option<String>,
    pub output_policy: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderingIndexFact {
    pub position: usize,
    pub value: IndexValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransformationSemanticFact {
    pub position: usize,
    pub type_name: Option<String>,
    pub output_mode: Option<OutputModeFact>,
    pub enabled: bool,
    pub split_condition: Option<TextFact>,
    pub split_condition_fields: SplitConditionFields,
    pub filter_predicate: Option<TextFact>,
    pub filter_predicate_fields: FilterPredicateFields,
    pub top_level_where_clause: Option<TextFact>,
    pub join_params: JoinParamsFact,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SplitConditionFields {
    pub has_where_clause: bool,
    pub has_condition: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FilterPredicateFields {
    pub has_top_level_where_clause: bool,
    pub has_params_where_clause: bool,
    pub has_params_condition: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JoinParamsFact {
    pub join_type: Option<TextFact>,
    pub left_on: Option<ColumnListFact>,
    pub right_on: Option<ColumnListFact>,
    pub suffix: Option<TextFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ColumnListFact {
    Columns(Vec<String>),
    InvalidJson(String),
    WrongType(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OutputModeFact {
    String(String),
    CustomColumn(String),
    MissingCustomColumn,
    WrongType(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationSemanticFact {
    pub position: usize,
    pub name: Option<TextFact>,
    pub color: Option<TextFact>,
    pub tags: Vec<TagFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagFact {
    pub position: usize,
    pub value: TextFact,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineStateMachineFact {
    pub node_traces: Vec<NodeStateTraceFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeStateTraceFact {
    pub node_id: String,
    pub initial: String,
    pub final_state: Option<String>,
    pub transitions: Vec<StateTransitionFact>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateTransitionFact {
    pub position: usize,
    pub from: String,
    pub to: String,
    pub event: String,
    pub message: Option<TextFact>,
    pub dirty: Option<bool>,
    pub has_input_hash: bool,
    pub has_output_hash: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextFact {
    String(String),
    WrongType(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexValue {
    Integer(i64),
    NonInteger(String),
    WrongType(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineGraphValidation {
    pub violations: Vec<PipelineGraphViolation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineGraphViolation {
    pub kind: PipelineGraphViolationKind,
    pub node_id: String,
    pub field: String,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineGraphViolationKind {
    EmptyNodeId,
    InvalidNodeId,
    DuplicateNodeId,
    DanglingReference,
    SelfReference,
    UnsupportedCycle,
    NegativeIndex,
    FractionalIndex,
    WrongIndexType,
    OutOfOrderIndex,
    DuplicateIndex,
    InvalidCustomOutputColumn,
    InvalidValidationColor,
    DuplicateValidationName,
    DuplicateValidationTag,
    UnsupportedTransformName,
    MissingFilterPredicate,
    AmbiguousFilterPredicate,
    InvalidFilterPredicate,
    IgnoredTransformationWhereClause,
    InvalidUnmatchedReference,
    MissingJoinSource,
    UnexpectedJoinSource,
    MixedJoinTransformation,
    InvalidJoinParameters,
    MissingConditionalSplitCondition,
    AmbiguousConditionalSplitCondition,
    DuplicateConditionalSplit,
    ConditionalSplitNotLast,
    UnknownStateMachineNode,
    DuplicateStateMachineTrace,
    StateTransitionMismatch,
    StateFinalMismatch,
    MissingStateErrorMessage,
    UnexpectedStateMessage,
    MissingStateCacheHash,
    StateDirtyMismatch,
    PartialStateCacheHash,
    MissingStateDependencyTrace,
    StateDependencyNotSuccessful,
    UnknownSinkNode,
    InvalidSinkRoleMetadata,
}
