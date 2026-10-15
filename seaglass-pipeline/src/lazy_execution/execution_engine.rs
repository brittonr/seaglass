//! Execution engine for lazy DataFrame operations
//!
//! This module handles the actual execution of optimized transformations
//! on LazyFrames, including transformation application and operation handling.

use super::{ExecutionContext, OptimizedTransformation};
use crate::executor::ExecutorError;
use crate::schema::{OutputMode, Transformation};
use polars::prelude::*;
use seaglass_dataframe_model::polars_engine::InMemoryCollect;
use seaglass_sql::engine::SqlEngine;
use seaglass_transform_polars::data_param_contracts::{
    parse_aggregate_params, parse_deduplicate_params, parse_group_by_params, parse_sort_params,
    AggregationSpec, DataParamContractError, DeduplicateKeep,
};

/// Tiger Style: Fixed limit on number of aggregations to prevent unbounded processing.
const MAX_AGGREGATIONS: usize = 1000;

/// Tiger Style: Fixed limit on number of group-by columns.
const MAX_GROUP_BY_COLUMNS: usize = 100;
/// Delta degrees of freedom for sample standard deviation/variance.
const SAMPLE_STAT_DDOF: u8 = 1;

fn data_param_error(error: DataParamContractError) -> ExecutorError {
    ExecutorError::TransformationFailed(error.to_string())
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
            OptimizedTransformation::Combined {
                transformations: _,
                expr,
                output_column,
            } => {
                // Apply the pre-computed combined expression
                let result = lazy_df.with_columns([expr.clone().alias(output_column)]);
                Ok(result)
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

        // Apply based on output mode
        let result = match &transformation.output_mode {
            OutputMode::Replace => lazy_df.with_columns([expr.alias(&transformation.column)]),
            OutputMode::NewColumn => {
                let new_col_name =
                    format!("{}_{}", transformation.column, transformation.type_name);
                lazy_df.with_columns([expr.alias(&new_col_name)])
            }
            OutputMode::CustomColumn(name) => lazy_df.with_columns([expr.alias(name)]),
        };

        Ok(result)
    }

    /// Apply a row-level operation (filter, sort, deduplicate)
    pub fn apply_row_operation(
        &self,
        lazy_df: LazyFrame,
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

                // Tiger Style: Build sort expressions from normalized contracts so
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

                let names: std::sync::Arc<[PlSmallStr]> = deduplicate
                    .columns
                    .iter()
                    .map(|column| PlSmallStr::from(column.as_str()))
                    .collect();
                let selector = Selector::ByName {
                    names,
                    strict: false,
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
        // First check if where_clause is directly set on transformation
        if let Some(where_clause) = &transformation.where_clause {
            if !where_clause.trim().is_empty() {
                // Use the condition parser to parse where_clause
                let adapter = seaglass_sql::WhereClauseAdapter::new();
                return adapter.parse_where_clause(where_clause).map_err(|e| {
                    ExecutorError::TransformationFailed(format!(
                        "Failed to parse where_clause: {e}"
                    ))
                });
            }
        }

        // Fall back to params.condition or params.where_clause for backward compatibility
        let params = transformation.params.as_ref().ok_or_else(|| {
            ExecutorError::TransformationFailed(
                "Filter transformation requires where_clause or params.condition".to_string(),
            )
        })?;

        let condition_str = params
            .get("condition")
            .or_else(|| params.get("where_clause"))
            .ok_or_else(|| {
                ExecutorError::TransformationFailed(
                    "Filter transformation requires 'where_clause' field or 'condition' parameter"
                        .to_string(),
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

        // Tiger Style: Validate group_by column count is within bounds.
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
            let group_by_strs: Vec<&str> = aggregate.group_by.iter().map(String::as_str).collect();
            Ok(lazy_df.group_by(group_by_strs).agg(agg_exprs))
        }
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
                "sum" => base_expr.sum(),
                "avg" | "mean" => base_expr.mean(),
                "min" => base_expr.min(),
                "max" => base_expr.max(),
                "count" => {
                    if aggregation.column == "*" {
                        len()
                    } else {
                        base_expr.count()
                    }
                }
                "count_distinct" => base_expr.n_unique(),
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
        let params = transformation.params.as_ref().ok_or_else(|| {
            ExecutorError::TransformationFailed(format!("{operation_type} requires parameters"))
        })?;

        // Handle GroupBy specially - it always does traditional aggregation
        if operation_type == "GroupBy" {
            return self.apply_group_by(lazy_df, transformation);
        }

        // Parse group_by columns if present
        let group_by_columns = if let Some(group_by_str) = params.get("group_by") {
            if group_by_str.trim().is_empty() {
                Vec::new()
            } else {
                group_by_str
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .collect::<Vec<String>>()
            }
        } else {
            Vec::new()
        };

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

        // Build the aggregation expression
        let agg_expr = match operation_type {
            "Sum" => col(column).sum(),
            "Count" => {
                if params
                    .get("count_nulls")
                    .and_then(|s| s.parse::<bool>().ok())
                    .unwrap_or(true)
                {
                    len() // Count all rows including nulls
                } else {
                    col(column).count() // Count non-null values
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
        let group_by_strs: Vec<&str> = group_by.columns.iter().map(String::as_str).collect();
        Ok(lazy_df.group_by(group_by_strs).agg(agg_exprs))
    }

    /// Execute a full SQL query against the node's input data via DataFusion.
    ///
    /// Materializes the LazyFrame (unavoidable — DataFusion needs concrete Arrow data),
    /// registers it as a named table, executes the SQL, and returns the result as a LazyFrame.
    ///
    /// Multi-table support: if `additional_tables` param is set (JSON object mapping
    /// SQL table names to node IDs), those nodes' outputs are registered as additional
    /// tables from the ExecutionContext. This enables cross-node JOINs.
    ///
    /// Works on all targets (native + WASM) via the Polars-based statement translator.
    fn apply_sql_query(
        &self,
        lazy_df: LazyFrame,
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

        // Materialize: LazyFrame → DataFrame (required for SQL execution)
        let df = lazy_df.collect_in_memory().map_err(|e| {
            ExecutorError::TransformationFailed(format!(
                "Failed to collect DataFrame for SQL query: {e}"
            ))
        })?;

        // Execute via SqlEngine — fresh engine per query (tables don't leak)
        let mut engine = seaglass_sql::engine::create_engine_at(ctx.now_utc);
        engine.register_table(table_name, &df).map_err(|e| {
            ExecutorError::TransformationFailed(format!(
                "Failed to register table '{table_name}': {e}"
            ))
        })?;

        // Register additional tables from other pipeline nodes
        if let Some(additional) = params.get("additional_tables") {
            let table_map: std::collections::HashMap<String, String> =
                serde_json::from_str(additional).map_err(|e| {
                    ExecutorError::TransformationFailed(format!(
                        "Invalid additional_tables JSON: {e}"
                    ))
                })?;

            for (sql_name, node_id) in &table_map {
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

        let result = engine
            .execute_sql(query)
            .map_err(|e| ExecutorError::TransformationFailed(format!("SQL query failed: {e}")))?;

        Ok(result.lazy())
    }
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
    use chrono::{TimeZone, Utc};
    use seaglass_transformations::factory::DataTransformationFactory;
    use std::collections::HashMap;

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
