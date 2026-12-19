//! Pure planner projection pushdown and skipped-column placeholder restoration for provider sources.

/// Planned provider source column selection: the minimal columns to request on the wire plus
/// the full declared source column order needed to restore zero-cost null placeholders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SourceColumnPlan {
    pub(crate) requested_columns: Vec<String>,
    pub(crate) declared_columns: Vec<polars::prelude::PlSmallStr>,
}

/// Returns whether `options` allows skipping unread source columns before execution.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "mirrors ExecutionOptions projection admission policy"
    )
)]
pub(crate) fn options_allow_column_skipping(options: &crate::executor::ExecutionOptions) -> bool {
    let is_eager_materialization =
        options.track_memory || options.enable_cache || !options.fully_lazy_execution;
    let has_loaded_frame_observer = options.enable_type_inference
        || options.enable_memory_budget
        || options.dry_run
        || options.skip_unchanged;
    !is_eager_materialization && !has_loaded_frame_observer
}

/// Infer the minimal subset of source columns needed by `pipeline` when the source
/// endpoint declares a concrete `TableSchemaRef::Schema`.
///
/// Returns `None` (read all columns) when the schema is unknown, wildcarded, empty,
/// joined, unmodeled, or when every declared column is required.
pub(crate) fn infer_source_columns(
    pipeline: &crate::schema::Pipeline,
    declared_schema: &seaglass_registry_model::TableSchemaRef,
) -> Option<SourceColumnPlan> {
    let seaglass_registry_model::TableSchemaRef::Schema(table_schema) = declared_schema else {
        return None;
    };
    if table_schema.fields.is_empty() {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut declared_columns = Vec::with_capacity(table_schema.fields.len());
    for field in &table_schema.fields {
        if field.name.trim().is_empty() || !seen.insert(field.name.as_str()) {
            return None;
        }
        declared_columns.push(polars::prelude::PlSmallStr::from(field.name.as_str()));
    }
    debug_assert_eq!(declared_columns.len(), table_schema.fields.len());
    let request = crate::lazy_execution::column_analyzer::SourceProjectionRequest {
        pipeline,
        source_columns: &declared_columns,
        now_utc: chrono::DateTime::UNIX_EPOCH,
    };
    let indices = crate::lazy_execution::column_analyzer::plan_source_projection(&request)?;
    let requested_columns: Vec<String> = indices
        .into_iter()
        .filter_map(|index| declared_columns.get(index).map(ToString::to_string))
        .collect();
    if requested_columns.is_empty() || requested_columns.len() >= declared_columns.len() {
        return None;
    }
    debug_assert!(requested_columns.len() < declared_columns.len());
    Some(SourceColumnPlan {
        requested_columns,
        declared_columns,
    })
}

/// Widen a projected provider source frame back to every declared source column in source order
/// using zero-allocation `DataType::Null` placeholders for skipped columns.
pub(crate) fn restore_skipped_source_columns(
    loaded: polars::prelude::DataFrame,
    declared_columns: &[polars::prelude::PlSmallStr],
) -> Result<polars::prelude::DataFrame, crate::executor::ExecutorError> {
    debug_assert_ne!(declared_columns.len(), 0);
    if loaded.width() >= declared_columns.len() {
        return Ok(loaded);
    }
    let height = loaded.height();
    let columns: Vec<polars::prelude::Column> = declared_columns
        .iter()
        .map(|name| {
            loaded.column(name).cloned().unwrap_or_else(|_| {
                polars::prelude::Column::full_null(
                    name.clone(),
                    height,
                    &polars::prelude::DataType::Null,
                )
            })
        })
        .collect();
    debug_assert_eq!(columns.len(), declared_columns.len());
    polars::prelude::DataFrame::new(height, columns).map_err(|error| {
        crate::executor::ExecutorError::DataLoading(format!(
            "restoring skipped provider source columns: {error}"
        ))
    })
}
