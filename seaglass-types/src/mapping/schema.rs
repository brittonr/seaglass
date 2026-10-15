//! Mapping schema types and data structures
//!
//! Functional core: pure data types for mapping documents — no I/O or side effects.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use thiserror::Error;

/// Canonical JSON object map used at mapping-schema observable boundaries.
pub type MappingJsonMap = BTreeMap<String, serde_json::Value>;

/// Errors that can occur when building a mapping document
#[derive(Debug, Clone, Error)]
pub enum SchemaBuilderError {
    #[error("Source endpoint is required")]
    MissingSource,

    #[error("Target endpoint is required")]
    MissingTarget,

    #[error("At least one mapping is required")]
    NoMappings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingDocument {
    pub metadata: MappingMetadata,
    pub source: DataEndpoint,
    pub target: DataEndpoint,
    pub mappings: Vec<FieldMapping>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation: Option<ValidationConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MappingMetadata {
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataEndpoint {
    pub format: DataFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>, // Path to JSON Schema file
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<MappingJsonMap>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DataFormat {
    Csv,
    Json,
    Parquet,
    Xml,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FieldMapping {
    pub source_field: FieldReference,
    pub target_field: String,
    pub transformation_type: String, // Direct Seaglass transformation name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<MappingJsonMap>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub where_clause: Option<String>, // SQL-like WHERE clause
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_mode: Option<String>, // Replace, NewColumn, or custom column name
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldReference {
    Single(String),
    Multiple(Vec<String>),
}

impl FieldReference {
    pub fn as_single(&self) -> Option<&String> {
        match self {
            FieldReference::Single(s) => Some(s),
            FieldReference::Multiple(_) => None,
        }
    }

    pub fn as_multiple(&self) -> Option<&Vec<String>> {
        match self {
            FieldReference::Single(_) => None,
            FieldReference::Multiple(v) => Some(v),
        }
    }

    pub fn to_vec(&self) -> Vec<String> {
        match self {
            FieldReference::Single(s) => vec![s.clone()],
            FieldReference::Multiple(v) => v.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationConfig {
    #[serde(default = "default_on_error")]
    pub on_error: ErrorHandling,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validation_rules: Option<Vec<ValidationRule>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ErrorHandling {
    Skip,
    Fail,
    Default,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValidationRule {
    pub field: String,
    pub rule: MappingCheckType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Minimum value for Range validation (inclusive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    /// Maximum value for Range validation (inclusive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Minimum string length for Length validation (inclusive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_length: Option<u32>,
    /// Maximum string length for Length validation (inclusive)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_length: Option<u32>,
    /// Default value used when ErrorHandling::Default replaces invalid rows
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_value: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingCheckType {
    NotNull,
    Regex,
    Range,
    Length,
    Type,
}

// Helper function to convert JSON values to strings for Seaglass params
pub fn json_params_to_string(params: &MappingJsonMap) -> HashMap<String, String> {
    params
        .iter()
        .map(|(k, v)| {
            let value = match v {
                serde_json::Value::String(s) => s.clone(),
                _ => v.to_string().trim_matches('"').to_string(),
            };
            (k.clone(), value)
        })
        .collect()
}

fn default_on_error() -> ErrorHandling {
    ErrorHandling::Skip
}

// Builder pattern for creating mapping documents
impl MappingDocument {
    pub fn builder(name: String) -> MappingDocumentBuilder {
        MappingDocumentBuilder::new(name)
    }
}

pub struct MappingDocumentBuilder {
    metadata: MappingMetadata,
    source: Option<DataEndpoint>,
    target: Option<DataEndpoint>,
    mappings: Vec<FieldMapping>,
    validation: Option<ValidationConfig>,
}

impl MappingDocumentBuilder {
    pub fn new(name: String) -> Self {
        Self {
            metadata: MappingMetadata {
                name,
                version: "1.0".to_string(),
                description: None,
                author: None,
                created_at: None,
            },
            source: None,
            target: None,
            mappings: Vec::new(),
            validation: None,
        }
    }

    pub fn description(mut self, desc: String) -> Self {
        self.metadata.description = Some(desc);
        self
    }

    pub fn source(mut self, format: DataFormat) -> Self {
        self.source = Some(DataEndpoint {
            format,
            schema: None,
            options: None,
        });
        self
    }

    pub fn target(mut self, format: DataFormat) -> Self {
        self.target = Some(DataEndpoint {
            format,
            schema: None,
            options: None,
        });
        self
    }

    pub fn add_mapping(mut self, mapping: FieldMapping) -> Self {
        self.mappings.push(mapping);
        self
    }

    pub fn validation(mut self, config: ValidationConfig) -> Self {
        self.validation = Some(config);
        self
    }

    pub fn build(self) -> Result<MappingDocument, SchemaBuilderError> {
        let source = self.source.ok_or(SchemaBuilderError::MissingSource)?;
        let target = self.target.ok_or(SchemaBuilderError::MissingTarget)?;

        if self.mappings.is_empty() {
            return Err(SchemaBuilderError::NoMappings);
        }

        Ok(MappingDocument {
            metadata: self.metadata,
            source,
            target,
            mappings: self.mappings,
            validation: self.validation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn json_map(entries: [(&str, Value); 2]) -> MappingJsonMap {
        entries
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect()
    }

    #[test]
    fn mapping_document_serializes_option_and_param_keys_in_canonical_order() {
        let document = MappingDocument {
            metadata: MappingMetadata {
                name: "canonical mapping".to_string(),
                version: "1".to_string(),
                description: None,
                author: None,
                created_at: None,
            },
            source: DataEndpoint {
                format: DataFormat::Csv,
                schema: None,
                options: Some(json_map([
                    ("z_delimiter", json!(",")),
                    ("a_header", json!(true)),
                ])),
            },
            target: DataEndpoint {
                format: DataFormat::Json,
                schema: None,
                options: None,
            },
            mappings: vec![FieldMapping {
                source_field: FieldReference::Single("source".to_string()),
                target_field: "target".to_string(),
                transformation_type: "Replace".to_string(),
                params: Some(json_map([
                    ("replacement", json!("new")),
                    ("pattern", json!("old")),
                ])),
                where_clause: None,
                output_mode: None,
            }],
            validation: None,
        };

        let serialized = serde_json::to_string(&document)
            .expect("mapping document with canonical maps should serialize");

        assert!(serialized.contains(r#""options":{"a_header":true,"z_delimiter":","}"#));
        assert!(serialized.contains(r#""params":{"pattern":"old","replacement":"new"}"#));
    }

    #[test]
    fn mapping_document_deserializes_json_objects_into_canonical_maps() {
        let document: MappingDocument = serde_json::from_str(
            r#"{
                "metadata":{"name":"canonical mapping","version":"1"},
                "source":{"format":"csv","options":{"z_delimiter":",","a_header":true}},
                "target":{"format":"json"},
                "mappings":[{
                    "source_field":"source",
                    "target_field":"target",
                    "transformation_type":"Replace",
                    "params":{"replacement":"new","pattern":"old"}
                }]
            }"#,
        )
        .expect("mapping JSON objects should deserialize into canonical maps");

        let options = document
            .source
            .options
            .expect("source options should be present");
        let option_keys: Vec<_> = options.keys().map(String::as_str).collect();
        let params = document.mappings[0]
            .params
            .as_ref()
            .expect("mapping params should be present");
        let param_keys: Vec<_> = params.keys().map(String::as_str).collect();

        assert_eq!(option_keys, vec!["a_header", "z_delimiter"]);
        assert_eq!(param_keys, vec!["pattern", "replacement"]);
    }
}
