//! Lazy execution system for optimized DataFrame operations
//!
//! This module provides a modular approach to lazy evaluation, breaking down
//! the functionality into focused components:
//!
//! - `query_planner`: Builds and optimizes query plans
//! - `column_analyzer`: Analyzes column dependencies for pruning
//! - `execution_engine`: Executes transformations on LazyFrames
//! - `export_operations`: Handles data export to various formats

pub mod column_analyzer;
pub mod execution_engine;
pub mod export_operations;
pub mod query_planner;

// Re-export core types and traits for easy access
pub use column_analyzer::ColumnAnalyzer;
pub use execution_engine::ExecutionEngine;
pub use export_operations::ExportOperations;
pub use query_planner::QueryPlanner;

use crate::column_tracker::ColumnTracker;
use crate::executor::ExecutorError;
use crate::schema::{Node, Pipeline, Transformation};
use chrono::{DateTime, Utc};
use polars::prelude::*;
use seaglass_dataframe_model::shared_df::SharedDataFrame;
use std::collections::HashMap;
use std::sync::Arc;

/// Context for transformations that need access to other nodes' data.
///
/// Currently used by SqlQuery for multi-table SQL queries. The context carries
/// materialized outputs from previously-executed nodes so SqlQuery can register
/// them as additional DataFusion tables for cross-node JOINs.
///
/// Empty by default — callers that don't need multi-table support pass
/// `&ExecutionContext::default()` and no table behavior changes. Time-aware
/// callers should use `ExecutionContext::new_at(...)`.
pub struct ExecutionContext {
    /// Available node outputs keyed by node ID.
    /// Populated by `process_node` during eager execution.
    /// Empty during fully-lazy execution (no materialized outputs available).
    pub node_outputs: Arc<HashMap<String, SharedDataFrame>>,
    /// Timestamp captured at the execution boundary and used by SQL time functions.
    pub now_utc: DateTime<Utc>,
}

impl ExecutionContext {
    /// Build an execution context with an explicit timestamp.
    pub fn new_at(now_utc: DateTime<Utc>) -> Self {
        Self {
            node_outputs: Arc::new(HashMap::new()),
            now_utc,
        }
    }
}

impl Default for ExecutionContext {
    fn default() -> Self {
        Self::new_at(DateTime::<Utc>::from(std::time::UNIX_EPOCH))
    }
}

/// Represents a lazy query plan for a node
#[derive(Debug, Clone)]
pub struct LazyQueryPlan {
    /// Node ID this plan is for
    pub node_id: String,
    /// Input source for the node
    pub input_source: String,
    /// Transformations to apply (may be optimized/combined)
    pub transformations: Vec<OptimizedTransformation>,
    /// Columns required from input
    pub required_input_columns: Vec<String>,
    /// Columns that will be in output
    pub output_columns: Vec<String>,
}

/// Represents an optimized transformation or batch of transformations
#[derive(Debug, Clone)]
pub enum OptimizedTransformation {
    /// Single transformation that couldn't be optimized
    Single(Transformation),
    /// Executor-owned schema mutation or output side effect, at its original index.
    ExecutorManaged(Transformation),
    /// Multiple transformations combined into one operation
    Combined {
        transformations: Vec<Transformation>,
        /// Combined expression that applies all transformations
        expr: Expr,
        /// Output column name
        output_column: String,
    },
    /// Row-level operation (filter, sort, deduplicate)
    RowOperation {
        operation_type: String,
        transformation: Transformation,
    },
}

/// Trait for building and optimizing lazy query plans
pub trait LazyPipelineExecutor {
    /// Build a query plan for the entire pipeline
    fn build_query_plan(&self, pipeline: &Pipeline) -> Result<Vec<LazyQueryPlan>, ExecutorError>;

    /// Optimize a query plan by combining operations
    fn optimize_plan(&self, plan: LazyQueryPlan) -> Result<LazyQueryPlan, ExecutorError>;

    /// Execute a lazy query plan
    fn execute_plan(
        &self,
        plan: &LazyQueryPlan,
        input: LazyFrame,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError>;
}

/// Default implementation of lazy pipeline executor
pub struct DefaultLazyExecutor {
    /// Column tracker for pruning analysis
    #[allow(dead_code)] // Reserved for future column tracking integration
    column_tracker: Option<ColumnTracker>,
    /// Query planner for building plans
    query_planner: QueryPlanner,
    /// Column analyzer for dependency analysis
    column_analyzer: ColumnAnalyzer,
    /// Execution engine for applying transformations
    execution_engine: ExecutionEngine,
    /// Export operations handler
    export_operations: ExportOperations,
}

impl Default for DefaultLazyExecutor {
    fn default() -> Self {
        Self::new()
    }
}

impl DefaultLazyExecutor {
    /// Create a new executor with column tracking
    pub fn with_column_tracking() -> Self {
        Self {
            column_tracker: Some(ColumnTracker::new()),
            query_planner: QueryPlanner::new(),
            column_analyzer: ColumnAnalyzer::new(),
            execution_engine: ExecutionEngine::new(),
            export_operations: ExportOperations::new(),
        }
    }

    /// Create a new executor without column tracking
    pub fn new() -> Self {
        Self {
            column_tracker: None,
            query_planner: QueryPlanner::new(),
            column_analyzer: ColumnAnalyzer::new(),
            execution_engine: ExecutionEngine::new(),
            export_operations: ExportOperations::new(),
        }
    }

    /// Build a query plan for a single node
    pub fn build_node_plan(&self, node: &Node) -> Result<LazyQueryPlan, ExecutorError> {
        self.query_planner.build_node_plan(node)
    }

    /// Optimize transformations by combining compatible operations
    pub fn optimize_transformations(
        &self,
        transformations: &[OptimizedTransformation],
    ) -> Result<Vec<OptimizedTransformation>, ExecutorError> {
        self.query_planner.optimize_transformations(transformations)
    }

    /// Calculate required input columns for a set of transformations
    pub fn calculate_required_columns(
        &self,
        transformations: &[OptimizedTransformation],
    ) -> Result<Vec<String>, ExecutorError> {
        self.column_analyzer
            .calculate_required_columns(transformations)
    }

    /// Calculate required input columns with schema awareness
    pub fn calculate_required_columns_with_schema(
        &self,
        transformations: &[OptimizedTransformation],
        input_columns: &[String],
    ) -> Result<Vec<String>, ExecutorError> {
        self.column_analyzer
            .calculate_required_columns_with_schema(transformations, input_columns)
    }

    /// Calculate output columns for a set of transformations
    pub fn calculate_output_columns(
        &self,
        transformations: &[OptimizedTransformation],
        input_columns: &[String],
    ) -> Result<Vec<String>, ExecutorError> {
        self.column_analyzer
            .calculate_output_columns(transformations, input_columns)
    }

    /// Apply an optimized transformation to a LazyFrame
    pub fn apply_optimized_transformation(
        &self,
        lazy_df: LazyFrame,
        opt_transform: &OptimizedTransformation,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError> {
        self.execution_engine
            .apply_optimized_transformation(lazy_df, opt_transform, ctx)
    }

    /// Handle export transformation
    pub fn handle_export(
        &self,
        df: &DataFrame,
        transformation: &Transformation,
    ) -> Result<(), ExecutorError> {
        self.export_operations.handle_export(df, transformation)
    }

    /// Execute in transformation order, collecting only at executor-managed boundaries.
    /// A materialized schema result remains materialized until another lazy operation
    /// requires a new plan, avoiding a redundant collection between schema steps.
    pub fn execute_node_plan(
        &self,
        plan: &LazyQueryPlan,
        input: crate::executor::materialization::NodeInput,
        ctx: &ExecutionContext,
    ) -> Result<crate::executor::materialization::NodeInput, ExecutorError> {
        use crate::executor::materialization::NodeInput;
        use crate::executor::transformations::schema_ops::{
            apply_schema_transform_plan, schema_transform_plan_for_transformation,
        };
        use seaglass_types::parsed::TransformationType;

        let mut current = input;
        if !plan.required_input_columns.is_empty() && !plan.output_columns.is_empty() {
            let columns = plan.required_input_columns.iter().map(|name| col(name));
            current = NodeInput::Lazy(current.to_lazy().select(columns.collect::<Vec<_>>()));
        }
        for operation in &plan.transformations {
            current = match operation {
                OptimizedTransformation::ExecutorManaged(transformation) => {
                    match &transformation.type_name {
                        TransformationType::Export => {
                            let df = current.materialize()?;
                            self.handle_export(df.as_ref(), transformation)?;
                            NodeInput::Materialized(df)
                        }
                        TransformationType::RenameColumn
                        | TransformationType::RemoveColumn
                        | TransformationType::ReorderColumns => {
                            let schema_plan =
                                schema_transform_plan_for_transformation(transformation)?;
                            let df = current.materialize()?;
                            NodeInput::Materialized(apply_schema_transform_plan(df, &schema_plan)?)
                        }
                        _ => {
                            return Err(ExecutorError::UnsupportedFeature(format!(
                                "executor-managed transformation '{}' has no in-order handler",
                                transformation.type_name
                            )));
                        }
                    }
                }
                _ => NodeInput::Lazy(self.apply_optimized_transformation(
                    current.to_lazy(),
                    operation,
                    ctx,
                )?),
            };
        }
        Ok(current)
    }
}

impl LazyPipelineExecutor for DefaultLazyExecutor {
    fn build_query_plan(&self, pipeline: &Pipeline) -> Result<Vec<LazyQueryPlan>, ExecutorError> {
        // Pre-allocate with known node count
        let mut plans = Vec::with_capacity(pipeline.pipeline.len());

        for node in &pipeline.pipeline {
            let plan = self.build_node_plan(node)?;
            plans.push(plan);
        }

        Ok(plans)
    }

    fn optimize_plan(&self, mut plan: LazyQueryPlan) -> Result<LazyQueryPlan, ExecutorError> {
        // Group transformations by type for optimization
        let optimized_transforms = self.optimize_transformations(&plan.transformations)?;
        plan.transformations = optimized_transforms;

        // Calculate required columns
        plan.required_input_columns = self.calculate_required_columns(&plan.transformations)?;

        // For safety, if no specific columns are requested, don't prune at all
        // This ensures transformations that create columns used by later transformations work
        // Empty required_input_columns means "select all"

        // Calculate output columns (all columns that will be in the final output)
        plan.output_columns =
            self.calculate_output_columns(&plan.transformations, &plan.required_input_columns)?;

        Ok(plan)
    }

    fn execute_plan(
        &self,
        plan: &LazyQueryPlan,
        input: LazyFrame,
        ctx: &ExecutionContext,
    ) -> Result<LazyFrame, ExecutorError> {
        self.execute_node_plan(
            plan,
            crate::executor::materialization::NodeInput::Lazy(input),
            ctx,
        )
        .map(|output| output.to_lazy())
    }
}
