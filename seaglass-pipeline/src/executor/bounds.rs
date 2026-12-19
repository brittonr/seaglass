//! Pure execution sink limits, shape validation, and policy admission checks.

type ExecError = super::ExecutorError;
type ExecOptions = super::ExecutionOptions;
type SinkPlan = super::planner::ExecutionSinkPlan;
type SinkPolicyKind = super::planner::SinkPolicy;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ExecutionSinkLimits {
    pub(super) max_rows: usize,
    pub(super) max_columns: usize,
    pub(super) max_schema_fields: usize,
    pub(super) max_estimated_bytes: usize,
}

impl Default for ExecutionSinkLimits {
    fn default() -> Self {
        Self::standard()
    }
}

impl ExecutionSinkLimits {
    pub(super) const fn standard() -> Self {
        Self {
            max_rows: super::DEFAULT_EXECUTION_SINK_MAX_ROWS,
            max_columns: super::DEFAULT_EXECUTION_SINK_MAX_COLUMNS,
            max_schema_fields: super::DEFAULT_EXECUTION_SINK_MAX_SCHEMA_FIELDS,
            max_estimated_bytes: super::DEFAULT_EXECUTION_SINK_MAX_ESTIMATED_BYTES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ExecutionSinkShape {
    pub(super) row_count: usize,
    pub(super) column_count: usize,
    pub(super) schema_field_count: usize,
    pub(super) estimated_byte_count: usize,
    pub(super) has_empty_column_name: bool,
}

impl ExecutionSinkShape {
    pub(super) fn from_dataframe(dataframe: &polars::prelude::DataFrame) -> Self {
        let row_count = dataframe.height();
        let column_count = dataframe.width();
        let schema_field_count = dataframe.columns().len();
        let estimated_byte_count = dataframe.estimated_size();
        let has_empty_column_name = dataframe
            .columns()
            .iter()
            .any(|column| column.name().as_str().trim().is_empty());
        Self {
            row_count,
            column_count,
            schema_field_count,
            estimated_byte_count,
            has_empty_column_name,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ExecutionSinkPolicyRequest<'a> {
    pub(super) pipeline: &'a crate::schema::Pipeline,
    pub(super) plan: &'a SinkPlan,
    pub(super) limits: ExecutionSinkLimits,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ExecutionSinkResultRequest<'a> {
    pub(super) sink: SinkPolicyKind,
    pub(super) output: &'a seaglass_dataframe_model::shared_df::SharedDataFrame,
    pub(super) limits: ExecutionSinkLimits,
}

/// Configurable execution sink bounds, with caller-requested overrides.
pub(super) fn execution_sink_limits(options: &ExecOptions) -> ExecutionSinkLimits {
    let defaults = ExecutionSinkLimits::standard();
    ExecutionSinkLimits {
        max_rows: options.max_output_rows.unwrap_or(defaults.max_rows),
        max_estimated_bytes: options
            .max_output_estimated_bytes
            .unwrap_or(defaults.max_estimated_bytes),
        ..defaults
    }
}

pub(super) fn validate_execution_sink_policy(
    request: ExecutionSinkPolicyRequest<'_>,
) -> Result<(), ExecError> {
    validate_execution_sink_limits(request.limits)?;
    if matches!(request.plan.policy, SinkPolicyKind::StreamingFile) {
        validate_streaming_file_sink_policy(request.pipeline, request.plan.allow_overwrite)?;
    }
    validate_shared_execution_sink_plan(request.plan)?;
    if matches!(request.plan.policy, SinkPolicyKind::NativeFile) {
        return validate_native_file_sink_policy(request.pipeline, request.plan.allow_overwrite);
    }
    Ok(())
}

pub(super) fn validate_shared_execution_sink_plan(plan: &SinkPlan) -> Result<(), ExecError> {
    let decision =
        seaglass_registry_model::evaluate_shared_sink_policy(&plan.shared_policy_facts());
    if decision.admitted {
        return Ok(());
    }
    Err(ExecError::Configuration(format!(
        "shared sink admission denied {:?}: {}",
        decision.denial_class,
        decision
            .diagnostic
            .unwrap_or_else(|| "no diagnostic".to_string())
    )))
}

pub(super) fn validate_native_file_sink_policy(
    pipeline: &crate::schema::Pipeline,
    is_overwrite_allowed: bool,
) -> Result<(), ExecError> {
    let output_file = pipeline.io.output_file().ok_or_else(|| {
        ExecError::Configuration("No output file specified for native file sink".to_string())
    })?;
    let output_path = super::RelativeOutputPath::try_from(output_file)?;
    super::output_path_policy::validate_default_output_path(&output_path, is_overwrite_allowed)?;
    Ok(())
}

pub(super) fn validate_streaming_file_sink_policy(
    pipeline: &crate::schema::Pipeline,
    is_overwrite_allowed: bool,
) -> Result<(), ExecError> {
    let output_file = pipeline.io.output_file().ok_or_else(|| {
        ExecError::Configuration("No output file specified for streaming mode".to_string())
    })?;
    let output_path = super::RelativeOutputPath::try_from(output_file)?;
    super::output_path_policy::validate_default_output_path(&output_path, is_overwrite_allowed)
        .map_err(super::output_path_policy::streaming_overwrite_rejection)?;
    crate::streaming::writer::validate_streaming_sink_policy(
        crate::streaming::writer::StreamingSinkPolicyRequest {
            file_path: &output_path,
            format: pipeline.io.output_format.as_str(),
            limits: crate::streaming::writer::StreamingSinkLimits::default(),
        },
    )?;
    Ok(())
}

pub(super) fn validate_execution_sink_result(
    request: ExecutionSinkResultRequest<'_>,
) -> Result<(), ExecError> {
    let _ = request.sink;
    let shape = ExecutionSinkShape::from_dataframe(request.output.as_ref());
    validate_execution_sink_shape(shape, request.limits)
}

pub(super) fn validate_execution_sink_limits(limits: ExecutionSinkLimits) -> Result<(), ExecError> {
    if limits.max_columns == 0 {
        return Err(ExecError::Configuration(
            "execution sink max_columns must be positive".to_string(),
        ));
    }
    if limits.max_schema_fields == 0 {
        return Err(ExecError::Configuration(
            "execution sink max_schema_fields must be positive".to_string(),
        ));
    }
    Ok(())
}

pub(super) fn validate_execution_sink_shape(
    shape: ExecutionSinkShape,
    limits: ExecutionSinkLimits,
) -> Result<(), ExecError> {
    debug_assert_ne!(limits.max_columns, 0);
    debug_assert_ne!(limits.max_schema_fields, 0);
    if shape.has_empty_column_name {
        return Err(ExecError::Configuration(format!(
            "execution sink schema contains an empty column name ({})",
            super::errors::EMPTY_COLUMN_NAME_HINT
        )));
    }
    if shape.row_count > limits.max_rows {
        return Err(ExecError::OutputRowLimitExceeded {
            rows: saturating_usize_to_u64(shape.row_count),
            limit: saturating_usize_to_u64(limits.max_rows),
        });
    }
    if shape.column_count > limits.max_columns {
        return Err(ExecError::Configuration(format!(
            "execution sink has {} columns, exceeding limit {}",
            shape.column_count, limits.max_columns
        )));
    }
    if shape.schema_field_count > limits.max_schema_fields {
        return Err(ExecError::Configuration(format!(
            "execution sink has {} schema fields, exceeding limit {}",
            shape.schema_field_count, limits.max_schema_fields
        )));
    }
    if shape.estimated_byte_count > limits.max_estimated_bytes {
        return Err(ExecError::MemoryBudgetExceeded {
            requested_bytes: saturating_usize_to_u64(shape.estimated_byte_count),
            limit_bytes: saturating_usize_to_u64(limits.max_estimated_bytes),
        });
    }
    Ok(())
}

pub(super) fn saturating_usize_to_u64(value: usize) -> u64 {
    match u64::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u64::MAX,
    }
}
