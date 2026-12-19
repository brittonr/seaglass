/// Declared execution role for graph endpoint topology and role preflight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum NodeRoleKind {
    Source,
    Transform,
    Sink,
    Compatibility,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct NodeSpec {
    pub id: NodeId,
    pub name: alloc::string::String,
    /// Explicit role; absent on legacy nodes whose ports derive from their configuration.
    #[serde(default = "default_none_role", skip_serializing_if = "Option::is_none")]
    pub role: Option<NodeRoleKind>,
    #[serde(default = "default_input_source")]
    pub input_source: InputSource,
    #[serde(
        default = "default_none_input_source",
        skip_serializing_if = "Option::is_none"
    )]
    pub join_source: Option<InputSource>,
    pub position: Option<crate::editor::Position>,
    #[serde(default = "default_validations")]
    pub validations: alloc::vec::Vec<ValidationSpec>,
    #[serde(default = "default_transformations")]
    pub transformations: alloc::vec::Vec<TransformationSpec>,
}

impl NodeSpec {
    pub fn new(id: NodeId, name: impl Into<alloc::string::String>) -> Self {
        let name = name.into();
        debug_assert!(!name.is_empty(), "node name cannot be empty");
        Self {
            id,
            name,
            role: None,
            input_source: InputSource::Original,
            join_source: None,
            position: None,
            validations: alloc::vec::Vec::new(),
            transformations: alloc::vec::Vec::new(),
        }
    }
}

/// Durable, embeddable pipeline-file contract.
///
/// This alloc-only payload contains only serialized execution configuration.
/// UI selection, editor cache, loaded data, validation reports, and other
/// runtime shell state are reconstructed outside this contract.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename = "pipeline")]
pub struct PipelineSpec {
    #[serde(default = "default_version")]
    pub version: alloc::string::String,
    #[serde(default)]
    pub metadata: Metadata,
    #[serde(default)]
    pub io: IoConfig,
    #[serde(default)]
    pub execution: ExecutionConfig,
    #[serde(default)]
    pub validation: ValidationConfig,
    #[serde(default = "default_nodes")]
    #[serde(rename = "pipeline")]
    pub pipeline: alloc::vec::Vec<NodeSpec>,
}

impl PipelineSpec {
    pub fn new(created_at: alloc::string::String) -> Self {
        Self {
            version: alloc::string::String::from(DEFAULT_VERSION),
            metadata: Metadata {
                name: alloc::string::String::new(),
                version: alloc::string::String::new(),
                created_at,
                description: alloc::string::String::from(DEFAULT_DESCRIPTION),
                author: alloc::string::String::from(DEFAULT_AUTHOR),
                tags: alloc::vec::Vec::new(),
            },
            io: IoConfig::default(),
            execution: ExecutionConfig::default(),
            validation: ValidationConfig::default(),
            pipeline: alloc::vec::Vec::new(),
        }
    }

    pub fn node(&self, node_id: &str) -> Option<&NodeSpec> {
        self.pipeline.iter().find(|node| node.id == node_id)
    }

    pub fn node_mut(&mut self, node_id: &str) -> Option<&mut NodeSpec> {
        self.pipeline.iter_mut().find(|node| node.id == node_id)
    }

    pub fn has_node(&self, node_id: &str) -> bool {
        self.node(node_id).is_some()
    }
}

fn default_empty_string() -> alloc::string::String {
    alloc::string::String::new()
}

fn default_description() -> alloc::string::String {
    alloc::string::String::from(DEFAULT_DESCRIPTION)
}

fn default_author() -> alloc::string::String {
    alloc::string::String::from(DEFAULT_AUTHOR)
}

fn default_string_list() -> alloc::vec::Vec<alloc::string::String> {
    alloc::vec::Vec::new()
}

fn default_none_string() -> Option<alloc::string::String> {
    None
}

fn default_true() -> bool {
    true
}

fn default_input_source() -> InputSource {
    InputSource::Original
}

fn default_none_input_source() -> Option<InputSource> {
    None
}

const fn default_none_role() -> Option<NodeRoleKind> {
    None
}

fn default_none_params(
) -> Option<alloc::collections::BTreeMap<alloc::string::String, alloc::string::String>> {
    None
}

fn default_none_validation() -> Option<TransformationValidation> {
    None
}

fn default_validations() -> alloc::vec::Vec<ValidationSpec> {
    alloc::vec::Vec::new()
}

fn default_transformations() -> alloc::vec::Vec<TransformationSpec> {
    alloc::vec::Vec::new()
}

fn default_version() -> alloc::string::String {
    alloc::string::String::from(DEFAULT_VERSION)
}

fn default_nodes() -> alloc::vec::Vec<NodeSpec> {
    alloc::vec::Vec::new()
}

fn default_delimiter() -> alloc::string::String {
    alloc::string::String::from(DEFAULT_DELIMITER)
}

fn default_batch_size_rows() -> u32 {
    DEFAULT_BATCH_SIZE_ROWS
}

fn default_log_level() -> alloc::string::String {
    alloc::string::String::from(DEFAULT_LOG_LEVEL)
}

fn default_memory_limit_mb() -> u32 {
    DEFAULT_MEMORY_LIMIT_MB
}

fn default_timeout_secs() -> u32 {
    DEFAULT_TIMEOUT_SECS
}

fn default_max_errors_count() -> u32 {
    DEFAULT_MAX_ERRORS_COUNT
}

fn default_max_warnings_count() -> u32 {
    DEFAULT_MAX_WARNINGS_COUNT
}
