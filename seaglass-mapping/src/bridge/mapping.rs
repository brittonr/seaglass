//! Functional core: pure mapping transformation logic

use crate::{MappingParser, TransformGenerator};
use polars::prelude::{col, lit, when, Expr};
use seaglass_registry_model::{
    ComputationalComplexity, Example, ExecutionTimeCategory, MemoryHints, ParameterDef,
    ParameterType, PerformanceHints, RegistryError, RegistryOutputMode as OutputMode,
    TransformationArgs, TransformationCategory, TransformationMetadata, UiHint,
};
use seaglass_types::errors::{ParamValidationError, SchemaError};
use seaglass_types::registry::TransformationDefinition;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Mapping transformation - apply field mappings from a mapping document
pub struct MappingTransformation;

impl TransformationDefinition for MappingTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "Mapping".to_string(),
            category: TransformationCategory::Data,
            description: "Apply field mappings from a mapping document (TOML/JSON)".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "mapping_source".to_string(),
                    param_type: ParameterType::Enum {
                        options: vec!["file".to_string(), "inline".to_string()],
                    },
                    required: true,
                    default_value: Some("file".to_string()),
                    description: "Source of the mapping: 'file' (path) or 'inline' (JSON)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::Select,
                },
                ParameterDef {
                    name: "mapping_path".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Path to mapping document file (when mapping_source=file)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::FileInput,
                },
                ParameterDef {
                    name: "mapping_content".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Inline mapping document as JSON (when mapping_source=inline)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::TextArea,
                },
                ParameterDef {
                    name: "field".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description:
                        "Specific field to map (optional, maps all fields if not specified)"
                            .to_string(),
                    validation: None,
                    ui_hint: UiHint::ColumnSelector,
                },
            ],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "customer_id: 123, full_name: John Doe".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert("mapping_source".to_string(), "file".to_string());
                    map.insert(
                        "mapping_path".to_string(),
                        "mappings/customer.ncl".to_string(),
                    );
                    map
                },
                output: "id: 123, first_name: John, last_name: Doe".to_string(),
                description: Some("Apply customer field mappings from file".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints::moderate_complex(),
            memory_hints: MemoryHints::moderate_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let mapping_source = args
            .params
            .get("mapping_source")
            .map(|s| s.as_str())
            .unwrap_or("file");

        let mapping_doc = Self::execute_parse_mapping_document(mapping_source, &args.params)?;

        // Check if we're mapping a specific field
        if let Some(field_name) = args.params.get("field") {
            Self::execute_single_field_mapping(&mapping_doc, field_name, &args.column)
        } else {
            Self::execute_full_document_mapping(&mapping_doc)
        }
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        let mapping_source = params
            .get("mapping_source")
            .map(|s| s.as_str())
            .unwrap_or("file");

        match mapping_source {
            "file" => {
                if !params.contains_key("mapping_path") {
                    return Err(ParamValidationError::MissingParameter(
                        "mapping_path".to_string(),
                    ));
                }
            }
            "inline" => {
                if !params.contains_key("mapping_content") {
                    return Err(ParamValidationError::MissingParameter(
                        "mapping_content".to_string(),
                    ));
                }

                // Validate that the content is valid JSON mapping
                if let Some(content) = params.get("mapping_content") {
                    if let Err(e) = MappingParser::parse_json_inline(content) {
                        return Err(ParamValidationError::InvalidParameter {
                            parameter: "mapping_content".to_string(),
                            message: format!("Invalid mapping content: {e}"),
                        });
                    }
                }
            }
            _ => {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "mapping_source".to_string(),
                    message: "Must be 'file' or 'inline'".to_string(),
                });
            }
        }

        Ok(())
    }
}

impl MappingTransformation {
    /// Parse mapping document from file or inline content.
    fn execute_parse_mapping_document(
        mapping_source: &str,
        params: &HashMap<String, String>,
    ) -> Result<Arc<seaglass_types::mapping_schema::MappingDocument>, SchemaError> {
        match mapping_source {
            "file" => {
                let content =
                    params
                        .get("mapping_path")
                        .ok_or_else(|| SchemaError::MissingParameter {
                            transformation: "Mapping".to_string(),
                            parameter: "mapping_path".to_string(),
                        })?;

                let doc = MappingParser::parse_json_inline(content)
                    .or_else(|_| MappingParser::parse(content))
                    .map_err(|e| SchemaError::InvalidParameterValue {
                        parameter: "mapping_path".to_string(),
                        value: content.clone(),
                        reason: format!("Failed to parse mapping content: {e}"),
                    })?;

                Ok(Arc::new(doc))
            }
            "inline" => {
                let content =
                    params
                        .get("mapping_content")
                        .ok_or_else(|| SchemaError::MissingParameter {
                            transformation: "Mapping".to_string(),
                            parameter: "mapping_content".to_string(),
                        })?;

                let doc = MappingParser::parse_json_inline(content).map_err(|e| {
                    SchemaError::InvalidParameterValue {
                        parameter: "mapping_content".to_string(),
                        value: content.clone(),
                        reason: format!("Failed to parse inline mapping: {e}"),
                    }
                })?;

                Ok(Arc::new(doc))
            }
            _ => Err(SchemaError::InvalidParameterValue {
                parameter: "mapping_source".to_string(),
                value: mapping_source.to_string(),
                reason: "Must be 'file' or 'inline'".to_string(),
            }),
        }
    }

    /// Handle mapping of a single field.
    fn execute_single_field_mapping(
        mapping_doc: &seaglass_types::mapping_schema::MappingDocument,
        field_name: &str,
        column: &str,
    ) -> Result<Expr, SchemaError> {
        for mapping in &mapping_doc.mappings {
            if let Some(source_field) = mapping.source_field.as_single() {
                if source_field == field_name || source_field == column {
                    return TransformGenerator::generate_polars_expr(mapping).map_err(|e| {
                        SchemaError::InvalidParameterValue {
                            parameter: "field".to_string(),
                            value: field_name.to_string(),
                            reason: format!("Failed to generate expression: {e}"),
                        }
                    });
                }
            }
        }
        Ok(col(column))
    }

    /// Handle full document mapping by returning a marker.
    fn execute_full_document_mapping(
        mapping_doc: &seaglass_types::mapping_schema::MappingDocument,
    ) -> Result<Expr, SchemaError> {
        let mapping_json =
            serde_json::to_string(mapping_doc).map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "mapping_document".to_string(),
                value: "MappingDocument".to_string(),
                reason: format!("Failed to serialize mapping document: {e}"),
            })?;
        Ok(lit(format!("__MAPPING__:{mapping_json}")))
    }
}

/// ValueMap transformation - map specific values to other values
pub struct ValueMapTransformation;

impl TransformationDefinition for ValueMapTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "ValueMap".to_string(),
            category: TransformationCategory::Data,
            description: "Map specific values to other values using a lookup table".to_string(),
            parameters: vec![
                ParameterDef {
                    name: "mappings".to_string(),
                    param_type: ParameterType::String,
                    required: true,
                    default_value: None,
                    description: "JSON object mapping source values to target values".to_string(),
                    validation: None,
                    ui_hint: UiHint::MappingEditor,
                },
                ParameterDef {
                    name: "default".to_string(),
                    param_type: ParameterType::String,
                    required: false,
                    default_value: None,
                    description: "Default value for unmapped entries (keeps original if not set)"
                        .to_string(),
                    validation: None,
                    ui_hint: UiHint::TextField,
                },
            ],
            output_modes: vec![OutputMode::Replace, OutputMode::NewColumn],
            examples: vec![Example {
                input: "status: active".to_string(),
                params: {
                    let mut map = HashMap::new();
                    map.insert(
                        "mappings".to_string(),
                        r#"{"active": "1", "inactive": "0"}"#.to_string(),
                    );
                    map.insert("default".to_string(), "-1".to_string());
                    map
                },
                output: "status: 1".to_string(),
                description: Some("Map status values to numeric codes".to_string()),
            }],
            validation_rules: vec![],
            performance_hints: PerformanceHints {
                complexity: ComputationalComplexity::Linear,
                parallel_safe: true,
                cache_friendly: true,
                execution_time: ExecutionTimeCategory::Fast,
                io_bound: false,
            },
            memory_hints: MemoryHints::low_memory(),
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        let mappings_json =
            args.params
                .get("mappings")
                .ok_or_else(|| SchemaError::MissingParameter {
                    transformation: "ValueMap".to_string(),
                    parameter: "mappings".to_string(),
                })?;

        // Parse the mappings
        let mappings: BTreeMap<String, serde_json::Value> = serde_json::from_str(mappings_json)
            .map_err(|e| SchemaError::InvalidParameterValue {
                parameter: "mappings".to_string(),
                value: mappings_json.clone(),
                reason: format!("Invalid JSON: {e}"),
            })?;

        let default_value = args.params.get("default");
        let col_expr = col(&args.column);

        // Build the when/then expression
        if mappings.is_empty() {
            return Ok(col_expr);
        }

        // We need to build the expression carefully to handle the type system
        // The approach is to build a nested if-then-else using Polars expressions

        // Convert all mappings to a vector
        let mapping_pairs: Vec<(String, String)> = mappings
            .iter()
            .map(|(from, to)| {
                let to_str = match to {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    serde_json::Value::Bool(b) => b.to_string(),
                    _ => to.to_string(),
                };
                (from.clone(), to_str)
            })
            .collect();

        // Build the expression from the inside out using nested when/then/otherwise
        let mut result_expr = if let Some(default) = default_value {
            lit(default.as_str())
        } else {
            col_expr.clone()
        };

        // Process mappings in reverse order to build nested expressions
        for (from, to) in mapping_pairs.into_iter().rev() {
            result_expr = when(col_expr.clone().eq(lit(from)))
                .then(lit(to))
                .otherwise(result_expr);
        }

        Ok(result_expr)
    }

    fn validate_params(
        &self,
        params: &HashMap<String, String>,
    ) -> Result<(), ParamValidationError> {
        if !params.contains_key("mappings") {
            return Err(ParamValidationError::MissingParameter(
                "mappings".to_string(),
            ));
        }

        // Validate JSON format
        if let Some(mappings_json) = params.get("mappings") {
            let result: Result<HashMap<String, serde_json::Value>, _> =
                serde_json::from_str(mappings_json);
            if let Err(e) = result {
                return Err(ParamValidationError::InvalidParameter {
                    parameter: "mappings".to_string(),
                    message: format!("Invalid JSON: {e}"),
                });
            }
        }

        Ok(())
    }
}

/// Register mapping-related transformations
/// Tiger Style: Return Result instead of using expect().
pub fn register_mapping_transformations(
) -> Result<(), RegistryError> {
    use seaglass_transformations::registry::register_transformation;

    register_transformation("Mapping", Box::new(MappingTransformation))?;

    register_transformation("ValueMap", Box::new(ValueMapTransformation))?;
    Ok(())
}
