//! Declarative Nickel pipeline synthesizer validated through Seaglass's strict evaluator.

const MAX_SYNTHESIS_OPERATIONS: usize = 128;
const SYNTHESIS_DIGEST_DOMAIN: &str = "seaglass.synthesized-pipeline.v1";

struct ActiveSchema {
    columns: Vec<String>,
}

struct CastSpec<'a> {
    column: &'a str,
    target_type: &'a str,
}

struct RangeSpec<'a> {
    column: &'a str,
    min: Option<f64>,
    max: Option<f64>,
    message: Option<&'a str>,
}

struct RenameSpec<'a> {
    column: &'a str,
    new_name: &'a str,
}

/// Deterministically synthesize a Nickel `.ncl` pipeline and verify it via strict evaluation.
pub fn synthesize_and_validate(
    request: &super::render::SynthesizePipelineRequest,
) -> Result<super::render::SynthesizePipelineResponse, super::render::SynthesisError> {
    let mut schema = ActiveSchema {
        columns: super::guards::validate_initial_columns(&request.input_columns)?,
    };
    if request.operations.len() > MAX_SYNTHESIS_OPERATIONS {
        return Err(super::guards::invalid_intent(format!(
            "too many operations ({}; max {MAX_SYNTHESIS_OPERATIONS})",
            request.operations.len()
        )));
    }
    let output_format = super::guards::normalize_output_format(request.output_format.as_deref())?;
    let node_name = super::guards::sanitize_label(
        request
            .pipeline_name
            .as_deref()
            .unwrap_or("Synthesized Pipeline"),
    )?;

    let mut steps = super::render::PipelineSnippets {
        transforms: Vec::new(),
        validations: Vec::new(),
        warnings: Vec::new(),
    };
    if request.operations.is_empty() {
        steps
            .warnings
            .push("no operations supplied; synthesized passthrough pipeline".to_string());
    }
    for operation in &request.operations {
        apply_operation(operation, &mut schema, &mut steps)?;
    }
    debug_assert_ne!(schema.columns.len(), 0);
    debug_assert_ne!(output_format, "");

    let pipeline_ncl = steps.build_nickel_document(super::render::NickelDocSpec {
        node_name: &node_name,
        output_format,
    });
    let _verified: seaglass_types::pipeline::Pipeline =
        seaglass_config_nickel::evaluate_pipeline_strict_str(&pipeline_ncl).map_err(|error| {
            super::render::SynthesisError::ValidationFailed {
                reason: error.to_string(),
            }
        })?;
    let plan_digest_b3 = super::codec::canonical_blake3_hex(SYNTHESIS_DIGEST_DOMAIN, &pipeline_ncl)
        .map_err(|error| super::render::SynthesisError::ValidationFailed {
            reason: error.to_string(),
        })?;

    Ok(super::render::SynthesizePipelineResponse {
        schema_version: super::render::SYNTHESIS_SCHEMA_VERSION.to_string(),
        pipeline_ncl,
        plan_digest_b3,
        validation_passed: true,
        warnings: steps.warnings,
    })
}

fn apply_operation(
    operation: &super::render::SynthesisOperation,
    schema: &mut ActiveSchema,
    steps: &mut super::render::PipelineSnippets,
) -> Result<(), super::render::SynthesisError> {
    debug_assert_ne!(schema.columns.len(), 0);
    match operation {
        super::render::SynthesisOperation::Trim { column } => {
            super::guards::require_active_column(&schema.columns, column)?;
            steps.push_simple_transform(super::render::SimpleTransformSpec {
                op_type: "Trim",
                column,
                description: "Trim whitespace",
            });
        }
        super::render::SynthesisOperation::Uppercase { column } => {
            super::guards::require_active_column(&schema.columns, column)?;
            steps.push_simple_transform(super::render::SimpleTransformSpec {
                op_type: "UpperCase",
                column,
                description: "Uppercase text",
            });
        }
        super::render::SynthesisOperation::FilterNonNull { column } => {
            super::guards::require_active_column(&schema.columns, column)?;
            steps.push_filter_transform(column);
        }
        super::render::SynthesisOperation::Cast {
            column,
            target_type,
        } => apply_cast(
            CastSpec {
                column,
                target_type,
            },
            &schema.columns,
            steps,
        )?,
        super::render::SynthesisOperation::ValidateNotNull { column, message } => {
            super::guards::require_active_column(&schema.columns, column)?;
            let fallback = format!("{column} must not be null");
            let msg = super::guards::sanitize_label(message.as_deref().unwrap_or(&fallback))?;
            steps.push_validation_rule(super::render::ValidationRuleSpec {
                name: &format!("not_null_{column}"),
                column,
                expression: &format!("{column} IS NOT NULL"),
                error_message: &msg,
            });
        }
        super::render::SynthesisOperation::ValidateRange {
            column,
            min,
            max,
            message,
        } => apply_validate_range(
            RangeSpec {
                column,
                min: *min,
                max: *max,
                message: message.as_deref(),
            },
            &schema.columns,
            steps,
        )?,
        super::render::SynthesisOperation::Rename { column, new_name } => {
            apply_rename(RenameSpec { column, new_name }, schema, steps)?;
        }
        super::render::SynthesisOperation::Select { columns } => {
            apply_select(columns, schema, steps)?;
        }
    }
    debug_assert_ne!(schema.columns.len(), 0);
    Ok(())
}

fn apply_cast(
    spec: CastSpec<'_>,
    active: &[String],
    steps: &mut super::render::PipelineSnippets,
) -> Result<(), super::render::SynthesisError> {
    debug_assert_ne!(active.len(), 0);
    super::guards::require_active_column(active, spec.column)?;
    let op_type = match spec.target_type.trim().to_ascii_lowercase().as_str() {
        "int" | "i64" | "integer" => "ToInt",
        "float" | "f64" | "double" => "ToFloat",
        "string" | "str" | "utf8" => "ToString",
        "bool" | "boolean" => "ToBoolean",
        "date" => "ToDate",
        "datetime" | "timestamp" => "ToDateTime",
        other => {
            return Err(super::guards::invalid_intent(format!(
                "unsupported cast target_type '{other}'"
            )));
        }
    };
    debug_assert_ne!(op_type, "");
    steps.push_simple_transform(super::render::SimpleTransformSpec {
        op_type,
        column: spec.column,
        description: &format!("Cast to {}", spec.target_type),
    });
    Ok(())
}

fn apply_validate_range(
    spec: RangeSpec<'_>,
    active: &[String],
    steps: &mut super::render::PipelineSnippets,
) -> Result<(), super::render::SynthesisError> {
    super::guards::require_active_column(active, spec.column)?;
    let expression = super::guards::build_range_expression(spec.column, spec.min, spec.max)?;
    let fallback = format!("{} out of allowed range", spec.column);
    let msg = super::guards::sanitize_label(spec.message.unwrap_or(&fallback))?;
    steps.push_validation_rule(super::render::ValidationRuleSpec {
        name: &format!("range_{}", spec.column),
        column: spec.column,
        expression: &expression,
        error_message: &msg,
    });
    Ok(())
}

fn apply_rename(
    spec: RenameSpec<'_>,
    schema: &mut ActiveSchema,
    steps: &mut super::render::PipelineSnippets,
) -> Result<(), super::render::SynthesisError> {
    debug_assert_ne!(schema.columns.len(), 0);
    super::guards::require_active_column(&schema.columns, spec.column)?;
    super::guards::validate_column_name(spec.new_name)?;
    if spec.column == spec.new_name {
        return Err(super::guards::invalid_intent(format!(
            "rename target '{}' must differ from source column",
            spec.new_name
        )));
    }
    if schema
        .columns
        .iter()
        .any(|existing| existing == spec.new_name)
    {
        return Err(super::guards::invalid_intent(format!(
            "rename target '{}' already exists in active schema",
            spec.new_name
        )));
    }
    steps.push_rename_transform(super::render::RenameTransformSpec {
        column: spec.column,
        new_name: spec.new_name,
    });
    for existing in &mut schema.columns {
        if existing == spec.column {
            *existing = spec.new_name.to_string();
        }
    }
    debug_assert!(schema.columns.iter().any(|name| name == spec.new_name));
    Ok(())
}

fn apply_select(
    columns: &[String],
    schema: &mut ActiveSchema,
    steps: &mut super::render::PipelineSnippets,
) -> Result<(), super::render::SynthesisError> {
    if columns.is_empty() {
        return Err(super::guards::invalid_intent(
            "select requires at least one column",
        ));
    }
    debug_assert_ne!(columns.len(), 0);
    let mut seen = std::collections::BTreeSet::new();
    for col in columns {
        super::guards::require_active_column(&schema.columns, col)?;
        if !seen.insert(col.as_str()) {
            return Err(super::guards::invalid_intent(format!(
                "duplicate column '{col}' in select"
            )));
        }
    }
    let dropped: Vec<String> = schema
        .columns
        .iter()
        .filter(|col| !seen.contains(col.as_str()))
        .cloned()
        .collect();
    if !dropped.is_empty() {
        steps.push_remove_columns_transform(&dropped);
    }
    steps.push_reorder_columns_transform(columns);
    schema.columns = columns.to_vec();
    debug_assert_eq!(schema.columns.len(), columns.len());
    Ok(())
}
