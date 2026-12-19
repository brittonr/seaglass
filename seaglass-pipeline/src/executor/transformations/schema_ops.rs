//! Schema modification transformations for the pipeline executor.
//!
//! **Executor-managed transforms**: RenameColumn, RemoveColumn, and ReorderColumns
//! bypass the global transformation registry. Each step is validated against the
//! current column names here, then applied to a materialized DataFrame or
//! lowered to one deferred projection on a LazyFrame.

use crate::executor::ExecutorError;
use crate::schema::Transformation;
use polars::prelude::{Expr, LazyFrame, PlSmallStr};
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use seaglass_registry_model::{
    validate_capabilities, validate_data_plane_payload, validate_transform_plan, AbiError,
    AbiLimits, DataPlaneFormat, DataPlanePayload, ParameterDef, ParameterType, ProviderCapability,
    RegistryOutputMode, RunRequest, SinkRequest, SourceRequest, TableSchemaRef, TransformPlan,
    TransformPlanOp, TransformPlanStep, TransformationCategory, TransformationMetadata, UiHint,
};
use std::collections::{HashMap, HashSet};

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
    debug_assert_ne!(
        transformation.type_name.as_str().trim().len(),
        0,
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

/// Apply a host-validated `TransformPlan` to a deferred frame without collecting it.
///
/// Every step is validated against the frame schema at this position with the
/// same rules and error messages as [`apply_schema_transform_plan`]; the steps
/// then lower to one deferred projection that Polars can fuse with the
/// surrounding plan.
pub fn apply_schema_transform_plan_lazy(
    mut lazy_df: LazyFrame,
    plan: &TransformPlan,
) -> Result<LazyFrame, ExecutorError> {
    debug_assert!(
        plan.steps.iter().all(|step| !step.id.is_empty()),
        "schema plan steps must carry ids for error reporting"
    );
    let schema = lazy_df.collect_schema().map_err(|e| {
        ExecutorError::TransformationFailed(format!("Failed to collect lazy frame: {e}"))
    })?;
    // Each entry is (current name, input column it reads from).
    let mut columns: Vec<(PlSmallStr, PlSmallStr)> = schema
        .iter_names()
        .map(|name| (name.clone(), name.clone()))
        .collect();
    for step in &plan.steps {
        let names: Vec<PlSmallStr> = columns.iter().map(|(name, _)| name.clone()).collect();
        columns = resolve_schema_plan_step(&names, step)?.apply_to_entries(&columns);
    }

    let projection: Vec<Expr> = columns
        .into_iter()
        .map(|(name, source)| {
            if name == source {
                Expr::Column(source)
            } else {
                Expr::Column(source).alias(name)
            }
        })
        .collect();
    Ok(lazy_df.select(projection))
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
    debug_assert_ne!(
        policy.allowed_capabilities.len(),
        0,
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

/// Column-level effect of one schema plan step on a frame's ordered column names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SchemaStepEffect {
    /// Rename one existing column in place.
    Rename { from: PlSmallStr, to: PlSmallStr },
    /// Keep exactly these columns, in this order.
    Select {
        columns: Vec<PlSmallStr>,
        failure_context: &'static str,
    },
}

impl SchemaStepEffect {
    /// Rename, subset or reorder `entries` (keyed by current column name) the
    /// way this step changes a frame's columns, carrying each entry's tag along.
    pub(crate) fn apply_to_entries<T: Clone>(
        &self,
        entries: &[(PlSmallStr, T)],
    ) -> Vec<(PlSmallStr, T)> {
        match self {
            Self::Rename { from, to } => entries
                .iter()
                .map(|(name, tag)| {
                    let renamed = if name == from { to } else { name };
                    (renamed.clone(), tag.clone())
                })
                .collect(),
            Self::Select { columns, .. } => {
                let positions: HashMap<&str, usize> = entries
                    .iter()
                    .enumerate()
                    .map(|(position, (name, _))| (name.as_str(), position))
                    .collect();
                columns
                    .iter()
                    .filter_map(|name| positions.get(name.as_str()))
                    .map(|&position| entries[position].clone())
                    .collect()
            }
        }
    }
}

/// Resolve one schema plan step against the current ordered column names.
///
/// This is the single validation point for executor-managed schema steps, so
/// eager frames, deferred frames and source-projection analysis all reject the
/// same inputs with the same messages.
pub(crate) fn resolve_schema_plan_step(
    columns: &[PlSmallStr],
    step: &TransformPlanStep,
) -> Result<SchemaStepEffect, ExecutorError> {
    match &step.op {
        TransformPlanOp::RenameColumn { from, to } => resolve_rename(
            columns,
            RenameColumnNames {
                old_name: from,
                new_name: to,
            },
        ),
        TransformPlanOp::RemoveColumn { name } => {
            resolve_remove(columns, std::slice::from_ref(name))
        }
        TransformPlanOp::ReorderColumns { names } => resolve_reorder(columns, names),
        other => Err(ExecutorError::UnsupportedFeature(format!(
            "schema TransformPlan step '{}' uses unsupported op {other:?}",
            step.id
        ))),
    }
}

fn apply_schema_plan_step(
    df: SharedDataFrame,
    step: &TransformPlanStep,
) -> Result<SharedDataFrame, ExecutorError> {
    let names = df.get_column_names_owned();
    match resolve_schema_plan_step(&names, step)? {
        SchemaStepEffect::Rename { from, to } => {
            let mut df_mut = (*df).clone();
            df_mut.rename(from.as_str(), to).map_err(|e| {
                ExecutorError::TransformationFailed(format!("Failed to rename column: {e}"))
            })?;
            Ok(shared_result(df_mut))
        }
        SchemaStepEffect::Select {
            columns,
            failure_context,
        } => {
            let result_df = df
                .select(columns.iter().map(PlSmallStr::as_str))
                .map_err(|e| {
                    ExecutorError::TransformationFailed(format!("{failure_context}: {e}"))
                })?;
            Ok(shared_result(result_df))
        }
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
    let columns_to_remove = column_list(TRANSFORMATION_REMOVE_COLUMN, columns_str, PARAM_COLUMNS)?;
    // An empty list would remove nothing and read as a successful step.
    if columns_to_remove.is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "RemoveColumn requires at least one column in 'columns'".to_string(),
        ));
    }
    // One step per name; a repeated name is removed once, since each step requires its
    // column to exist.
    let mut seen = HashSet::with_capacity(columns_to_remove.len());
    Ok(columns_to_remove
        .into_iter()
        .filter(|name| seen.insert(name.clone()))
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
    let names = column_list(
        TRANSFORMATION_REORDER_COLUMNS,
        column_order_str,
        PARAM_COLUMN_ORDER,
    )?;
    Ok(TransformPlanOp::ReorderColumns { names })
}

/// A JSON array (`["a", "b"]`) or comma-separated list (`a, b`) of column names, read the
/// way `Sort`, `Deduplicate`, and `Aggregate` read theirs.
fn column_list(
    transform_name: &str,
    text: &str,
    parameter: &str,
) -> Result<Vec<String>, ExecutorError> {
    seaglass_transform_polars::data_param_contracts::parse_column_list(text, parameter)
        .map_err(|error| ExecutorError::TransformationFailed(format!("{transform_name}: {error}")))
}

fn resolve_remove(
    columns: &[PlSmallStr],
    columns_to_remove: &[String],
) -> Result<SchemaStepEffect, ExecutorError> {
    debug_assert_ne!(
        columns_to_remove.len(),
        0,
        "remove-columns plan should include at least one column"
    );

    // A typo must fail: a misspelled `ssn` would otherwise leave the column in the output.
    // Projected loads keep the columns they skip as placeholders, so every source name
    // is present here.
    if let Some(missing) = columns_to_remove.iter().find(|name| {
        !columns
            .iter()
            .any(|column| column.as_str() == name.as_str())
    }) {
        return Err(missing_column_error(
            TRANSFORMATION_REMOVE_COLUMN,
            missing,
            columns,
        ));
    }

    let removed: HashSet<&str> = columns_to_remove.iter().map(String::as_str).collect();
    let columns_to_keep: Vec<PlSmallStr> = columns
        .iter()
        .filter(|name| !removed.contains(name.as_str()))
        .cloned()
        .collect();

    if columns_to_keep.is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "Cannot remove all columns".to_string(),
        ));
    }

    Ok(SchemaStepEffect::Select {
        columns: columns_to_keep,
        failure_context: "Failed to remove columns",
    })
}

fn resolve_reorder(
    columns: &[PlSmallStr],
    column_order: &[String],
) -> Result<SchemaStepEffect, ExecutorError> {
    if column_order.is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "ReorderColumns requires at least one column in 'column_order'".to_string(),
        ));
    }

    let current_columns: HashSet<&str> = columns.iter().map(PlSmallStr::as_str).collect();
    // An unknown name would leave the order unchanged and hide the typo.
    if let Some(missing) = column_order
        .iter()
        .find(|name| !current_columns.contains(name.as_str()))
    {
        return Err(missing_column_error(
            TRANSFORMATION_REORDER_COLUMNS,
            missing,
            columns,
        ));
    }

    let mut placed: HashSet<&str> = HashSet::with_capacity(columns.len());
    let mut final_order: Vec<PlSmallStr> = Vec::with_capacity(columns.len());
    for name in column_order {
        if placed.insert(name.as_str()) {
            final_order.push(PlSmallStr::from(name.as_str()));
        }
    }
    for name in columns {
        if placed.insert(name.as_str()) {
            final_order.push(name.clone());
        }
    }
    debug_assert_eq!(
        final_order.len(),
        columns.len(),
        "reorder must keep every column exactly once"
    );

    Ok(SchemaStepEffect::Select {
        columns: final_order,
        failure_context: "Failed to reorder columns",
    })
}

/// Columns a missing-column error lists before summarizing the rest.
const MISSING_COLUMN_LISTED_NAMES: usize = 20;

/// Pure: `RemoveColumn: column 'scroe' does not exist; columns: id, memo, score`.
fn missing_column_error(
    transform_name: &str,
    missing: &str,
    columns: &[PlSmallStr],
) -> ExecutorError {
    let listed: Vec<&str> = columns
        .iter()
        .take(MISSING_COLUMN_LISTED_NAMES)
        .map(PlSmallStr::as_str)
        .collect();
    let more = columns.len().saturating_sub(listed.len());
    let rest = if more == 0 {
        String::new()
    } else {
        format!(", and {more} more")
    };
    ExecutorError::TransformationFailed(format!(
        "{transform_name}: column '{missing}' does not exist; columns: {}{rest}",
        listed.join(", ")
    ))
}

#[derive(Clone, Copy)]
struct RenameColumnNames<'a> {
    old_name: &'a str,
    new_name: &'a str,
}

fn resolve_rename(
    columns: &[PlSmallStr],
    names: RenameColumnNames<'_>,
) -> Result<SchemaStepEffect, ExecutorError> {
    if names.new_name.trim().is_empty() {
        return Err(ExecutorError::TransformationFailed(
            "RenameColumn requires a non-empty 'new_name'".to_string(),
        ));
    }

    let old_name = names.old_name;
    let new_name = names.new_name;
    let exists = |name: &str| columns.iter().any(|column| column.as_str() == name);
    if !exists(old_name) {
        return Err(ExecutorError::TransformationFailed(format!(
            "Column '{old_name}' does not exist"
        )));
    }

    if new_name != old_name && exists(new_name) {
        return Err(ExecutorError::TransformationFailed(format!(
            "Column '{new_name}' already exists"
        )));
    }

    Ok(SchemaStepEffect::Rename {
        from: PlSmallStr::from(old_name),
        to: PlSmallStr::from(new_name),
    })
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
