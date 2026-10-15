//! Mixed: pure format conversion with imperative file I/O at edges

/// Error type for mapping I/O operations
#[derive(thiserror::Error, Debug)]
pub enum MappingIoError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(String),

    #[error("Invalid format: expected {expected}, got {actual}")]
    InvalidFormat { expected: String, actual: String },
}

/// Represents a single mapping rule
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct MappingRule {
    /// The name/identifier of this mapping
    pub name: String,

    /// Description of what this mapping does
    pub description: Option<String>,

    /// The column this mapping applies to
    pub column: String,

    /// The mapping type (ValueMap, ValueMapExpr, etc.)
    #[serde(rename = "type")]
    pub mapping_type: String,

    /// The mapping expression or data
    pub mapping: MappingData,

    /// Optional tags for categorization
    #[serde(default = "default_string_list", skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,

    /// Optional examples
    #[serde(
        default = "default_mapping_examples",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub examples: Vec<MappingExample>,
}

/// Different types of mapping data
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(untagged)]
pub enum MappingData {
    /// Simple key-value mappings (for ValueMap)
    Simple(std::collections::HashMap<String, String>),

    /// Expression-based mapping (for ValueMapExpr)
    Expression(String),

    /// Complex mapping with multiple rules
    Complex {
        rules: Vec<MappingCondition>,
        default: Option<String>,
    },
}

/// A single mapping condition for complex mappings
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct MappingCondition {
    pub condition: String,
    pub result: String,
}

/// Example of a mapping application
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct MappingExample {
    pub input: String,
    pub output: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// A collection of mapping rules
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct MappingCollection {
    /// Version of the mapping format
    pub version: String,

    /// Metadata about the collection
    pub metadata: MappingMetadata,

    /// The actual mapping rules
    pub mappings: Vec<MappingRule>,
}

/// Metadata for a mapping collection
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct MappingMetadata {
    pub name: String,
    pub description: Option<String>,
    pub author: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    #[serde(default = "default_string_list", skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
}

/// Detected mapping file format
#[derive(Debug, PartialEq)]
pub enum MappingFormat {
    Nickel,
    Json,
    Yaml,
}

// Functional core: detect format from file path extension.
include!("records/formats.rs");
include!("records/collections.rs");
include!("records/conversions.rs");
include!("records/emission.rs");

#[cfg(test)]
mod tests;
