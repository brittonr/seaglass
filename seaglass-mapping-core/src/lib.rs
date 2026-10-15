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
use seaglass_types::pipeline::{OutputMode, Transformation};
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
const DEFAULT_TRANSFORMATION_INDEX: u32 = 0;
const MULTIPLE_SOURCE_FACTORY_DELIMITER: &str = ",";
const MULTIPLE_SOURCE_LABEL_DELIMITER: &str = ", ";
const OUTPUT_MODE_NEW_COLUMN: &str = "newcolumn";
const OUTPUT_MODE_REPLACE: &str = "replace";

pub mod error_owner {
    pub use crate::{MappingParseError, MappingPlanError};
}

pub mod evaluator_owner {
    pub use crate::{MappingDocumentEvaluator, NickelMappingDocumentEvaluator};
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
    #[error("Transformation not found in registry: {0}")]
    TransformationNotFound(String),

    #[error("Multiple source fields not supported for transformation: {0}")]
    MultipleSourcesNotSupported(String),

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

    /// Compatibility adapter: lower a mapping intent into a pipeline transformation.
    pub fn transformation_from_mapping(
        mapping: &FieldMapping,
    ) -> Result<Transformation, MappingPlanError> {
        let intent = intent_from_mapping(mapping)?;
        transformation_from_intent(&intent)
    }
}

fn intent_from_mapping(mapping: &FieldMapping) -> Result<MappingTransformIntent, MappingPlanError> {
    Ok(MappingTransformIntent {
        transformation_type: mapping.transformation_type.clone(),
        source_column: source_column(mapping)?,
        source_label: source_column_description(mapping),
        target_field: mapping.target_field.clone(),
        params: mapping_params(mapping),
        where_clause: mapping.where_clause.clone(),
        output_mode: mapping_output_intent(mapping)?,
    })
}

fn transformation_from_intent(
    intent: &MappingTransformIntent,
) -> Result<Transformation, MappingPlanError> {
    Ok(Transformation {
        type_name: intent.transformation_type.parse().map_err(|_| {
            MappingPlanError::TransformationNotFound(intent.transformation_type.clone())
        })?,
        column: intent.source_column.clone(),
        description: format!(
            "Mapping: {} -> {}",
            intent.source_label, intent.target_field
        ),
        enabled: true,
        params: Some(intent.params.clone()),
        where_clause: intent.where_clause.clone(),
        validate: None,
        index: DEFAULT_TRANSFORMATION_INDEX,
        output_mode: pipeline_output_mode(&intent.output_mode),
    })
}

fn source_column(mapping: &FieldMapping) -> Result<String, MappingPlanError> {
    match &mapping.source_field {
        FieldReference::Single(field) => Ok(field.clone()),
        FieldReference::Multiple(_fields) => {
            if mapping.transformation_type.as_str() == CONCATENATE_TRANSFORMATION {
                Ok(String::new())
            } else {
                Err(MappingPlanError::MultipleSourcesNotSupported(
                    mapping.transformation_type.clone(),
                ))
            }
        }
    }
}

fn mapping_params(mapping: &FieldMapping) -> HashMap<String, String> {
    let Some(mapping_params) = &mapping.params else {
        return HashMap::new();
    };

    let mut converted = json_params_to_string(mapping_params);
    if mapping.transformation_type.as_str() == CONCATENATE_TRANSFORMATION {
        if let FieldReference::Multiple(fields) = &mapping.source_field {
            converted.insert(
                "columns".to_string(),
                fields.join(MULTIPLE_SOURCE_FACTORY_DELIMITER),
            );
        }
    }
    converted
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

fn pipeline_output_mode(intent: &MappingOutputIntent) -> OutputMode {
    match intent {
        MappingOutputIntent::Replace => OutputMode::Replace,
        MappingOutputIntent::NewColumn => OutputMode::NewColumn,
        MappingOutputIntent::CustomColumn(column) => OutputMode::CustomColumn(column.clone()),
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

/// Adapter port for turning mapping source text into an in-memory document.
pub trait MappingDocumentEvaluator {
    fn evaluate_mapping_source(&self, content: &str) -> Result<MappingDocument, MappingParseError>;
}

/// Compatibility Nickel evaluator used by legacy mapping parse helpers.
#[derive(Debug, Clone, Copy, Default)]
pub struct NickelMappingDocumentEvaluator;

impl MappingDocumentEvaluator for NickelMappingDocumentEvaluator {
    fn evaluate_mapping_source(&self, content: &str) -> Result<MappingDocument, MappingParseError> {
        seaglass_config_nickel::evaluate_mapping_str(content).map_err(MappingParseError::from)
    }
}

/// Pipeline-free mapping parser core.
pub struct MappingCoreParser;

impl MappingCoreParser {
    /// Parse Nickel mapping content into a `MappingDocument` without global registry validation.
    pub fn parse_unvalidated(content: &str) -> Result<MappingDocument, MappingParseError> {
        let evaluator = NickelMappingDocumentEvaluator;
        Self::parse_unvalidated_with_evaluator(content, &evaluator)
    }

    /// Parse mapping content with an explicit evaluator without global registry validation.
    pub fn parse_unvalidated_with_evaluator<E: MappingDocumentEvaluator + ?Sized>(
        content: &str,
        evaluator: &E,
    ) -> Result<MappingDocument, MappingParseError> {
        evaluator.evaluate_mapping_source(content)
    }

    /// Parse Nickel mapping content and validate it against caller-provided metadata.
    pub fn parse_with_metadata(
        content: &str,
        all_transformations: &[TransformationMetadata],
    ) -> Result<MappingDocument, MappingParseError> {
        let evaluator = NickelMappingDocumentEvaluator;
        Self::parse_with_metadata_and_evaluator(content, all_transformations, &evaluator)
    }

    /// Parse mapping content with an explicit evaluator and caller-provided metadata.
    pub fn parse_with_metadata_and_evaluator<E: MappingDocumentEvaluator + ?Sized>(
        content: &str,
        all_transformations: &[TransformationMetadata],
        evaluator: &E,
    ) -> Result<MappingDocument, MappingParseError> {
        let doc = Self::parse_unvalidated_with_evaluator(content, evaluator)?;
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
        let Some(metadata) = all_transformations
            .iter()
            .find(|metadata| metadata.name == mapping.transformation_type)
        else {
            return Err(MappingParseError::InvalidTransform(format!(
                "Invalid transformation: {}",
                mapping.transformation_type
            )));
        };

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

    #[derive(Debug, Clone, Copy)]
    enum EvaluatorMode {
        Document(&'static str),
        Failing(&'static str),
    }

    #[derive(Debug, Clone, Copy)]
    struct StaticMappingDocumentEvaluator {
        mode: EvaluatorMode,
    }

    impl StaticMappingDocumentEvaluator {
        fn with_transform(transform: &'static str) -> Self {
            Self {
                mode: EvaluatorMode::Document(transform),
            }
        }

        fn failing(message: &'static str) -> Self {
            Self {
                mode: EvaluatorMode::Failing(message),
            }
        }
    }

    impl MappingDocumentEvaluator for StaticMappingDocumentEvaluator {
        fn evaluate_mapping_source(
            &self,
            _content: &str,
        ) -> Result<MappingDocument, MappingParseError> {
            match self.mode {
                EvaluatorMode::Document(transform) => Ok(document(transform)),
                EvaluatorMode::Failing(message) => {
                    Err(MappingParseError::NickelError(message.to_string()))
                }
            }
        }
    }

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

    fn planned_transformation(mapping: &FieldMapping) -> Transformation {
        match MappingTransformPlanner::transformation_from_mapping(mapping) {
            Ok(transformation) => transformation,
            Err(error) => panic!("mapping transformation should plan: {error}"),
        }
    }

    #[test]
    fn transformation_intent_builds_custom_column_without_pipeline_lowering() {
        let mapping = field_mapping("name", "name_upper", "UpperCase");

        let intent = MappingTransformPlanner::intent_from_mapping(&mapping)
            .expect("mapping intent should plan without pipeline lowering");

        assert_eq!(intent.transformation_type, "UpperCase");
        assert_eq!(intent.source_column, "name");
        assert_eq!(intent.source_label, "name");
        assert_eq!(intent.target_field, "name_upper");
        assert!(matches!(
            intent.output_mode,
            MappingOutputIntent::CustomColumn(ref name) if name == "name_upper"
        ));
    }

    #[test]
    fn transformation_intent_rejects_empty_output_mode_before_adapter_lowering() {
        let mut mapping = field_mapping("name", "name", "UpperCase");
        mapping.output_mode = Some("   ".to_string());

        let result = MappingTransformPlanner::intent_from_mapping(&mapping);

        assert!(matches!(
            result,
            Err(MappingPlanError::InvalidOutputMode(_))
        ));
    }

    #[test]
    fn transformation_plan_builds_custom_column_without_registry() {
        let mapping = field_mapping("name", "name_upper", "UpperCase");

        let transformation = planned_transformation(&mapping);

        assert_eq!(transformation.type_name.as_str(), "UpperCase");
        assert_eq!(transformation.column, "name");
        assert!(matches!(
            transformation.output_mode,
            OutputMode::CustomColumn(ref name) if name == "name_upper"
        ));
    }

    #[test]
    fn transformation_plan_uses_explicit_replace_output_mode() {
        let mut mapping = field_mapping("name", "name_upper", "UpperCase");
        mapping.output_mode = Some("Replace".to_string());

        let transformation = planned_transformation(&mapping);

        assert!(matches!(transformation.output_mode, OutputMode::Replace));
    }

    #[test]
    fn transformation_plan_accepts_new_column_output_mode() {
        let mut mapping = field_mapping("name", "name", "UpperCase");
        mapping.output_mode = Some("new_column".to_string());

        let transformation = planned_transformation(&mapping);

        assert!(matches!(transformation.output_mode, OutputMode::NewColumn));
    }

    #[test]
    fn transformation_plan_rejects_empty_output_mode() {
        let mut mapping = field_mapping("name", "name", "UpperCase");
        mapping.output_mode = Some("   ".to_string());

        let result = MappingTransformPlanner::transformation_from_mapping(&mapping);

        assert!(matches!(
            result,
            Err(MappingPlanError::InvalidOutputMode(_))
        ));
    }

    #[test]
    fn transformation_plan_preserves_custom_type_for_catalog_adapter() {
        let mapping = field_mapping("name", "name", "MissingTransform");

        let transformation = planned_transformation(&mapping);

        assert_eq!(transformation.type_name.as_str(), "MissingTransform");
    }

    #[test]
    fn transformation_plan_rejects_multiple_sources_for_non_concat() {
        let mut mapping = field_mapping("name", "name", "UpperCase");
        mapping.source_field =
            FieldReference::Multiple(vec!["first".to_string(), "last".to_string()]);

        let result = MappingTransformPlanner::transformation_from_mapping(&mapping);

        assert!(matches!(
            result,
            Err(MappingPlanError::MultipleSourcesNotSupported(_))
        ));
    }

    #[test]
    fn transformation_plan_concatenate_sources_adds_columns_param() {
        let mut mapping = field_mapping("ignored", "full_name", CONCATENATE_TRANSFORMATION);
        mapping.source_field =
            FieldReference::Multiple(vec!["first".to_string(), "last".to_string()]);
        mapping.params = Some(MappingJsonMap::new());

        let transformation = planned_transformation(&mapping);

        assert_eq!(transformation.column, "");
        assert_eq!(
            transformation
                .params
                .and_then(|params| params.get("columns").cloned()),
            Some("first,last".to_string())
        );
    }

    #[test]
    fn parse_unvalidated_with_evaluator_accepts_document() {
        let evaluator = StaticMappingDocumentEvaluator::with_transform(TEST_TRANSFORM);

        let result = MappingCoreParser::parse_unvalidated_with_evaluator("ignored", &evaluator);

        let doc = match result {
            Ok(doc) => doc,
            Err(error) => panic!("explicit evaluator should parse mapping document: {error}"),
        };
        assert_eq!(doc.mappings[0].transformation_type, TEST_TRANSFORM);
    }

    #[test]
    fn parse_with_metadata_and_evaluator_validates_document() {
        let evaluator = StaticMappingDocumentEvaluator::with_transform(TEST_TRANSFORM);
        let metadata = vec![metadata(false)];

        let result =
            MappingCoreParser::parse_with_metadata_and_evaluator("ignored", &metadata, &evaluator);

        assert!(result.is_ok());
    }

    #[test]
    fn parse_unvalidated_with_evaluator_propagates_failure() {
        let evaluator = StaticMappingDocumentEvaluator::failing("nickel denied");

        let result = MappingCoreParser::parse_unvalidated_with_evaluator("ignored", &evaluator);

        assert!(matches!(result, Err(MappingParseError::NickelError(_))));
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
