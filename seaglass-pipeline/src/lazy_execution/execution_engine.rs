//! Execution engine for lazy DataFrame operations
//!
//! This module handles the actual execution of optimized transformations
//! on LazyFrames, including transformation application and operation handling.

use super::{ExecutionContext, OptimizedTransformation};
use crate::executor::ExecutorError;
use crate::schema::Transformation;
use polars::prelude::*;
use seaglass_sql::engine::SqlEngine;
use seaglass_transform_polars::data_param_contracts::{
    parse_aggregate_params, parse_column_list, parse_deduplicate_params, parse_group_by_params,
    parse_sort_params, AggregationSpec, DataParamContractError, DeduplicateKeep,
};

/// Fixed limit on number of aggregations to prevent unbounded processing.
const MAX_AGGREGATIONS: usize = 1000;

const MAX_GROUP_BY_COLUMNS: usize = 100;
/// Delta degrees of freedom for sample standard deviation/variance.
const SAMPLE_STAT_DDOF: u8 = 1;

fn data_param_error(error: DataParamContractError) -> ExecutorError {
    ExecutorError::TransformationFailed(error.to_string())
}

/// Group in first-appearance order, the grouped-output contract.
///
/// Polars' plain `group_by` sets `maintain_order: false` and emits groups in
/// hash-table order, which can differ between runs and thread counts. Every
/// grouping surface (`Aggregate`, `GroupBy`, SQL `GROUP BY`, and GROUP BY
/// validation rules) uses `group_by_stable` instead: one output row per group,
/// in the order each group's first row appears in the input. See
/// `docs/polars-engine-policy.md` ("Grouped output order").
fn group_in_first_appearance_order(
    lazy_df: LazyFrame,
    group_by: &[String],
    agg_exprs: Vec<Expr>,
) -> LazyFrame {
    let keys: Vec<&str> = group_by.iter().map(String::as_str).collect();
    lazy_df.group_by_stable(keys).agg(agg_exprs)
}

fn deduplicate_keep_strategy(keep: DeduplicateKeep) -> UniqueKeepStrategy {
    match keep {
        DeduplicateKeep::First => UniqueKeepStrategy::First,
        DeduplicateKeep::Last => UniqueKeepStrategy::Last,
        DeduplicateKeep::None => UniqueKeepStrategy::None,
    }
}

/// Executes optimized transformations on LazyFrames
pub struct ExecutionEngine;

impl ExecutionEngine {
    /// Create a new execution engine
    pub fn new() -> Self {
        Self
    }

    /// Apply an optimized transformation to a LazyFrame
    pub fn apply_optimized_transformation(
        &self,
        lazy_df: LazyFrame,
        opt_transform: &OptimizedTransformation,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError> {
        match opt_transform {
            OptimizedTransformation::Single(transform) => {
                self.apply_single_transformation(lazy_df, transform, ctx)
            }
            OptimizedTransformation::ExecutorManaged(transform) => {
                Err(ExecutorError::InvalidState(format!(
                    "executor-managed transformation '{}' must run at a materialization boundary",
                    transform.type_name
                )))
            }
            OptimizedTransformation::RowOperation {
                operation_type,
                transformation,
            } => self.apply_row_operation(lazy_df, operation_type, transformation, ctx),
        }
    }

    /// Apply a single transformation to a LazyFrame
    fn apply_single_transformation(
        &self,
        lazy_df: LazyFrame,
        transformation: &Transformation,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError> {
        // Type-check ComputedColumn expressions against the current schema
        if transformation.type_name == seaglass_types::parsed::TransformationType::ComputedColumn {
            self.type_check_computed_column(&lazy_df, transformation)?;
        }

        // Get the transformation expression
        let expr = crate::transformation_bridge::execute_transformation_expr_at_in_shell(
            transformation,
            ctx.now_utc,
        )
        .map_err(|e| {
            ExecutorError::TransformationFailed(format!(
                "Failed to create transformation expression: {e}"
            ))
        })?;

        // Apply the declared output column, including ComputedColumn's parameter
        let result = lazy_df.with_columns([expr.alias(transformation.get_output_column_name())]);

        Ok(result)
    }

    /// Apply a row-level operation (filter, sort, deduplicate)
    pub fn apply_row_operation(
        &self,
        mut lazy_df: LazyFrame,
        operation_type: &str,
        transformation: &Transformation,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError> {
        match operation_type {
            "Filter" => {
                let condition = self.get_filter_condition(transformation)?;
                Ok(lazy_df.filter(condition))
            }
            "Sort" => {
                let sort = self.get_sort_params(transformation)?;

                // Build sort expressions from normalized contracts so
                // factory, metadata, and executor paths share one parameter shape.
                let sort_exprs: Vec<Expr> = sort
                    .columns
                    .iter()
                    .map(|spec| col(spec.column.as_str()))
                    .collect();
                let descending = sort
                    .columns
                    .iter()
                    .map(|spec| spec.descending)
                    .collect::<Vec<_>>();

                let sort_options = SortMultipleOptions::new()
                    .with_order_descending_multi(descending)
                    .with_nulls_last(sort.nulls_last)
                    .with_maintain_order(true);
                Ok(lazy_df.sort_by_exprs(sort_exprs, sort_options))
            }
            "Deduplicate" => {
                let deduplicate = self.get_deduplicate_params(transformation)?;
                let keep = deduplicate_keep_strategy(deduplicate.keep);
                if deduplicate.columns.is_empty() {
                    return Ok(lazy_df.unique_stable(None, keep));
                }

                let schema = lazy_df.collect_schema().map_err(|error| {
                    ExecutorError::TransformationFailed(format!(
                        "Failed to collect DataFrame for deduplicate: {error}"
                    ))
                })?;
                let available: Vec<&str> = schema.iter_names().map(|name| name.as_str()).collect();
                super::super::executor::transformations::row_ops::ensure_deduplicate_columns_exist(
                    &deduplicate.columns,
                    &available,
                )?;
                let names: std::sync::Arc<[PlSmallStr]> = deduplicate
                    .columns
                    .iter()
                    .map(|column| PlSmallStr::from(column.as_str()))
                    .collect();
                // Strict: a misspelled key must fail, not silently dedup on the other keys.
                let selector = Selector::ByName {
                    names,
                    strict: true,
                };
                Ok(lazy_df.unique_stable(Some(selector), keep))
            }
            "Aggregate" => self.apply_aggregate(lazy_df, transformation),
            "Sum" | "Count" | "Average" | "Min" | "Max" | "GroupBy" => {
                self.apply_simple_aggregate(lazy_df, operation_type, transformation)
            }
            "SqlQuery" => self.apply_sql_query(lazy_df, transformation, ctx),
            _ => Err(ExecutorError::TransformationFailed(format!(
                "Unknown row operation: {operation_type}"
            ))),
        }
    }

    /// Extract filter condition from transformation parameters
    pub fn get_filter_condition(
        &self,
        transformation: &Transformation,
    ) -> Result<Expr, ExecutorError> {
        let top_level = transformation
            .where_clause
            .as_deref()
            .filter(|text| !text.trim().is_empty());
        let params = transformation.params.as_ref();
        let condition = params
            .and_then(|params| params.get("condition").map(String::as_str))
            .filter(|text| !text.trim().is_empty());
        let alias = params
            .and_then(|params| params.get("where_clause").map(String::as_str))
            .filter(|text| !text.trim().is_empty());
        if condition.is_some() && alias.is_some() {
            return Err(ExecutorError::TransformationFailed(
                "Filter parameter 'where_clause': cannot be combined with 'condition'; set only one of them"
                    .to_string(),
            ));
        }
        if top_level.is_some() && (condition.is_some() || alias.is_some()) {
            return Err(ExecutorError::TransformationFailed(
                "Filter parameter 'where_clause': cannot be combined with params.condition or params.where_clause; set one predicate"
                    .to_string(),
            ));
        }

        if let Some(where_clause) = top_level {
            let adapter = seaglass_sql::WhereClauseAdapter::new();
            return adapter.parse_where_clause(where_clause).map_err(|e| {
                ExecutorError::TransformationFailed(format!("Failed to parse where_clause: {e}"))
            });
        }

        let condition_str = condition.or(alias).ok_or_else(|| {
            ExecutorError::TransformationFailed(
                "Filter transformation requires where_clause or params.condition".to_string(),
            )
        })?;

        // Use the full WhereClauseAdapter for params-based conditions too,
        // so >=, <=, AND, OR, etc. all work consistently.
        let adapter = seaglass_sql::WhereClauseAdapter::new();
        adapter.parse_where_clause(condition_str).map_err(|e| {
            ExecutorError::TransformationFailed(format!("Failed to parse params condition: {e}"))
        })
    }

    /// Extract sort parameters from transformation.
    pub fn get_sort_params(
        &self,
        transformation: &Transformation,
    ) -> Result<seaglass_transform_polars::data_param_contracts::SortParams, ExecutorError> {
        let params = transformation.params.as_ref().ok_or_else(|| {
            ExecutorError::TransformationFailed(
                "Sort transformation requires parameters".to_string(),
            )
        })?;
        parse_sort_params(params, &transformation.column).map_err(data_param_error)
    }

    /// Extract deduplicate parameters from transformation.
    pub fn get_deduplicate_params(
        &self,
        transformation: &Transformation,
    ) -> Result<seaglass_transform_polars::data_param_contracts::DeduplicateParams, ExecutorError>
    {
        let empty_params = std::collections::HashMap::new();
        let params = transformation.params.as_ref().unwrap_or(&empty_params);
        parse_deduplicate_params(params).map_err(data_param_error)
    }

    /// Apply aggregate transformation
    fn apply_aggregate(
        &self,
        lazy_df: LazyFrame,
        transformation: &Transformation,
    ) -> Result<LazyFrame, ExecutorError> {
        let params = transformation.params.as_ref().ok_or_else(|| {
            ExecutorError::TransformationFailed("Aggregate requires parameters".to_string())
        })?;
        let aggregate = parse_aggregate_params(params).map_err(data_param_error)?;

        if aggregate.group_by.len() > MAX_GROUP_BY_COLUMNS {
            return Err(ExecutorError::TransformationFailed(format!(
                "Too many group_by columns: {} exceeds maximum of {}",
                aggregate.group_by.len(),
                MAX_GROUP_BY_COLUMNS
            )));
        }

        let agg_exprs = self.aggregation_exprs(&aggregate.aggregations)?;

        if aggregate.group_by.is_empty() {
            Ok(lazy_df.select(agg_exprs))
        } else {
            Ok(group_in_first_appearance_order(
                lazy_df,
                &aggregate.group_by,
                agg_exprs,
            ))
        }
    }

    fn sum_is_narrow_integer(dtype: &DataType) -> bool {
        matches!(
            dtype,
            DataType::Int8
                | DataType::Int16
                | DataType::Int32
                | DataType::Int64
                | DataType::UInt8
                | DataType::UInt16
                | DataType::UInt32
                | DataType::UInt64
        )
    }

    /// Sum narrow integers through Int128, then narrow the exact result to i64.
    ///
    /// Polars' i64 sum wraps and its grouped aggregation panics with "attempt to add
    /// with overflow"; an overflowing total is a pipeline error instead.
    fn checked_sum(base: Expr) -> Expr {
        let widened = base.map(
            |column| {
                if Self::sum_is_narrow_integer(column.dtype()) {
                    Ok(column.cast(&DataType::Int128)?)
                } else {
                    Ok(column)
                }
            },
            |_, field| {
                let dtype = if Self::sum_is_narrow_integer(field.dtype()) {
                    DataType::Int128
                } else {
                    field.dtype().clone()
                };
                Ok(Field::new(field.name().clone(), dtype))
            },
        );
        widened.sum().map(
            |column| {
                if column.dtype() != &DataType::Int128 {
                    return Ok(column);
                }
                let name = column.name().clone();
                let values: Vec<Option<i64>> = column
                    .i128()?
                    .iter()
                    .map(|value| {
                        value
                            .map(|value| {
                                i64::try_from(value).map_err(|_| {
                                    PolarsError::ComputeError(
                                        "SUM overflowed the 64-bit integer range".into(),
                                    )
                                })
                            })
                            .transpose()
                    })
                    .collect::<PolarsResult<Vec<_>>>()?;
                Ok(Series::new(name, values).into_column())
            },
            |_, field| {
                let dtype = if field.dtype() == &DataType::Int128 {
                    DataType::Int64
                } else {
                    field.dtype().clone()
                };
                Ok(Field::new(field.name().clone(), dtype))
            },
        )
    }

    fn aggregation_exprs(
        &self,
        aggregations: &[AggregationSpec],
    ) -> Result<Vec<Expr>, ExecutorError> {
        if aggregations.len() > MAX_AGGREGATIONS {
            return Err(ExecutorError::TransformationFailed(format!(
                "Too many aggregations: {} exceeds maximum of {}",
                aggregations.len(),
                MAX_AGGREGATIONS
            )));
        }

        let mut agg_exprs = Vec::with_capacity(aggregations.len());
        for aggregation in aggregations {
            let base_expr = if aggregation.column == "*" {
                len()
            } else {
                col(&aggregation.column)
            };

            let agg_expr = match aggregation.function.as_str() {
                "sum" => Self::checked_sum(base_expr),
                "avg" | "mean" => base_expr.mean(),
                "min" => base_expr.min(),
                "max" => base_expr.max(),
                "count" => {
                    if aggregation.column == "*" {
                        len().cast(DataType::Int64)
                    } else {
                        base_expr.count().cast(DataType::Int64)
                    }
                }
                // COUNT(DISTINCT x) ignores NULLs, like count.
                "count_distinct" => base_expr.drop_nulls().n_unique().cast(DataType::Int64),
                "stddev" | "std" => base_expr.std(SAMPLE_STAT_DDOF),
                "variance" | "var" => base_expr.var(SAMPLE_STAT_DDOF),
                "median" => base_expr.median(),
                "first" => base_expr.first(),
                "last" => base_expr.last(),
                unknown => {
                    return Err(ExecutorError::TransformationFailed(format!(
                        "Unknown aggregate function: {unknown}"
                    )));
                }
            };
            agg_exprs.push(agg_expr.alias(&aggregation.alias));
        }
        Ok(agg_exprs)
    }

    /// Apply simple aggregate transformations (Sum, Count, Average, etc.)
    fn apply_simple_aggregate(
        &self,
        lazy_df: LazyFrame,
        operation_type: &str,
        transformation: &Transformation,
    ) -> Result<LazyFrame, ExecutorError> {
        // Every parameter of these aggregates is optional, and the pipeline contract makes
        // `params` optional, so a missing map means the defaults: a table-wide broadcast with
        // no grouping and the default alias. It used to fail with
        // `Sum requires parameters`, which names a parameter the transformation does not have.
        let empty_params = std::collections::HashMap::new();
        let params = transformation.params.as_ref().unwrap_or(&empty_params);

        // Handle GroupBy specially - it always does traditional aggregation
        if operation_type == "GroupBy" {
            return self.apply_group_by(lazy_df, transformation);
        }

        // `group_by` takes the same column list as the other data operations: a JSON array
        // (`["dept","team"]`, which can name a column containing a comma) or comma-separated
        // names (`dept, team`, what the multi-column selector writes).
        let group_by_columns = match params.get("group_by") {
            Some(group_by) => parse_column_list(group_by, "group_by").map_err(data_param_error)?,
            None => Vec::new(),
        };
        let mut seen_groups = std::collections::BTreeSet::new();
        if let Some(duplicate) = group_by_columns
            .iter()
            .find(|column| !seen_groups.insert(column.as_str()))
        {
            return Err(ExecutorError::TransformationFailed(format!(
                "{operation_type} parameter 'group_by': grouping column '{duplicate}' is listed more than once; name it once"
            )));
        }

        // Get the column to aggregate (use the transformation's target column)
        let column = &transformation.column;

        // Get alias if provided, or create default
        let default_alias = match operation_type {
            "Sum" => format!("{column}_sum"),
            "Count" => "count".to_string(),
            "Average" => format!("{column}_avg"),
            "Min" => format!("{column}_min"),
            "Max" => format!("{column}_max"),
            _ => column.to_string(),
        };

        let alias = params
            .get("alias")
            .map(|s| s.as_str())
            .unwrap_or(&default_alias);
        if alias.trim().is_empty() {
            return Err(ExecutorError::TransformationFailed(format!(
                "{operation_type} parameter 'alias': must not be empty"
            )));
        }
        if alias.trim() == "*" {
            return Err(ExecutorError::TransformationFailed(format!(
                "{operation_type} parameter 'alias': '*' is the whole-row placeholder, not an output column name"
            )));
        }
        if let Some(group_column) = group_by_columns
            .iter()
            .find(|column| column.as_str() == alias.trim())
        {
            return Err(ExecutorError::TransformationFailed(format!(
                "{operation_type} parameter 'alias': repeats grouping column '{group_column}'; choose a different alias"
            )));
        }
        let input_schema = lazy_df.clone().collect_schema().map_err(|error| {
            ExecutorError::TransformationFailed(format!(
                "Failed to inspect the input schema for {operation_type}: {error}"
            ))
        })?;
        if input_schema.get(alias.trim()).is_some() {
            return Err(ExecutorError::TransformationFailed(format!(
                "{operation_type} parameter 'alias': output column '{}' already exists in the input; choose a different alias",
                alias.trim()
            )));
        }

        // Build the aggregation expression
        let agg_expr = match operation_type {
            "Sum" => Self::checked_sum(col(column)),
            "Count" => {
                // Absent means count every row; a value that is not `true` or `false` is an
                // error, not a request for the default.
                let count_nulls = match params.get("count_nulls") {
                    None => true,
                    Some(value) => value.parse::<bool>().map_err(|_| {
                        ExecutorError::TransformationFailed(format!(
                            "Invalid parameter value '{value}' for count_nulls: must be 'true' or 'false'"
                        ))
                    })?,
                };
                if count_nulls {
                    // Count all rows including nulls; 64-bit like SQL COUNT.
                    len().cast(DataType::Int64)
                } else {
                    // Count non-null values; Polars returns UInt32, which would cap
                    // large frames and disagree with the default count's type.
                    col(column).count().cast(DataType::Int64)
                }
            }
            "Average" => col(column).mean(),
            "Min" => col(column).min(),
            "Max" => col(column).max(),
            _ => {
                return Err(ExecutorError::TransformationFailed(format!(
                    "Unknown aggregate operation: {operation_type}"
                )));
            }
        };

        // Add the aggregate as a new column, partitioning only for grouped windows.
        if group_by_columns.is_empty() {
            // A scalar aggregate broadcasts to every input row; an empty
            // window partition instead fails at collection in Polars.
            Ok(lazy_df.with_columns([agg_expr.alias(alias)]))
        } else {
            // Group by specified columns - use window function over partition
            let partition_cols: Vec<Expr> = group_by_columns.iter().map(col).collect();
            let window_expr = agg_expr.over(partition_cols)?.alias(alias);
            Ok(lazy_df.with_columns([window_expr]))
        }
    }

    /// Apply GroupBy transformation with multiple aggregations
    fn apply_group_by(
        &self,
        lazy_df: LazyFrame,
        transformation: &Transformation,
    ) -> Result<LazyFrame, ExecutorError> {
        let params = transformation.params.as_ref().ok_or_else(|| {
            ExecutorError::TransformationFailed("GroupBy requires parameters".to_string())
        })?;
        let group_by = parse_group_by_params(params).map_err(data_param_error)?;

        if group_by.columns.len() > MAX_GROUP_BY_COLUMNS {
            return Err(ExecutorError::TransformationFailed(format!(
                "Too many group_by columns: {} exceeds maximum of {}",
                group_by.columns.len(),
                MAX_GROUP_BY_COLUMNS
            )));
        }

        let agg_exprs = self.aggregation_exprs(&group_by.aggregations)?;
        Ok(group_in_first_appearance_order(
            lazy_df,
            &group_by.columns,
            agg_exprs,
        ))
    }

    /// Execute a full SQL query against the node's input data.
    ///
    /// Registers the input LazyFrame as a named table without collecting it, so
    /// the SQL plan and the upstream transformations run in a single collect
    /// inside the SQL engine. The result is returned as a LazyFrame.
    ///
    /// Multi-table support: if `additional_tables` param is set (JSON object mapping
    /// SQL table names to node IDs), those nodes' outputs are registered as additional
    /// tables from the ExecutionContext. This enables cross-node JOINs.
    ///
    /// Works on all targets (native + WASM) via the Polars-based statement translator.
    fn apply_sql_query(
        &self,
        mut lazy_df: LazyFrame,
        transformation: &Transformation,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError> {
        let params = transformation.params.as_ref().ok_or_else(|| {
            ExecutorError::TransformationFailed("SqlQuery requires parameters".to_string())
        })?;

        let query = params.get("query").ok_or_else(|| {
            ExecutorError::TransformationFailed("SqlQuery requires 'query' parameter".to_string())
        })?;

        let table_name = params
            .get("table_name")
            .map(|s| s.as_str())
            .unwrap_or("input");

        // Resolve the input schema up front so a broken upstream plan keeps its
        // pre-SQL error; the SQL engine collects the input rows exactly once.
        lazy_df.collect_schema().map_err(|e| {
            ExecutorError::TransformationFailed(format!(
                "Failed to collect DataFrame for SQL query: {e}"
            ))
        })?;

        // Execute via SqlEngine — fresh engine per query (tables don't leak)
        let mut engine = seaglass_sql::engine::create_engine_at(ctx.now_utc);
        engine.register_lazy_table(table_name, lazy_df);

        // Register additional tables from other pipeline nodes or named source endpoints
        let mut explicit_sql_names = std::collections::HashSet::new();
        if let Some(additional) = params.get("additional_tables") {
            let table_map: std::collections::HashMap<String, String> =
                serde_json::from_str(additional).map_err(|e| {
                    ExecutorError::TransformationFailed(format!(
                        "Invalid additional_tables JSON: {e}"
                    ))
                })?;

            for (sql_name, node_id) in &table_map {
                explicit_sql_names.insert(sql_name.to_ascii_lowercase());
                let node_df = ctx.node_outputs.get(node_id).ok_or_else(|| {
                    ExecutorError::TransformationFailed(format!(
                        "Node '{node_id}' not found in execution context for table '{sql_name}'. \
                         Ensure the source node executes before this SqlQuery node."
                    ))
                })?;
                engine.register_table(sql_name, node_df).map_err(|e| {
                    ExecutorError::TransformationFailed(format!(
                        "Failed to register table '{sql_name}' from node '{node_id}': {e}"
                    ))
                })?;
            }
        }

        // Auto-register named external source_endpoints as SQL tables unless shadowed.
        for source_alias in ctx.named_source_keys.iter() {
            if source_alias.eq_ignore_ascii_case(table_name)
                || explicit_sql_names.contains(&source_alias.to_ascii_lowercase())
            {
                continue;
            }
            if let Some(source_df) = ctx.node_outputs.get(source_alias) {
                engine
                    .register_table(source_alias, source_df)
                    .map_err(|e| {
                        ExecutorError::TransformationFailed(format!(
                            "Failed to register named source table '{source_alias}': {e}"
                        ))
                    })?;
            }
        }

        let result = engine
            .execute_sql(query)
            .map_err(|e| ExecutorError::TransformationFailed(format!("SQL query failed: {e}")))?;

        Ok(unqualify_sql_result_columns(result).lazy())
    }
}

/// Strip table qualifiers from SQL result names when that keeps them unique.
///
/// `SELECT i.name FROM input i` should expose `name`, not `i.name`, so later
/// pipeline steps can address the column normally. Qualified names stay intact
/// when stripping would collide (for example `i.name` next to `r.name`).
pub(crate) fn unqualify_sql_result_columns(dataframe: DataFrame) -> DataFrame {
    let names = dataframe.get_column_names_owned();
    let stripped: Vec<&str> = names
        .iter()
        .map(|name| match name.as_str().rsplit_once('.') {
            Some((_, leaf)) if !leaf.is_empty() => leaf,
            _ => name.as_str(),
        })
        .collect();

    let mut seen = std::collections::HashSet::with_capacity(stripped.len());
    if !stripped.iter().all(|name| seen.insert(*name)) {
        return dataframe;
    }

    let renames: Vec<(String, String)> = names
        .iter()
        .zip(stripped.iter())
        .filter(|(original, leaf)| original.as_str() != **leaf)
        .map(|(original, leaf)| (original.to_string(), (*leaf).to_string()))
        .collect();

    let mut dataframe = dataframe;
    for (original, leaf) in renames {
        if let Err(error) = dataframe.rename(original.as_str(), PlSmallStr::from(leaf.as_str())) {
            tracing::debug!(%error, "SQL result column kept its qualified name");
            return dataframe;
        }
    }
    dataframe
}

impl ExecutionEngine {
    /// Type-check a ComputedColumn expression against the LazyFrame's schema.
    ///
    /// Best-effort: if schema extraction fails (e.g., complex lazy plan),
    /// skip the check and let Polars catch errors at collect time.
    fn type_check_computed_column(
        &self,
        lazy_df: &LazyFrame,
        transformation: &Transformation,
    ) -> Result<(), ExecutorError> {
        let expression = match transformation
            .params
            .as_ref()
            .and_then(|p| p.get("expression"))
        {
            Some(expr) => expr,
            None => return Ok(()), // Missing param caught later by execute()
        };

        // Best-effort schema extraction from the lazy plan
        let polars_schema = match lazy_df.clone().collect_schema() {
            Ok(s) => s,
            Err(_) => return Ok(()), // Can't infer schema — skip type check
        };

        let schema = seaglass_sql::type_checker::schema_from_polars(&polars_schema);
        if let Err(type_err) = seaglass_sql::type_checker::check_expression_str(expression, &schema)
        {
            return Err(ExecutorError::TransformationFailed(format!(
                "Type error in ComputedColumn expression: {type_err}"
            )));
        }

        Ok(())
    }
}

impl Default for ExecutionEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::OutputMode;
    use chrono::{TimeZone, Utc};
    use seaglass_transformations::factory::DataTransformationFactory;
    use std::collections::HashMap;

    fn grouped_keys(transformation_type: &str, params: [(&str, &str); 2]) -> Vec<Option<String>> {
        let dataframe = df! {
            "dept" => [Some("SALES"), None, Some("ENG"), Some("SALES"), None, Some("ADMIN")],
            "score" => [5_i64, 1, 10, 20, 2, 3],
        }
        .expect("fixture should build");
        let mut transformation =
            crate::schema::Transformation::new(transformation_type, "*", "group");
        transformation.enabled = true;
        transformation.params = Some(
            params
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect(),
        );

        let engine = ExecutionEngine::new();
        let lazy = if transformation_type == "GroupBy" {
            engine.apply_group_by(dataframe.lazy(), &transformation)
        } else {
            engine.apply_aggregate(dataframe.lazy(), &transformation)
        };
        let grouped = lazy
            .expect("grouping should build")
            .collect()
            .expect("grouping should collect");
        grouped
            .column("dept")
            .expect("group key column")
            .str()
            .expect("string group key")
            .iter()
            .map(|key| key.map(str::to_string))
            .collect()
    }

    #[test]
    fn grouping_emits_groups_in_first_appearance_order() {
        let aggregations = r#"[{"column":"score","function":"sum","alias":"total"}]"#;
        let expected = vec![
            Some("SALES".to_string()),
            None,
            Some("ENG".to_string()),
            Some("ADMIN".to_string()),
        ];
        assert_eq!(
            grouped_keys(
                "Aggregate",
                [("group_by", r#"["dept"]"#), ("aggregations", aggregations)]
            ),
            expected
        );
        assert_eq!(
            grouped_keys(
                "GroupBy",
                [("columns", "dept"), ("aggregations", aggregations)]
            ),
            expected
        );
    }

    fn count_with(count_nulls: Option<&str>) -> Result<Vec<i64>, ExecutorError> {
        let dataframe = df! {
            "g" => ["a", "a", "b"],
            "v" => [Some(1_i64), None, Some(3)],
        }
        .expect("fixture should build");
        let mut transformation = crate::schema::Transformation::new("Count", "v", "count");
        transformation.enabled = true;
        let mut params = HashMap::from([("group_by".to_string(), "g".to_string())]);
        if let Some(value) = count_nulls {
            params.insert("count_nulls".to_string(), value.to_string());
        }
        transformation.params = Some(params);

        let counted = ExecutionEngine::new()
            .apply_simple_aggregate(dataframe.lazy(), "Count", &transformation)?
            .collect()
            .expect("count should collect");
        let counts = counted
            .column("count")
            .and_then(|column| column.cast(&DataType::Int64))
            .expect("count column");
        Ok(counts
            .i64()
            .expect("integer counts")
            .iter()
            .flatten()
            .collect())
    }

    #[test]
    fn simple_aggregates_default_when_params_are_absent() {
        // Every parameter of these aggregates is optional and the contract makes `params`
        // optional, but a missing map failed with `Sum requires parameters`.
        let dataframe = df! { "v" => [1_i64, 2, 3] }.expect("fixture should build");
        for (operation, alias, expected) in [
            ("Sum", "v_sum", "6"),
            ("Count", "count", "3"),
            ("Average", "v_avg", "2.0"),
            ("Min", "v_min", "1"),
            ("Max", "v_max", "3"),
        ] {
            let mut transformation = crate::schema::Transformation::new(operation, "v", "alias");
            transformation.enabled = true;
            transformation.params = None;

            let aggregated = ExecutionEngine::new()
                .apply_simple_aggregate(dataframe.clone().lazy(), operation, &transformation)
                .expect("optional parameters may be omitted")
                .collect()
                .expect("the aggregate should collect");

            assert_eq!(aggregated.height(), 3, "{operation} broadcasts");
            let value = aggregated
                .column(alias)
                .unwrap_or_else(|_| panic!("{operation} should write '{alias}'"))
                .get(0)
                .expect("first row")
                .to_string()
                .trim_matches('"')
                .to_string();
            assert_eq!(value, expected, "{operation}");
        }
    }

    #[test]
    fn counts_are_64_bit() {
        let dataframe = df! {
            "v" => [Some(1_i64), None, Some(3)],
        }
        .expect("fixture should build");
        for count_nulls in [true, false] {
            let mut transformation = crate::schema::Transformation::new("Count", "v", "count");
            transformation.enabled = true;
            transformation.params = Some(HashMap::from([(
                "count_nulls".to_string(),
                count_nulls.to_string(),
            )]));
            let counted = ExecutionEngine::new()
                .apply_simple_aggregate(dataframe.clone().lazy(), "Count", &transformation)
                .expect("count should build")
                .collect()
                .expect("count should collect");
            assert_eq!(
                counted.column("count").expect("count column").dtype(),
                &DataType::Int64,
                "count_nulls = {count_nulls}"
            );
        }
    }

    #[test]
    fn count_nulls_selects_between_all_rows_and_non_null_values() {
        assert_eq!(count_with(None).expect("default counts"), [2, 2, 1]);
        assert_eq!(count_with(Some("true")).expect("true counts"), [2, 2, 1]);
        assert_eq!(count_with(Some("false")).expect("false counts"), [1, 1, 1]);
    }

    #[test]
    fn count_refuses_a_count_nulls_value_that_is_not_a_boolean() {
        // `no` used to be read as the default `true`, so nulls were counted anyway.
        let error = count_with(Some("no")).expect_err("a non-boolean count_nulls is refused");

        assert!(
            error.to_string().contains(
                "Invalid parameter value 'no' for count_nulls: must be 'true' or 'false'"
            ),
            "{error}"
        );
    }

    fn sum_by(group_by: &str) -> Result<Vec<i64>, ExecutorError> {
        let dataframe = df! {
            "g" => ["a", "a", "b"],
            "h, x" => ["p", "q", "p"],
            "v" => [1_i64, 2, 3],
        }
        .expect("fixture should build");
        let mut transformation = crate::schema::Transformation::new("Sum", "v", "sum");
        transformation.enabled = true;
        transformation.params = Some(HashMap::from([(
            "group_by".to_string(),
            group_by.to_string(),
        )]));

        let summed = ExecutionEngine::new()
            .apply_simple_aggregate(dataframe.lazy(), "Sum", &transformation)?
            .collect()
            .expect("sum should collect");
        let sums = summed
            .column("v_sum")
            .and_then(|column| column.cast(&DataType::Int64))
            .expect("sum column");
        Ok(sums.i64().expect("integer sums").iter().flatten().collect())
    }

    #[test]
    fn integer_sum_fails_on_overflow_instead_of_wrapping_or_panicking() {
        let dataframe = df! {
            "g" => ["a", "a"],
            "v" => [i64::MAX, 1_i64],
        }
        .expect("fixture should build");

        for group_by in [None, Some("g")] {
            let mut transformation = crate::schema::Transformation::new("Sum", "v", "sum");
            transformation.enabled = true;
            transformation.params = group_by
                .map(|group_by| HashMap::from([("group_by".to_string(), group_by.to_string())]));

            let collected = ExecutionEngine::new()
                .apply_simple_aggregate(dataframe.clone().lazy(), "Sum", &transformation)
                .expect("sum expression should build")
                .collect();
            let error = collected.expect_err("an overflowing sum must fail");
            assert!(
                error
                    .to_string()
                    .contains("SUM overflowed the 64-bit integer range"),
                "{error}"
            );
        }
    }

    #[test]
    fn aggregate_sum_fails_on_overflow_instead_of_wrapping() {
        let dataframe = df! {
            "g" => ["a", "a"],
            "v" => [i64::MAX, 1_i64],
        }
        .expect("fixture should build");
        let mut transformation = crate::schema::Transformation::new("GroupBy", "", "sum");
        transformation.enabled = true;
        transformation.params = Some(HashMap::from([
            ("columns".to_string(), "g".to_string()),
            (
                "aggregations".to_string(),
                r#"[{"column":"v","function":"sum","alias":"total"}]"#.to_string(),
            ),
        ]));

        let collected = ExecutionEngine::new()
            .apply_group_by(dataframe.lazy(), &transformation)
            .expect("grouped sum expression should build")
            .collect();
        let error = collected.expect_err("an overflowing group sum must fail");
        assert!(
            error
                .to_string()
                .contains("SUM overflowed the 64-bit integer range"),
            "{error}"
        );
    }

    #[test]
    fn all_null_groups_follow_the_documented_polars_values() {
        // `docs/transformations.md`: `Sum` of an all-null group is 0 (Polars adds nulls as
        // zeros), while `mean`/`min`/`max` are null and `count` counts rows unless
        // `count_nulls = false`. `SqlQuery`'s SUM is NULL there instead, which the SQL tests
        // cover.
        use polars::prelude::DataType::Float64;

        let run = |operation: &str, column: &str, params: HashMap<String, String>| {
            let dataframe = df! {
                "g" => ["a", "a", "b"],
                "v" => [None::<i64>, None, Some(5)],
            }
            .expect("fixture should build");
            let mut transformation = crate::schema::Transformation::new(operation, column, "agg");
            transformation.enabled = true;
            transformation.params = Some(params);
            ExecutionEngine::new()
                .apply_simple_aggregate(dataframe.lazy(), operation, &transformation)
                .expect("aggregate should build")
                .collect()
                .expect("aggregate should collect")
        };
        let grouped = || HashMap::from([("group_by".to_string(), "g".to_string())]);

        let sums = run("Sum", "v", grouped());
        let sums = sums
            .column("v_sum")
            .and_then(|column| column.cast(&DataType::Int64))
            .expect("sum column")
            .i64()
            .expect("integer sums")
            .iter()
            .collect::<Vec<_>>();
        assert_eq!(sums, [Some(0), Some(0), Some(5)]);

        for (operation, name) in [("Average", "v_avg"), ("Min", "v_min"), ("Max", "v_max")] {
            let frame = run(operation, "v", grouped());
            let column = frame.column(name).expect("aggregate column");
            let values: Vec<Option<f64>> = if column.dtype() == &Float64 {
                column.f64().expect("float column").iter().collect()
            } else {
                column
                    .cast(&Float64)
                    .expect("cast column")
                    .f64()
                    .expect("float column")
                    .iter()
                    .collect()
            };
            assert_eq!(
                values,
                [None, None, Some(5.0)],
                "{operation} over an all-null group is null"
            );
        }

        let counts = run("Count", "v", grouped());
        let counts = counts
            .column("count")
            .and_then(|column| column.cast(&DataType::Int64))
            .expect("count column")
            .i64()
            .expect("integer counts")
            .iter()
            .collect::<Vec<_>>();
        assert_eq!(counts, [Some(2), Some(2), Some(1)]);

        let non_null = run(
            "Count",
            "v",
            HashMap::from([
                ("group_by".to_string(), "g".to_string()),
                ("count_nulls".to_string(), "false".to_string()),
            ]),
        );
        let non_null = non_null
            .column("count")
            .and_then(|column| column.cast(&DataType::Int64))
            .expect("count column")
            .i64()
            .expect("integer counts")
            .iter()
            .collect::<Vec<_>>();
        assert_eq!(non_null, [Some(0), Some(0), Some(1)]);
    }

    #[test]
    fn window_aggregates_read_group_by_as_a_json_array_or_a_comma_list() {
        // A JSON array used to be split on commas, so `["g"]` looked for a column named `["g"]`.
        assert_eq!(sum_by("g").expect("comma list"), [3, 3, 3]);
        assert_eq!(sum_by(r#"["g"]"#).expect("JSON array"), [3, 3, 3]);
        assert_eq!(
            sum_by(r#"["g", "h, x"]"#).expect("a name with a comma"),
            [1, 2, 3]
        );
        assert_eq!(sum_by("g, ").expect("a trailing comma"), [3, 3, 3]);

        let error = sum_by(r#"["g""#).expect_err("malformed JSON is refused");
        assert!(error.to_string().contains("group_by"), "{error}");
    }

    #[test]
    fn count_distinct_ignores_nulls_like_count() {
        let dataframe = df! {
            "group" => ["a", "a", "a", "b", "b", "c"],
            "value" => [Some(1_i64), Some(2), None, Some(5), Some(5), None],
        }
        .expect("fixture should build");
        let mut transformation = crate::schema::Transformation::new("Aggregate", "*", "group");
        transformation.enabled = true;
        transformation.params = Some(HashMap::from([
            ("group_by".to_string(), r#"["group"]"#.to_string()),
            (
                "aggregations".to_string(),
                r#"[{"column":"value","function":"count_distinct","alias":"distinct_values"}]"#
                    .to_string(),
            ),
        ]));

        let grouped = ExecutionEngine::new()
            .apply_aggregate(dataframe.lazy(), &transformation)
            .expect("aggregate should build")
            .collect()
            .expect("aggregate should collect");

        let distinct_values = grouped.column("distinct_values").expect("count column");
        assert_eq!(distinct_values.dtype(), &DataType::Int64);
        let counts = distinct_values
            .clone()
            .cast(&DataType::Int64)
            .expect("count column");
        let counts = counts
            .i64()
            .expect("integer counts")
            .iter()
            .flatten()
            .collect::<Vec<_>>();
        assert_eq!(counts, [2, 1, 0]);
    }

    #[test]
    fn sql_result_columns_drop_unique_table_qualifiers() {
        let dataframe = df! {
            "i.name" => ["ada"],
            "r.dept" => ["eng"],
        }
        .expect("fixture should build");

        let renamed = super::unqualify_sql_result_columns(dataframe);
        let names = renamed
            .get_column_names()
            .iter()
            .map(|name| name.as_str().to_string())
            .collect::<Vec<_>>();
        assert_eq!(names, ["name", "dept"]);
    }

    #[test]
    fn sql_result_columns_keep_qualifiers_that_would_collide() {
        let dataframe = df! {
            "i.name" => ["ada"],
            "r.name" => ["Ada"],
        }
        .expect("fixture should build");

        let renamed = super::unqualify_sql_result_columns(dataframe);
        let names = renamed
            .get_column_names()
            .iter()
            .map(|name| name.as_str().to_string())
            .collect::<Vec<_>>();
        assert_eq!(names, ["i.name", "r.name"]);
    }

    const SORT_PARAMS_LEGACY: &str = "column=amount,ascending=false";
    const DEDUPLICATE_PARAMS_LEGACY: &str = r#"columns=["email"]"#;
    const GROUP_BY_PARAMS_LEGACY: &str = r#"columns=["region"],aggregations={"amount":"sum"}"#;
    const AGGREGATE_PARAMS_LEGACY: &str = r#"aggregations={"amount":"sum"}"#;
    const INVALID_DEDUPLICATE_PARAMS: &str = r#"columns=["email"],keep=middle"#;
    const INVALID_AGGREGATE_PARAMS: &str = r#"aggregations={"amount":"bogus"}"#;
    const SEPARATOR_UNUSED: &str = ",";
    const AMOUNT_COLUMN: &str = "amount";
    const EMAIL_COLUMN: &str = "email";
    const REGION_COLUMN: &str = "region";
    const SUM_ALIAS: &str = "amount_sum";
    const LOW_AMOUNT: i64 = 1;
    const MID_AMOUNT: i64 = 2;
    const HIGH_AMOUNT: i64 = 3;
    const TOTAL_AMOUNT: i64 = 6;
    const UNIQUE_ROW_COUNT: usize = 2;
    const GROUPED_ROW_COUNT: usize = 1;
    const COMPUTED_RESULT_COLUMN: &str = "value_ComputedColumn";
    const COMPUTED_INPUT_COLUMN: &str = "value";
    const CURRENT_DATE_EXPRESSION: &str = "CURRENT_DATE";
    const OUTPUT_COLUMN_PARAMETER: &str = "output_column";
    const EXPRESSION_PARAMETER: &str = "expression";
    const FIRST_YEAR: i32 = 2026;
    const SECOND_YEAR: i32 = 2027;
    const TEST_MONTH: u32 = 5;
    const TEST_DAY: u32 = 5;
    const TEST_HOUR: u32 = 12;
    const TEST_MINUTE: u32 = 30;
    const TEST_SECOND: u32 = 45;

    fn factory_transformation(
        transformation_type: &str,
        params: &str,
    ) -> Result<Transformation, ExecutorError> {
        DataTransformationFactory::create_transformation(
            transformation_type,
            "",
            params,
            SEPARATOR_UNUSED,
        )
        .map_err(|error| ExecutorError::TransformationFailed(error.to_string()))
    }

    fn collect_factory_row_operation(
        input: DataFrame,
        transformation_type: &str,
        params: &str,
    ) -> Result<DataFrame, ExecutorError> {
        let transformation = factory_transformation(transformation_type, params)?;
        ExecutionEngine::new()
            .apply_row_operation(
                input.lazy(),
                transformation_type,
                &transformation,
                &ExecutionContext::default(),
            )?
            .collect()
            .map_err(|error| ExecutorError::TransformationFailed(error.to_string()))
    }

    fn i64_values(dataframe: &DataFrame, column: &str) -> Vec<i64> {
        dataframe
            .column(column)
            .expect("expected i64 column")
            .i64()
            .expect("expected i64 dtype")
            .into_no_null_iter()
            .collect()
    }

    fn string_values(dataframe: &DataFrame, column: &str) -> Vec<String> {
        dataframe
            .column(column)
            .expect("expected string column")
            .str()
            .expect("expected string dtype")
            .iter()
            .flatten()
            .map(str::to_string)
            .collect()
    }

    fn collect_computed_column_at(year: i32) -> Result<DataFrame, ExecutorError> {
        let input = df![COMPUTED_INPUT_COLUMN => &[LOW_AMOUNT]]
            .expect("computed-column input should build");
        let transformation = computed_current_date_transformation();
        let context = ExecutionContext::new_at(fixed_time(year));
        ExecutionEngine::new()
            .apply_optimized_transformation(
                input.lazy(),
                &OptimizedTransformation::Single(transformation),
                &context,
            )?
            .collect()
            .map_err(|error| ExecutorError::TransformationFailed(error.to_string()))
    }

    fn computed_current_date_transformation() -> Transformation {
        Transformation::new(
            "ComputedColumn",
            COMPUTED_INPUT_COLUMN,
            "current date proof",
        )
        .with_params(HashMap::from([
            (
                EXPRESSION_PARAMETER.to_string(),
                CURRENT_DATE_EXPRESSION.to_string(),
            ),
            (
                OUTPUT_COLUMN_PARAMETER.to_string(),
                COMPUTED_RESULT_COLUMN.to_string(),
            ),
        ]))
        .with_output_mode(OutputMode::CustomColumn(COMPUTED_RESULT_COLUMN.to_string()))
    }

    fn fixed_time(year: i32) -> chrono::DateTime<Utc> {
        Utc.with_ymd_and_hms(
            year,
            TEST_MONTH,
            TEST_DAY,
            TEST_HOUR,
            TEST_MINUTE,
            TEST_SECOND,
        )
        .single()
        .expect("fixed execution timestamp should be valid")
    }

    #[test]
    fn computed_column_current_date_uses_execution_context_timestamp() {
        let first = collect_computed_column_at(FIRST_YEAR)
            .expect("computed column should execute with first timestamp");
        let replay = collect_computed_column_at(FIRST_YEAR)
            .expect("computed column replay should execute with same timestamp");
        let changed = collect_computed_column_at(SECOND_YEAR)
            .expect("computed column should execute with changed timestamp");

        assert_eq!(first, replay);
        assert_ne!(first, changed);
        assert!(first.column(COMPUTED_RESULT_COLUMN).is_ok());
    }

    #[test]
    fn factory_sort_params_execute_through_lazy_engine() {
        let input = df![AMOUNT_COLUMN => &[LOW_AMOUNT, HIGH_AMOUNT, MID_AMOUNT]]
            .expect("test dataframe should build");

        let result = collect_factory_row_operation(input, "Sort", SORT_PARAMS_LEGACY)
            .expect("factory sort should execute");

        assert_eq!(
            i64_values(&result, AMOUNT_COLUMN),
            vec![HIGH_AMOUNT, MID_AMOUNT, LOW_AMOUNT]
        );
    }

    #[test]
    fn factory_deduplicate_params_execute_through_lazy_engine() {
        let input = df![
            EMAIL_COLUMN => &["a@example.com", "b@example.com", "a@example.com"],
            AMOUNT_COLUMN => &[LOW_AMOUNT, MID_AMOUNT, HIGH_AMOUNT],
        ]
        .expect("test dataframe should build");

        let result = collect_factory_row_operation(input, "Deduplicate", DEDUPLICATE_PARAMS_LEGACY)
            .expect("factory deduplicate should execute");

        assert_eq!(result.height(), UNIQUE_ROW_COUNT);
        assert_eq!(
            string_values(&result, EMAIL_COLUMN),
            vec!["a@example.com".to_string(), "b@example.com".to_string()]
        );
    }

    #[test]
    fn deduplicate_refuses_a_key_column_the_input_lacks() {
        // A misspelled key was dropped from the selector, so `columns = "email,amout"`
        // deduplicated on `email` alone and removed rows with different amounts.
        let input = df![
            EMAIL_COLUMN => &["a@example.com", "a@example.com"],
            AMOUNT_COLUMN => &[LOW_AMOUNT, MID_AMOUNT],
        ]
        .expect("test dataframe should build");

        let transformation =
            Transformation::new("Deduplicate", "*", "misspelled key").with_params(HashMap::from([
                ("columns".to_string(), format!("{EMAIL_COLUMN},amout")),
            ]));

        let error = ExecutionEngine::new()
            .apply_row_operation(
                input.lazy(),
                "Deduplicate",
                &transformation,
                &ExecutionContext::default(),
            )
            .and_then(|lazy| {
                lazy.collect()
                    .map_err(|error| ExecutorError::TransformationFailed(error.to_string()))
            })
            .expect_err("a missing key column must fail");

        assert!(error.to_string().contains("amout"), "{error}");
    }

    #[test]
    fn factory_aggregate_params_execute_through_lazy_engine() {
        let input = df![AMOUNT_COLUMN => &[LOW_AMOUNT, MID_AMOUNT, HIGH_AMOUNT]]
            .expect("test dataframe should build");

        let result = collect_factory_row_operation(input, "Aggregate", AGGREGATE_PARAMS_LEGACY)
            .expect("factory aggregate should execute");

        assert_eq!(i64_values(&result, SUM_ALIAS), vec![TOTAL_AMOUNT]);
    }

    #[test]
    fn sum_without_grouping_broadcasts_total_and_preserves_input_rows() {
        let input = df![
            REGION_COLUMN => &["east", "east", "west"],
            AMOUNT_COLUMN => &[10i64, 20, 40],
        ]
        .unwrap();
        let transformation = Transformation::new("Sum", AMOUNT_COLUMN, "whole table sum")
            .with_params(HashMap::new());

        let result = ExecutionEngine::new()
            .apply_row_operation(
                input.lazy(),
                "Sum",
                &transformation,
                &ExecutionContext::default(),
            )
            .unwrap()
            .collect()
            .unwrap();

        assert_eq!(i64_values(&result, AMOUNT_COLUMN), [10, 20, 40]);
        assert_eq!(
            string_values(&result, REGION_COLUMN),
            ["east", "east", "west"]
        );
        assert_eq!(i64_values(&result, SUM_ALIAS), [70, 70, 70]);
    }

    #[test]
    fn sum_with_grouping_broadcasts_partition_totals() {
        let input = df![
            REGION_COLUMN => &["east", "east", "west"],
            AMOUNT_COLUMN => &[10i64, 20, 40],
        ]
        .unwrap();
        let transformation =
            Transformation::new("Sum", AMOUNT_COLUMN, "partition sum").with_params(HashMap::from(
                [("group_by".to_string(), REGION_COLUMN.to_string())],
            ));

        let result = ExecutionEngine::new()
            .apply_row_operation(
                input.lazy(),
                "Sum",
                &transformation,
                &ExecutionContext::default(),
            )
            .unwrap()
            .collect()
            .unwrap();

        assert_eq!(i64_values(&result, SUM_ALIAS), [30, 30, 40]);
        assert_eq!(i64_values(&result, AMOUNT_COLUMN), [10, 20, 40]);
    }

    #[test]
    fn factory_group_by_params_execute_through_lazy_engine() {
        let input = df![
            REGION_COLUMN => &["east", "east", "east"],
            AMOUNT_COLUMN => &[LOW_AMOUNT, MID_AMOUNT, HIGH_AMOUNT],
        ]
        .expect("test dataframe should build");

        let result = collect_factory_row_operation(input, "GroupBy", GROUP_BY_PARAMS_LEGACY)
            .expect("factory group by should execute");

        assert_eq!(result.height(), GROUPED_ROW_COUNT);
        assert_eq!(
            string_values(&result, REGION_COLUMN),
            vec!["east".to_string()]
        );
        assert_eq!(i64_values(&result, SUM_ALIAS), vec![TOTAL_AMOUNT]);
    }

    #[test]
    fn factory_deduplicate_rejects_unknown_keep_strategy() {
        let input = df![EMAIL_COLUMN => &["a@example.com"]].expect("test dataframe should build");

        let error = collect_factory_row_operation(input, "Deduplicate", INVALID_DEDUPLICATE_PARAMS)
            .expect_err("invalid keep strategy should fail");

        assert!(error.to_string().contains("keep"));
    }

    #[test]
    fn factory_aggregate_rejects_unknown_function() {
        let input = df![AMOUNT_COLUMN => &[LOW_AMOUNT]].expect("test dataframe should build");

        let error = collect_factory_row_operation(input, "Aggregate", INVALID_AGGREGATE_PARAMS)
            .expect_err("invalid aggregate function should fail");

        assert!(error.to_string().contains("bogus"));
    }
}
