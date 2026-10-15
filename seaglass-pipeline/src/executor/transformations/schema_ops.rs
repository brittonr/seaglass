//! Schema modification transformations for the pipeline executor.
//!
//! **Executor-managed transforms**: RenameColumn, RemoveColumn, and ReorderColumns
//! bypass the global transformation registry. They operate directly on the
//! DataFrame (requiring `&mut` access or clone) and cannot be expressed as
//! a single Polars `Expr`, so they are handled here instead.

use crate::executor::ExecutorError;
use crate::schema::Transformation;
use polars::prelude::PlSmallStr;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_registry_model::{
    validate_capabilities, validate_data_plane_payload, validate_transform_plan, AbiError,
    AbiLimits, DataPlaneFormat, DataPlanePayload, ParameterDef, ParameterType, ProviderCapability,
    RegistryOutputMode, RunRequest, SinkRequest, SourceRequest, TableSchemaRef, TransformPlan,
    TransformPlanOp, TransformPlanStep, TransformationCategory, TransformationMetadata, UiHint,
};
use std::collections::HashSet;

const PARAM_COLUMNS: &str = "columns";
const PARAM_COLUMN_ORDER: &str = "column_order";
const PARAM_NEW_NAME: &str = "new_name";
const TRANSFORMATION_REMOVE_COLUMN: &str = "RemoveColumn";
const TRANSFORMATION_REORDER_COLUMNS: &str = "ReorderColumns";
const TRANSFORMATION_RENAME_COLUMN: &str = "RenameColumn";

/// Metadata for the static-native RenameColumn built-in.
pub fn rename_column_static_native_metadata() -> TransformationMetadata {
    let mut new_name = ParameterDef::required(PARAM_NEW_NAME, ParameterType::String);
    new_name.description = "New column name".to_string();
    new_name.ui_hint = UiHint::TextField;

    let mut metadata = TransformationMetadata::new(TRANSFORMATION_RENAME_COLUMN, vec![new_name]);
    metadata.category = TransformationCategory::Data;
    metadata.description = "Rename a column to a new name".to_string();
    metadata.output_modes = vec![RegistryOutputMode::Replace];
    metadata
}

/// Build a host-lowerable ABI plan for static-native schema built-ins.
///
/// This is the migration seam for executor-managed schema operations: pipeline
/// nodes stay as transformation invocations, while the engine lowers the
/// provider ABI plan to native DataFrame behavior.
pub fn schema_transform_plan_for_transformation(
    transformation: &Transformation,
) -> Result<TransformPlan, ExecutorError> {
    debug_assert!(
        !transformation.type_name.as_str().trim().is_empty(),
        "schema transformation type must not be empty"
    );

    let ops = match transformation.type_name.as_str() {
        TRANSFORMATION_RENAME_COLUMN => vec![rename_plan_op(transformation)?],
        TRANSFORMATION_REMOVE_COLUMN => remove_plan_ops(transformation)?,
        TRANSFORMATION_REORDER_COLUMNS => vec![reorder_plan_op(transformation)?],
        other => {
            return Err(ExecutorError::UnsupportedFeature(format!(
                "schema TransformPlan lowering does not support '{other}'"
            )));
        }
    };

    Ok(TransformPlan {
        steps: ops
            .into_iter()
            .enumerate()
            .map(|(offset, op)| TransformPlanStep {
                id: format!("schema-{}-{offset}", transformation.index),
                op,
            })
            .collect(),
        output_schema: TableSchemaRef::HostRef("schema-transform-output".to_string()),
        required_capabilities: vec![ProviderCapability::PureTransformPlan],
    })
}

/// Apply a host-validated `TransformPlan` using native schema-operation code.
pub fn apply_schema_transform_plan(
    df: SharedDataFrame,
    plan: &TransformPlan,
) -> Result<SharedDataFrame, ExecutorError> {
    let mut current = df;
    for step in &plan.steps {
        current = apply_schema_plan_step(current, step)?;
    }
    Ok(current)
}

/// Backend adapter selected by the host for lowering a provider `TransformPlan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransformPlanBackend {
    NativePolars,
    DuckDb,
    DataFusion,
}

/// Summary of a host-admitted data-plane payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDataPlaneAdmission {
    pub format: DataPlaneFormat,
    pub byte_count: u64,
    pub row_count: Option<u64>,
    pub materialized_inline: bool,
    pub artifact_ref: Option<String>,
}

/// Host policy for materialized plugin runs and source/sink endpoint I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDataPlanePolicy {
    pub limits: AbiLimits,
    pub allowed_formats: Vec<DataPlaneFormat>,
    pub allowed_capabilities: Vec<ProviderCapability>,
    pub allow_inline_bytes: bool,
    pub allow_artifact_refs: bool,
}

impl HostDataPlanePolicy {
    /// Default bounded policy for pure host-plan lowering.
    pub fn pure_plan(limits: AbiLimits) -> Self {
        Self {
            limits,
            allowed_formats: Vec::new(),
            allowed_capabilities: vec![ProviderCapability::PureTransformPlan],
            allow_inline_bytes: false,
            allow_artifact_refs: false,
        }
    }

    /// Bounded materialized-run policy using host-owned inline Arrow/Parquet bytes.
    pub fn materialized_inline(limits: AbiLimits) -> Self {
        Self {
            limits,
            allowed_formats: vec![DataPlaneFormat::ArrowIpc, DataPlaneFormat::Parquet],
            allowed_capabilities: vec![ProviderCapability::MaterializedRun],
            allow_inline_bytes: true,
            allow_artifact_refs: false,
        }
    }
}

/// Validate and lower a `TransformPlan` to the selected host backend.
pub fn lower_schema_transform_plan_to_backend(
    df: SharedDataFrame,
    plan: &TransformPlan,
    backend: TransformPlanBackend,
    limits: AbiLimits,
) -> Result<SharedDataFrame, ExecutorError> {
    validate_transform_plan(plan, limits).map_err(abi_error_to_executor)?;
    validate_capabilities(
        &plan.required_capabilities,
        &[ProviderCapability::PureTransformPlan],
    )
    .map_err(abi_error_to_executor)?;

    match backend {
        TransformPlanBackend::NativePolars => apply_schema_transform_plan(df, plan),
        TransformPlanBackend::DuckDb | TransformPlanBackend::DataFusion => {
            Err(ExecutorError::UnsupportedFeature(format!(
                "schema TransformPlan backend {backend:?} is registered as a future adapter seam but is not implemented"
            )))
        }
    }
}

/// Admit a materialized plugin run only through a bounded host-owned data plane.
pub fn admit_materialized_run_request(
    request: &RunRequest,
    policy: &HostDataPlanePolicy,
) -> Result<HostDataPlaneAdmission, ExecutorError> {
    require_capability(&[ProviderCapability::MaterializedRun], policy)?;
    require_capability(&request.allowed_capabilities, policy)?;
    admit_data_plane_payload(&request.input, policy)
}

/// Admit a source endpoint request only when source-read authority is explicit.
pub fn admit_source_request(
    request: &SourceRequest,
    policy: &HostDataPlanePolicy,
) -> Result<(), ExecutorError> {
    require_capability(&[ProviderCapability::SourceRead], policy)?;
    require_capability(&request.allowed_capabilities, policy)?;
    validate_endpoint_name(&request.endpoint, policy)
}

/// Admit a sink endpoint request only through a bounded host-owned data plane.
pub fn admit_sink_request(
    request: &SinkRequest,
    policy: &HostDataPlanePolicy,
) -> Result<HostDataPlaneAdmission, ExecutorError> {
    require_capability(&[ProviderCapability::SinkWrite], policy)?;
    require_capability(&request.allowed_capabilities, policy)?;
    validate_endpoint_name(&request.endpoint, policy)?;
    admit_data_plane_payload(&request.input, policy)
}

fn require_capability(
    requested: &[ProviderCapability],
    policy: &HostDataPlanePolicy,
) -> Result<(), ExecutorError> {
    validate_capabilities(requested, &policy.allowed_capabilities).map_err(abi_error_to_executor)
}

fn validate_endpoint_name(
    endpoint: &str,
    policy: &HostDataPlanePolicy,
) -> Result<(), ExecutorError> {
    if endpoint.trim().is_empty() {
        return Err(ExecutorError::ValidationFailed(
            "provider endpoint name must not be empty".to_string(),
        ));
    }
    let max_endpoint_bytes = usize::try_from(policy.limits.max_endpoint_bytes).map_err(|_| {
        ExecutorError::ValidationFailed("max_endpoint_bytes cannot fit host usize".to_string())
    })?;
    if endpoint.len() > max_endpoint_bytes {
        return Err(ExecutorError::ValidationFailed(
            "provider endpoint name exceeds max_endpoint_bytes".to_string(),
        ));
    }
    Ok(())
}

fn admit_data_plane_payload(
    payload: &DataPlanePayload,
    policy: &HostDataPlanePolicy,
) -> Result<HostDataPlaneAdmission, ExecutorError> {
    debug_assert!(
        policy.limits.max_payload_bytes > 0,
        "payload byte limit must be nonzero"
    );
    debug_assert!(
        !policy.allowed_capabilities.is_empty(),
        "host data-plane policy must declare capabilities"
    );

    validate_data_plane_payload(payload, policy.limits).map_err(abi_error_to_executor)?;
    if !policy.allowed_formats.contains(&payload.format) {
        return Err(ExecutorError::UnsupportedFormat(format!(
            "host policy does not allow {:?} provider payloads",
            payload.format
        )));
    }

    let has_inline_bytes = payload.bytes.is_some();
    let has_artifact_ref = payload.artifact_ref.is_some();
    match (has_inline_bytes, has_artifact_ref) {
        (true, true) => {
            return Err(ExecutorError::ValidationFailed(
                "provider payload must use either inline bytes or artifact_ref, not both"
                    .to_string(),
            ));
        }
        (false, false) => {
            return Err(ExecutorError::ValidationFailed(
                "provider payload must be host-owned inline bytes or an artifact_ref".to_string(),
            ));
        }
        (true, false) if !policy.allow_inline_bytes => {
            return Err(ExecutorError::ValidationFailed(
                "host policy denies inline provider payload bytes".to_string(),
            ));
        }
        (false, true) if !policy.allow_artifact_refs => {
            return Err(ExecutorError::ValidationFailed(
                "host policy denies provider artifact_ref access".to_string(),
            ));
        }
        _ => {}
    }

    Ok(HostDataPlaneAdmission {
        format: payload.format,
        byte_count: payload.byte_count,
        row_count: payload.row_count,
        materialized_inline: has_inline_bytes,
        artifact_ref: payload.artifact_ref.clone(),
    })
}

fn abi_error_to_executor(error: AbiError) -> ExecutorError {
    ExecutorError::ValidationFailed(format!("provider ABI validation failed: {}", error.message))
}

fn apply_schema_plan_step(
    df: SharedDataFrame,
    step: &TransformPlanStep,
) -> Result<SharedDataFrame, ExecutorError> {
    match &step.op {
        TransformPlanOp::RenameColumn { from, to } => rename_column(
            df,
            RenameColumnNames {
                old_name: from,
                new_name: to,
            },
        ),
        TransformPlanOp::RemoveColumn { name } => remove_columns(df, std::slice::from_ref(name)),
        TransformPlanOp::ReorderColumns { names } => reorder_columns(df, names),
        other => Err(ExecutorError::UnsupportedFeature(format!(
            "schema TransformPlan step '{}' uses unsupported op {other:?}",
            step.id
        ))),
    }
}

fn params_for<'a>(
    transformation: &'a Transformation,
    transform_name: &str,
) -> Result<&'a std::collections::HashMap<String, String>, ExecutorError> {
    transformation.params.as_ref().ok_or_else(|| {
        ExecutorError::TransformationFailed(format!(
            "{transform_name} transformation requires parameters"
        ))
    })
}

fn rename_plan_op(transformation: &Transformation) -> Result<TransformPlanOp, ExecutorError> {
    let params = params_for(transformation, TRANSFORMATION_RENAME_COLUMN)?;
    let new_name = params.get(PARAM_NEW_NAME).ok_or_else(|| {
        ExecutorError::TransformationFailed(
            "RenameColumn transformation requires 'new_name' parameter".to_string(),
        )
    })?;
    Ok(TransformPlanOp::RenameColumn {
        from: transformation.column.clone(),
        to: new_name.clone(),
    })
}

fn remove_plan_ops(transformation: &Transformation) -> Result<Vec<TransformPlanOp>, ExecutorError> {
    let params = params_for(transformation, TRANSFORMATION_REMOVE_COLUMN)?;
    let columns_str = params.get(PARAM_COLUMNS).ok_or_else(|| {
        ExecutorError::TransformationFailed(
            "RemoveColumn transformation requires 'columns' parameter".to_string(),
        )
    })?;
    let columns_to_remove: Vec<String> = serde_json::from_str(columns_str).map_err(|e| {
        ExecutorError::TransformationFailed(format!("Invalid columns parameter: {e}"))
    })?;
    Ok(columns_to_remove
        .into_iter()
        .map(|name| TransformPlanOp::RemoveColumn { name })
        .collect())
}

fn reorder_plan_op(transformation: &Transformation) -> Result<TransformPlanOp, ExecutorError> {
    let params = params_for(transformation, TRANSFORMATION_REORDER_COLUMNS)?;
    let column_order_str = params.get(PARAM_COLUMN_ORDER).ok_or_else(|| {
        ExecutorError::TransformationFailed(
            "ReorderColumns transformation requires 'column_order' parameter".to_string(),
        )
    })?;
    let names: Vec<String> = serde_json::from_str(column_order_str).map_err(|e| {
        ExecutorError::TransformationFailed(format!("Invalid column_order parameter: {e}"))
    })?;
    Ok(TransformPlanOp::ReorderColumns { names })
}

fn remove_columns(
    df: SharedDataFrame,
    columns_to_remove: &[String],
) -> Result<SharedDataFrame, ExecutorError> {
    debug_assert!(
        !columns_to_remove.is_empty(),
        "remove-columns plan should include at least one column"
    );
    debug_assert_eq!(
        df.width(),
        df.get_column_names().len(),
        "DataFrame width must match columns"
    );

    let current_columns: HashSet<String> = df
        .get_column_names()
        .iter()
        .map(|s| s.to_string())
        .collect();
    let valid_columns_to_remove: HashSet<String> = columns_to_remove
        .iter()
        .filter(|col| current_columns.contains(*col))
        .cloned()
        .collect();

    let columns_to_keep: Vec<String> = df
        .get_column_names()
        .into_iter()
        .filter(|col| !valid_columns_to_remove.contains(col.as_str()))
        .map(|col| col.to_string())
        .collect();

    if columns_to_keep.is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "Cannot remove all columns".to_string(),
        ));
    }

    let result_df = df.select(&columns_to_keep).map_err(|e| {
        ExecutorError::TransformationFailed(format!("Failed to remove columns: {e}"))
    })?;
    Ok(shared_result(result_df))
}

fn reorder_columns(
    df: SharedDataFrame,
    column_order: &[String],
) -> Result<SharedDataFrame, ExecutorError> {
    if column_order.is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "ReorderColumns requires at least one column in 'column_order'".to_string(),
        ));
    }
    debug_assert_eq!(
        df.width(),
        df.get_column_names().len(),
        "DataFrame width must match columns"
    );

    let current_columns: HashSet<String> = df
        .get_column_names()
        .iter()
        .map(|col| col.to_string())
        .collect();

    let mut requested_columns = HashSet::new();
    let valid_columns: Vec<String> = column_order
        .iter()
        .filter(|col| current_columns.contains(*col) && requested_columns.insert(*col))
        .cloned()
        .collect();

    let mut final_order = valid_columns;
    let mut final_order_set: HashSet<String> = final_order.iter().cloned().collect();
    for col in df.get_column_names() {
        if final_order_set.insert(col.to_string()) {
            final_order.push(col.to_string());
        }
    }

    let result_df = df.select(&final_order).map_err(|e| {
        ExecutorError::TransformationFailed(format!("Failed to reorder columns: {e}"))
    })?;
    Ok(shared_result(result_df))
}

struct RenameColumnNames<'a> {
    old_name: &'a str,
    new_name: &'a str,
}

fn rename_column(
    df: SharedDataFrame,
    names: RenameColumnNames<'_>,
) -> Result<SharedDataFrame, ExecutorError> {
    if names.new_name.trim().is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "RenameColumn requires a non-empty 'new_name'".to_string(),
        ));
    }

    let old_name = names.old_name;
    let new_name = names.new_name;
    let col_names: Vec<&str> = df.get_column_names().iter().map(|n| n.as_str()).collect();
    if !col_names.contains(&old_name) {
        return Err(ExecutorError::TransformationFailed(format!(
            "Column '{old_name}' does not exist"
        )));
    }

    if new_name != old_name && col_names.contains(&new_name) {
        return Err(ExecutorError::TransformationFailed(format!(
            "Column '{new_name}' already exists"
        )));
    }

    let mut df_mut = (*df).clone();
    df_mut
        .rename(old_name, PlSmallStr::from(new_name))
        .map_err(|e| {
            ExecutorError::TransformationFailed(format!("Failed to rename column: {e}"))
        })?;
    Ok(shared_result(df_mut))
}

#[cfg(target_arch = "wasm32")]
fn shared_result(df: polars::prelude::DataFrame) -> SharedDataFrame {
    std::rc::Rc::new(df)
}

#[cfg(not(target_arch = "wasm32"))]
fn shared_result(df: polars::prelude::DataFrame) -> SharedDataFrame {
    std::sync::Arc::new(df)
}

/// Apply a remove column transformation through the shared schema plan.
pub fn apply_remove_column_transformation(
    df: SharedDataFrame,
    transformation: &Transformation,
) -> Result<SharedDataFrame, ExecutorError> {
    apply_schema_transform_plan(
        df,
        &schema_transform_plan_for_transformation(transformation)?,
    )
}

/// Apply a reorder columns transformation through the shared schema plan.
pub fn apply_reorder_columns_transformation(
    df: SharedDataFrame,
    transformation: &Transformation,
) -> Result<SharedDataFrame, ExecutorError> {
    apply_schema_transform_plan(
        df,
        &schema_transform_plan_for_transformation(transformation)?,
    )
}

/// Apply a rename column transformation through the shared schema plan.
pub fn apply_rename_column_transformation(
    df: SharedDataFrame,
    transformation: &Transformation,
) -> Result<SharedDataFrame, ExecutorError> {
    apply_schema_transform_plan(
        df,
        &schema_transform_plan_for_transformation(transformation)?,
    )
}
