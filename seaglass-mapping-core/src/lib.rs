#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Pipeline-free mapping schema parsing and validation core.
//!
//! This crate owns pure mapping document validation and template helpers. Shell
//! crates provide file I/O and runtime transformation registry metadata.

use seaglass_registry_model::{ParameterType, TransformationMetadata};
use seaglass_types::mapping_schema::{
    json_params_to_string, FieldMapping, FieldReference, MappingDocument,
};
use std::collections::{HashMap, HashSet};
use thiserror::Error;

/// Mapping parser and validation errors.
#[derive(Error, Debug)]
pub enum MappingParseError {
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    JsonError(#[from] serde_json::Error),

    #[error("Nickel evaluation error: {0}")]
    NickelError(String),

    #[error("Schema validation error: {0}")]
    SchemaValidation(String),

    #[error("Invalid transformation type: {0}")]
    InvalidTransform(String),

    #[error("Invalid field reference: {0}")]
    InvalidFieldReference(String),

    #[error("Missing required field: {0}")]
    MissingField(String),
}

impl From<seaglass_config_nickel::NickelError> for MappingParseError {
    fn from(err: seaglass_config_nickel::NickelError) -> Self {
        MappingParseError::NickelError(err.to_string())
    }
}

const CONCATENATE_TRANSFORMATION: &str = "Concatenate";
const RENAME_COLUMN_TRANSFORMATION: &str = "RenameColumn";
const MULTIPLE_SOURCE_LABEL_DELIMITER: &str = ", ";
const OUTPUT_MODE_NEW_COLUMN: &str = "newcolumn";
const OUTPUT_MODE_REPLACE: &str = "replace";

pub mod error_owner {
    pub use crate::{MappingParseError, MappingPlanError};
}


pub mod parser_owner {
    pub use crate::MappingCoreParser;
}

pub mod metadata_validation_owner {
    use seaglass_registry_model::TransformationMetadata;
    use seaglass_types::mapping_schema::{MappingDocument, MappingJsonMap};

    pub use crate::MappingParseError;

    pub fn validate_document_with_metadata(
        doc: &MappingDocument,
        all_transformations: &[TransformationMetadata],
    ) -> Result<(), MappingParseError> {
        crate::MappingCoreParser::validate_document_with_metadata(doc, all_transformations)
    }

    pub fn validate_transform_params_with_metadata(
        transform_type: &str,
        params: &Option<MappingJsonMap>,
        metadata: &TransformationMetadata,
    ) -> Result<(), MappingParseError> {
        crate::MappingCoreParser::validate_transform_params_with_metadata(
            transform_type,
            params,
            metadata,
        )
    }
}

pub mod transform_planner_owner {
    pub use crate::{
        MappingOutputIntent, MappingPlanError, MappingTransformIntent, MappingTransformPlanner,
    };
}

pub mod template_owner {
    pub use crate::{escape_ncl_string, extract_fields_from_schema_content, generate_template};
}

/// Pure mapping-to-transformation planning errors.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
pub enum MappingPlanError {
    #[error("Multiple source fields not supported for transformation: {0}")]
    MultipleSourcesNotSupported(String),

    #[error("Invalid multi-source Concatenate mapping: {0}")]
    InvalidConcatenate(String),
    #[error("Invalid RenameColumn mapping: {0}")]
    InvalidRename(String),

    #[error("Invalid output mode: {0}")]
    InvalidOutputMode(String),
}

/// Backend-neutral mapping output decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MappingOutputIntent {
    Replace,
    NewColumn,
    CustomColumn(String),
}

/// Backend-neutral mapping transformation intent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingTransformIntent {
    pub transformation_type: String,
    pub source_column: String,
    pub multi_source_columns: Option<Vec<String>>,
    pub source_label: String,
    pub target_field: String,
    pub params: HashMap<String, String>,
    pub where_clause: Option<String>,
    pub output_mode: MappingOutputIntent,
}

/// Pipeline-free planner for mapping-to-transformation decisions.
pub struct MappingTransformPlanner;

impl MappingTransformPlanner {
    /// Build a backend-neutral transformation intent from mapping data only.
    pub fn intent_from_mapping(
        mapping: &FieldMapping,
    ) -> Result<MappingTransformIntent, MappingPlanError> {
        intent_from_mapping(mapping)
    }
}

fn intent_from_mapping(mapping: &FieldMapping) -> Result<MappingTransformIntent, MappingPlanError> {
    let (source_column, multi_source_columns) = match &mapping.source_field {
        FieldReference::Single(field) => (field.clone(), None),
        FieldReference::Multiple(fields) if mapping.transformation_type == CONCATENATE_TRANSFORMATION => {
            validate_multi_source_concat(mapping, fields)?;
            (fields[0].clone(), Some(fields.clone()))
        }
        FieldReference::Multiple(_) => {
            return Err(MappingPlanError::MultipleSourcesNotSupported(
                mapping.transformation_type.clone(),
            ));
        }
    };
    if mapping.transformation_type == RENAME_COLUMN_TRANSFORMATION {
        validate_mapping_rename(mapping)?;
    }
    Ok(MappingTransformIntent {
        transformation_type: mapping.transformation_type.clone(),
        source_column,
        multi_source_columns,
        source_label: source_column_description(mapping),
        target_field: mapping.target_field.clone(),
        params: mapping_params(mapping),
        where_clause: mapping.where_clause.clone(),
        output_mode: mapping_output_intent(mapping)?,
    })
}

fn validate_multi_source_concat(
    mapping: &FieldMapping,
    fields: &[String],
) -> Result<(), MappingPlanError> {
    if fields.len() < 2 || fields.iter().any(|field| field.trim().is_empty()) {
        return Err(MappingPlanError::InvalidConcatenate(
            "at least two non-empty source columns are required".to_string(),
        ));
    }
    if let Some(params) = &mapping.params {
        for (name, value) in params {
            if name != "separator" || !value.is_string() {
                return Err(MappingPlanError::InvalidConcatenate(
                    "only a string separator parameter is supported".to_string(),
                ));
            }
        }
    }
    Ok(())
}

fn validate_mapping_rename(mapping: &FieldMapping) -> Result<(), MappingPlanError> {
    if !matches!(mapping.source_field, FieldReference::Single(_))
        || !mapping.params.as_ref().is_some_and(|params| {
            params.len() == 1
                && params.get("new_name").and_then(serde_json::Value::as_str)
                    == Some(mapping.target_field.as_str())
        })
    {
        return Err(MappingPlanError::InvalidRename(
            "expected one source field and new_name equal to target_field".to_string(),
        ));
    }
    Ok(())
}

fn mapping_params(mapping: &FieldMapping) -> HashMap<String, String> {
    mapping
        .params
        .as_ref()
        .map(json_params_to_string)
        .unwrap_or_default()
}

fn mapping_output_intent(mapping: &FieldMapping) -> Result<MappingOutputIntent, MappingPlanError> {
    if let Some(explicit_mode) = &mapping.output_mode {
        return explicit_output_intent(explicit_mode);
    }

    let source_column = source_column_description(mapping);
    if mapping.target_field != source_column {
        Ok(MappingOutputIntent::CustomColumn(
            mapping.target_field.clone(),
        ))
    } else {
        Ok(MappingOutputIntent::Replace)
    }
}

fn explicit_output_intent(mode: &str) -> Result<MappingOutputIntent, MappingPlanError> {
    let trimmed = mode.trim();
    if trimmed.is_empty() {
        return Err(MappingPlanError::InvalidOutputMode(mode.to_string()));
    }

    match normalized_output_mode(trimmed).as_str() {
        OUTPUT_MODE_REPLACE => Ok(MappingOutputIntent::Replace),
        OUTPUT_MODE_NEW_COLUMN => Ok(MappingOutputIntent::NewColumn),
        _ => Ok(MappingOutputIntent::CustomColumn(trimmed.to_string())),
    }
}

fn normalized_output_mode(mode: &str) -> String {
    mode.chars()
        .filter(|character| *character != '_' && *character != '-')
        .flat_map(char::to_lowercase)
        .collect()
}

fn source_column_description(mapping: &FieldMapping) -> String {
    match &mapping.source_field {
        FieldReference::Single(field) => field.clone(),
        FieldReference::Multiple(fields) => fields.join(MULTIPLE_SOURCE_LABEL_DELIMITER),
    }
}


/// Pipeline-free mapping parser core.
pub struct MappingCoreParser;

impl MappingCoreParser {
    /// Parse Nickel mapping content into a `MappingDocument` without global registry validation.
    pub fn parse_unvalidated(content: &str) -> Result<MappingDocument, MappingParseError> {
        seaglass_config_nickel::evaluate_mapping_strict_str(content).map_err(MappingParseError::from)
    }

    /// Parse Nickel mapping content and validate it against caller-provided metadata.
    pub fn parse_with_metadata(
        content: &str,
        all_transformations: &[TransformationMetadata],
    ) -> Result<MappingDocument, MappingParseError> {
        let doc = Self::parse_unvalidated(content)?;
        Self::validate_document_with_metadata(&doc, all_transformations)?;
        Ok(doc)
    }

    /// Deserialize inline JSON mapping content and validate it against caller-provided metadata.
    pub fn parse_json_inline_with_metadata(
        content: &str,
        all_transformations: &[TransformationMetadata],
    ) -> Result<MappingDocument, MappingParseError> {
        let doc: MappingDocument = serde_json::from_str(content)?;
        Self::validate_document_with_metadata(&doc, all_transformations)?;
        Ok(doc)
    }

    /// Validate a mapping document against a known set of transformations.
    pub fn validate_document_with_metadata(
        doc: &MappingDocument,
        all_transformations: &[TransformationMetadata],
    ) -> Result<(), MappingParseError> {
        validate_document_shape(doc)?;
        validate_transform_references(doc, all_transformations)?;
        validate_unique_target_fields(doc)?;
        Ok(())
    }

    /// Validate transformation parameters against metadata.
    pub fn validate_transform_params_with_metadata(
        transform_type: &str,
        params: &Option<seaglass_types::mapping_schema::MappingJsonMap>,
        metadata: &TransformationMetadata,
    ) -> Result<(), MappingParseError> {
        let required_params: Vec<&str> = metadata
            .parameters
            .iter()
            .filter(|parameter| parameter.required)
            .map(|parameter| parameter.name.as_str())
            .collect();

        let Some(params) = params.as_ref() else {
            if required_params.is_empty() {
                return Ok(());
            }
            return Err(MappingParseError::MissingField(format!(
                "{} requires parameters: {}",
                transform_type,
                required_params.join(", ")
            )));
        };

        for required in required_params {
            if !params.contains_key(required) {
                return Err(MappingParseError::MissingField(format!(
                    "{transform_type} requires '{required}' parameter"
                )));
            }
        }
        for (name, value) in params {
            let Some(definition) = metadata
                .parameters
                .iter()
                .find(|definition| definition.name == *name)
            else {
                return Err(MappingParseError::SchemaValidation(format!(
                    "{transform_type} does not declare parameter {name:?}"
                )));
            };
            validate_parameter_value(transform_type, name, value, &definition.param_type)?;
        }

        Ok(())
    }

    /// Generate a Nickel mapping template from source and target fields.
    pub fn generate_template(source_fields: Vec<String>, target_fields: Vec<String>) -> String {
        generate_template(source_fields, target_fields)
    }
}

fn validate_document_shape(doc: &MappingDocument) -> Result<(), MappingParseError> {
    if doc.metadata.name.trim().is_empty() {
        return Err(MappingParseError::MissingField("metadata.name".to_string()));
    }
    if doc.metadata.version.trim().is_empty() {
        return Err(MappingParseError::MissingField(
            "metadata.version".to_string(),
        ));
    }
    if doc.mappings.is_empty() {
        return Err(MappingParseError::MissingField("mappings".to_string()));
    }
    for mapping in &doc.mappings {
        let source_fields = mapping.source_field.to_vec();
        if source_fields.is_empty() || source_fields.iter().any(|field| field.trim().is_empty()) {
            return Err(MappingParseError::InvalidFieldReference(
                "mapping source fields must not be empty".to_string(),
            ));
        }
        if mapping.target_field.trim().is_empty() {
            return Err(MappingParseError::InvalidFieldReference(
                "mapping target field must not be empty".to_string(),
            ));
        }
        if mapping.transformation_type.trim().is_empty() {
            return Err(MappingParseError::InvalidTransform(
                "mapping transformation type must not be empty".to_string(),
            ));
        }
    }
    Ok(())
}

fn validate_parameter_value(
    transform_type: &str,
    name: &str,
    value: &serde_json::Value,
    parameter_type: &ParameterType,
) -> Result<(), MappingParseError> {
    let valid = match parameter_type {
        ParameterType::String
        | ParameterType::Column
        | ParameterType::Regex
        | ParameterType::DateFormat => value.is_string(),
        ParameterType::Number { min, max } => value.as_f64().is_some_and(|number| {
            min.is_none_or(|bound| number >= bound) && max.is_none_or(|bound| number <= bound)
        }),
        ParameterType::Integer { min, max } => value.as_i64().is_some_and(|number| {
            min.is_none_or(|bound| number >= bound) && max.is_none_or(|bound| number <= bound)
        }),
        ParameterType::Boolean => value.is_boolean(),
        ParameterType::Enum { options } => value
            .as_str()
            .is_some_and(|selected| options.iter().any(|option| option == selected)),
    };
    if valid {
        return Ok(());
    }
    Err(MappingParseError::SchemaValidation(format!(
        "{transform_type} parameter {name:?} has an invalid type or value"
    )))
}

fn validate_transform_references(
    doc: &MappingDocument,
    all_transformations: &[TransformationMetadata],
) -> Result<(), MappingParseError> {
    for mapping in &doc.mappings {
        if mapping.transformation_type == RENAME_COLUMN_TRANSFORMATION {
            validate_mapping_rename(mapping)
                .map_err(|error| MappingParseError::SchemaValidation(error.to_string()))?;
            continue;
        }
        let Some(metadata) = all_transformations
            .iter()
            .find(|metadata| metadata.name == mapping.transformation_type)
        else {
            return Err(MappingParseError::InvalidTransform(format!(
                "Invalid transformation: {}",
                mapping.transformation_type
            )));
        };

        if let FieldReference::Multiple(fields) = &mapping.source_field {
            if mapping.transformation_type == CONCATENATE_TRANSFORMATION {
                validate_multi_source_concat(mapping, fields)
                    .map_err(|error| MappingParseError::SchemaValidation(error.to_string()))?;
                continue;
            }
        }
        MappingCoreParser::validate_transform_params_with_metadata(
            &mapping.transformation_type,
            &mapping.params,
            metadata,
        )?;
    }

    Ok(())
}

fn validate_unique_target_fields(doc: &MappingDocument) -> Result<(), MappingParseError> {
    let mut target_fields = HashSet::new();
    for mapping in &doc.mappings {
        if !target_fields.insert(mapping.target_field.as_str()) {
            return Err(MappingParseError::InvalidFieldReference(format!(
                "Duplicate target field: {}",
                mapping.target_field
            )));
        }
    }

    Ok(())
}

/// Generate a Nickel mapping template from source and target fields.
pub fn generate_template(source_fields: Vec<String>, target_fields: Vec<String>) -> String {
    let stdlib = seaglass_config_nickel::stdlib::MAPPINGS;
    let mapping_calls = matching_mapping_calls(&source_fields, &target_fields);
    let unmatched = unmatched_target_placeholders(&source_fields, &target_fields);
    let mappings_str = format_mapping_block(mapping_calls, unmatched);

    format!(
        r#"let M = {stdlib} in
{{
  metadata = {{ name = "Generated Mapping Template", version = "1.0", description = "Auto-generated mapping template" }},
  source = {{ format = "csv" }},
  target = {{ format = "csv" }},
  mappings = [
{mappings_str}
  ],
}}"#
    )
}

fn matching_mapping_calls(source_fields: &[String], target_fields: &[String]) -> Vec<String> {
    let mut mapping_calls = Vec::with_capacity(source_fields.len());
    for source_field in source_fields {
        if target_fields.contains(source_field) {
            mapping_calls.push(format!(
                "    M.rename \"{}\" \"{}\",",
                escape_ncl_string(source_field),
                escape_ncl_string(source_field)
            ));
        }
    }
    mapping_calls
}

fn unmatched_target_placeholders(
    source_fields: &[String],
    target_fields: &[String],
) -> Vec<String> {
    let mut unmatched = Vec::with_capacity(target_fields.len());
    for target_field in target_fields {
        if !source_fields.contains(target_field) {
            unmatched.push(format!(
                "    # M.rename \"?\" \"{}\",",
                escape_ncl_string(target_field)
            ));
        }
    }
    unmatched
}

fn format_mapping_block(mapping_calls: Vec<String>, unmatched: Vec<String>) -> String {
    let mut mappings_str = mapping_calls.join("\n");
    if !unmatched.is_empty() {
        if !mappings_str.is_empty() {
            mappings_str.push('\n');
        }
        mappings_str.push_str("    # Unmatched target fields:\n");
        mappings_str.push_str(&unmatched.join("\n"));
    }
    if mappings_str.is_empty() {
        return "    # Add mappings here".to_string();
    }
    mappings_str
}

/// Escape a string for use inside Nickel double-quoted strings.
pub fn escape_ncl_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// Extract field names from JSON schema content.
pub fn extract_fields_from_schema_content(content: &str) -> Result<Vec<String>, MappingParseError> {
    let schema: serde_json::Value = serde_json::from_str(content)?;
    let mut fields = Vec::with_capacity(
        schema
            .get("properties")
            .and_then(|properties| properties.as_object())
            .map_or(0, serde_json::Map::len),
    );
    if let Some(properties) = schema
        .get("properties")
        .and_then(|properties| properties.as_object())
    {
        for field_name in properties.keys() {
            fields.push(field_name.clone());
        }
    }

    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;
    use seaglass_registry_model::{
        ParameterDef, ParameterType, RegistryOutputMode, TransformationCategory, UiHint,
    };
    use seaglass_types::mapping_schema::{
        DataEndpoint, DataFormat, FieldMapping, FieldReference, MappingJsonMap, MappingMetadata,
    };

    const TEST_TRANSFORM: &str = "UpperCase";
    const REQUIRED_PARAM: &str = "value";


    fn metadata(required: bool) -> TransformationMetadata {
        TransformationMetadata {
            name: TEST_TRANSFORM.to_string(),
            category: TransformationCategory::String,
            description: "test transform".to_string(),
            parameters: vec![ParameterDef {
                name: REQUIRED_PARAM.to_string(),
                param_type: ParameterType::String,
                required,
                default_value: None,
                description: "required value".to_string(),
                validation: None,
                ui_hint: UiHint::TextField,
            }],
            output_modes: vec![RegistryOutputMode::Replace],
            examples: Vec::new(),
            validation_rules: Vec::new(),
            performance_hints: Default::default(),
            memory_hints: Default::default(),
        }
    }

    fn document(transform: &str) -> MappingDocument {
        MappingDocument {
            metadata: MappingMetadata {
                name: "test".to_string(),
                version: "1".to_string(),
                description: None,
                author: None,
                created_at: None,
            },
            source: DataEndpoint {
                format: DataFormat::Csv,
                schema: None,
                options: None,
            },
            target: DataEndpoint {
                format: DataFormat::Csv,
                schema: None,
                options: None,
            },
            mappings: vec![field_mapping("source", "target", transform)],
            validation: None,
        }
    }

    fn field_mapping(source: &str, target: &str, transform: &str) -> FieldMapping {
        FieldMapping {
            source_field: FieldReference::Single(source.to_string()),
            target_field: target.to_string(),
            transformation_type: transform.to_string(),
            params: None,
            where_clause: None,
            output_mode: None,
        }
    }


    #[test]
    fn nickel_mapping_parser_rejects_unknown_authored_fields() {
        let source = r#"{
          metadata = { name = "Customers", version = "1.0.0" },
          source = { format = "csv" },
          target = { format = "csv" },
          mappings = [{ source_field = "name", target_field = "name_upper", transformation_type = "UpperCase" }],
        }"#;
        let doc = MappingCoreParser::parse_unvalidated(source)
            .expect("strict authored mapping should deserialize");
        assert_eq!(doc.mappings[0].target_field, "name_upper");
        let unknown = source.replace("target_field = \"name_upper\",", "target_field = \"name_upper\", legacy_field = true,");
        let error = MappingCoreParser::parse_unvalidated(&unknown)
            .expect_err("unknown mapping field must not be discarded");
        assert!(error.to_string().contains("legacy_field"), "{error}");
    }

    #[test]
    fn validate_document_accepts_known_transform() {
        let doc = document(TEST_TRANSFORM);
        let metadata = vec![metadata(false)];

        let result = MappingCoreParser::validate_document_with_metadata(&doc, &metadata);

        assert!(result.is_ok());
    }

    #[test]
    fn metadata_validation_owner_accepts_known_transform() {
        let doc = document(TEST_TRANSFORM);
        let metadata = vec![metadata(false)];

        let result = metadata_validation_owner::validate_document_with_metadata(&doc, &metadata);

        assert!(result.is_ok());
    }

    #[test]
    fn validate_document_rejects_unknown_transform() {
        let doc = document("Missing");
        let metadata = vec![metadata(false)];

        let result = MappingCoreParser::validate_document_with_metadata(&doc, &metadata);

        assert!(matches!(
            result,
            Err(MappingParseError::InvalidTransform(_))
        ));
    }

    #[test]
    fn metadata_validation_owner_rejects_unknown_transform() {
        let doc = document("Missing");
        let metadata = vec![metadata(false)];

        let result = metadata_validation_owner::validate_document_with_metadata(&doc, &metadata);

        assert!(matches!(
            result,
            Err(MappingParseError::InvalidTransform(_))
        ));
    }

    #[test]
    fn validate_document_rejects_missing_required_param() {
        let doc = document(TEST_TRANSFORM);
        let metadata = vec![metadata(true)];

        let result = MappingCoreParser::validate_document_with_metadata(&doc, &metadata);

        assert!(matches!(result, Err(MappingParseError::MissingField(_))));
    }

    #[test]
    fn validate_document_accepts_required_param() {
        let mut doc = document(TEST_TRANSFORM);
        let mut params = MappingJsonMap::new();
        let previous = params.insert(
            REQUIRED_PARAM.to_string(),
            serde_json::Value::String("ok".to_string()),
        );
        doc.mappings[0].params = Some(params);
        let metadata = vec![metadata(true)];

        let result = MappingCoreParser::validate_document_with_metadata(&doc, &metadata);

        assert!(previous.is_none());
        assert!(result.is_ok());
    }

    #[test]
    fn validate_document_rejects_duplicate_targets() {
        let mut doc = document(TEST_TRANSFORM);
        let duplicate = doc.mappings[0].clone();
        doc.mappings.push(duplicate);
        let metadata = vec![metadata(false)];

        let result = MappingCoreParser::validate_document_with_metadata(&doc, &metadata);

        assert!(matches!(
            result,
            Err(MappingParseError::InvalidFieldReference(_))
        ));
    }

    #[test]
    fn generate_template_escapes_special_chars() {
        let template = generate_template(
            vec!["field\\name".to_string()],
            vec!["field\\name".to_string(), "field\"quote".to_string()],
        );

        assert!(template.contains("field\\\\name"));
        assert!(template.contains("field\\\"quote"));
    }

    #[test]
    fn extract_fields_from_schema_content_reads_properties() {
        let schema = r#"{"properties":{"name":{"type":"string"},"age":{"type":"number"}}}"#;

        let fields = extract_fields_from_schema_content(schema);
        let mut fields = match fields {
            Ok(values) => values,
            Err(error) => panic!("schema fields should parse: {error}"),
        };
        fields.sort();

        assert_eq!(fields, vec!["age".to_string(), "name".to_string()]);
    }

    #[test]
    fn extract_fields_from_schema_content_rejects_malformed_json() {
        let fields = extract_fields_from_schema_content("{");

        assert!(matches!(fields, Err(MappingParseError::JsonError(_))));
    }
}
