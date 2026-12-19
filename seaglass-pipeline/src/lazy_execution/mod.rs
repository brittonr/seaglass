//! Lazy execution system for optimized DataFrame operations
//!
//! This module provides a modular approach to lazy evaluation, breaking down
//! the functionality into focused components:
//!
//! - `query_planner`: Builds per-node query plans
//! - `column_analyzer`: Computes the source columns a pipeline provably needs
//! - `execution_engine`: Executes transformations on LazyFrames
//! - `export_operations`: Handles data export to various formats
//!
//! Column pruning inside a node's fused plan is left to the Polars optimizer.

pub(crate) mod column_analyzer;
pub mod execution_engine;
pub mod export_operations;
pub mod query_planner;

// Re-export core types for easy access
pub use column_analyzer::{
    first_missing_input_column, missing_validation_columns, sql_type_warnings, InputStepProblem,
    MissingInputColumn, MissingRuleColumn, SqlTypeWarning,
};
pub use execution_engine::ExecutionEngine;
pub use export_operations::ExportOperations;
pub use query_planner::QueryPlanner;

use crate::executor::ExecutorError;
use crate::schema::{Node, Transformation};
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
    /// Deterministic names of external `io.source_endpoints` tables preloaded into `node_outputs`.
    pub(crate) named_source_keys: Arc<Vec<String>>,
    /// Timestamp captured at the execution boundary and used by SQL time functions.
    pub now_utc: DateTime<Utc>,
    pub(crate) export_effects: Option<Arc<crate::export_effects::ExportEffectLog>>,
    pub(crate) provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
    pub(crate) provider_receipts: Option<Arc<crate::host::first::ProviderReceiptLog>>,
    pub(crate) provider_stream_batch_rows: Option<usize>,
    pub(crate) chunk_index: usize,
    pub(crate) node_index: usize,
}

impl ExecutionContext {
    /// Build an execution context with an explicit timestamp.
    pub fn new_at(now_utc: DateTime<Utc>) -> Self {
        Self {
            node_outputs: Arc::new(HashMap::new()),
            named_source_keys: Arc::new(Vec::new()),
            now_utc,
            export_effects: None,
            provider_host: None,
            provider_receipts: None,
            provider_stream_batch_rows: None,
            chunk_index: 0,
            node_index: 0,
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
    /// Enabled transformations in stable ascending index order.
    pub transformations: Vec<OptimizedTransformation>,
}

/// One planned step of a node's lazy plan
#[derive(Debug, Clone)]
pub enum OptimizedTransformation {
    /// Column transformation applied with `with_columns`
    Single(Transformation),
    /// Executor-owned schema mutation or output side effect, at its original index.
    ExecutorManaged(Transformation),
    /// Row-level operation (filter, sort, deduplicate)
    RowOperation {
        operation_type: String,
        transformation: Transformation,
    },
}

/// Default implementation of lazy pipeline executor
pub struct DefaultLazyExecutor {
    /// Query planner for building plans
    query_planner: QueryPlanner,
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
    /// Create a new executor
    pub fn new() -> Self {
        Self {
            query_planner: QueryPlanner::new(),
            execution_engine: ExecutionEngine::new(),
            export_operations: ExportOperations::new(),
        }
    }

    /// Build a query plan for a single node
    pub fn build_node_plan(&self, node: &Node) -> Result<LazyQueryPlan, ExecutorError> {
        self.query_planner.build_node_plan(node)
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
    ) -> Result<seaglass_platform_core::download::payload::Exported<()>, ExecutorError> {
        self.export_operations.handle_export(df, transformation)
    }

    /// Execute in transformation order, collecting only at `Export` boundaries
    /// and after a trailing schema step.
    ///
    /// Schema steps (rename/remove/reorder) are validated against the schema at
    /// their position and stay deferred on lazy input, so they fuse with the
    /// surrounding plan; on materialized input they apply directly. A node that
    /// ends in a schema step still returns a materialized frame, because the
    /// orchestrator records materialized node outputs in receipts and caches.
    pub fn execute_node_plan(
        &self,
        plan: &LazyQueryPlan,
        input: crate::executor::materialization::NodeInput,
        ctx: &ExecutionContext,
    ) -> Result<crate::executor::materialization::NodeInput, ExecutorError> {
        use crate::executor::materialization::NodeInput;
        use crate::executor::transformations::schema_ops::{
            apply_schema_transform_plan, apply_schema_transform_plan_lazy,
            schema_transform_plan_for_transformation,
        };
        use seaglass_types::parsed::TransformationType;

        let mut current = input;
        for (transformation_index, operation) in plan.transformations.iter().enumerate() {
            let taken = current;
            let step = || -> Result<NodeInput, ExecutorError> {
                Ok(match operation {
                    OptimizedTransformation::ExecutorManaged(transformation) => {
                        match &transformation.type_name {
                            TransformationType::Export => {
                                let df = taken.materialize()?;
                                let format = ctx.export_effects.as_ref().and_then(|_| {
                                    transformation.params.as_ref().map(
                                    crate::executor::transformations::row_ops::resolve_export_format
                                )
                                });
                                let published = self.handle_export(df.as_ref(), transformation)?;
                                if let (Some(effects), Some(format)) = (&ctx.export_effects, format)
                                {
                                    effects.record(
                                        crate::executor::audit_receipt::ExportEffectReceipt {
                                            chunk_index: ctx.chunk_index,
                                            node_index: ctx.node_index,
                                            node_id: plan.node_id.clone(),
                                            transformation_index,
                                            format,
                                            csv_formula_policy: published.csv_formula_policy,
                                        },
                                    );
                                }
                                NodeInput::Materialized(df)
                            }
                            TransformationType::RenameColumn
                            | TransformationType::RemoveColumn
                            | TransformationType::ReorderColumns => {
                                let schema_plan =
                                    schema_transform_plan_for_transformation(transformation)?;
                                match taken {
                                    NodeInput::Materialized(df) => NodeInput::Materialized(
                                        apply_schema_transform_plan(df, &schema_plan)?,
                                    ),
                                    NodeInput::Lazy(lazy_df) => NodeInput::Lazy(
                                        apply_schema_transform_plan_lazy(lazy_df, &schema_plan)?,
                                    ),
                                }
                            }
                            TransformationType::Custom(name)
                                if name
                                    == seaglass_kernel::pipeline::PROVIDER_TRANSFORM_TYPE_NAME =>
                            {
                                let params = transformation.params.as_ref().ok_or_else(|| {
                                    ExecutorError::Configuration(
                                    "ProviderTransform requires params with provider and endpoint"
                                        .to_string(),
                                )
                                })?;
                                let spec = seaglass_kernel::pipeline::ProviderTransformSpec::from_param_pairs(
                                params.iter().map(|(k, v)| (k.as_str(), v.as_str())),
                            )
                            .map_err(|reason| ExecutorError::Configuration(reason.to_string()))?;
                                let host = ctx.provider_host.as_ref().ok_or_else(|| {
                                    ExecutorError::Configuration(
                                        "ProviderTransform requires an authorized host".to_string(),
                                    )
                                })?;
                                let df = taken.materialize()?;
                                match crate::provider_execution::apply_transform_detailed_with_batch(
                                    spec.as_endpoint(),
                                    host,
                                    df.as_ref(),
                                    &plan.node_id,
                                    ctx.provider_stream_batch_rows,
                                ) {
                                    Ok((output_df, receipt)) => {
                                        if let Some(log) = &ctx.provider_receipts {
                                            log.record(
                                                crate::host::first::ReceiptStep {
                                                    chunk_index: ctx.chunk_index,
                                                    node_index: ctx.node_index,
                                                    transformation_index,
                                                },
                                                receipt,
                                            );
                                        }
                                        NodeInput::Materialized(output_df.into())
                                    }
                                    Err(failure) => {
                                        if let (Some(log), Some(receipt)) =
                                            (&ctx.provider_receipts, failure.receipt)
                                        {
                                            log.record(
                                                crate::host::first::ReceiptStep {
                                                    chunk_index: ctx.chunk_index,
                                                    node_index: ctx.node_index,
                                                    transformation_index,
                                                },
                                                *receipt,
                                            );
                                        }
                                        return Err(failure.error);
                                    }
                                }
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
                        taken.to_lazy(),
                        operation,
                        ctx,
                    )?),
                })
            };
            current = step()
                .map_err(|error| with_step_context(error, &plan.node_id, transformation_index))?;
        }
        if plan.transformations.last().is_some_and(is_schema_step) {
            current = NodeInput::Materialized(current.materialize()?);
        }
        Ok(current)
    }
}

/// Say where a transformation failure surfaced. A lazy plan can raise an
/// upstream node's error at a later node's collect, so this names the node that
/// was running, not necessarily the one at fault.
fn with_step_context(
    error: ExecutorError,
    node_id: &str,
    transformation_index: usize,
) -> ExecutorError {
    match error {
        ExecutorError::TransformationFailed(message) => {
            ExecutorError::TransformationFailed(format!(
                "while running node '{}', transformation {}: {message}",
                node_id.escape_debug(),
                transformation_index.saturating_add(1)
            ))
        }
        other => other,
    }
}

/// Executor-managed rename/remove/reorder step.
fn is_schema_step(operation: &OptimizedTransformation) -> bool {
    use seaglass_types::parsed::TransformationType;

    matches!(
        operation,
        OptimizedTransformation::ExecutorManaged(transformation)
            if matches!(
                transformation.type_name,
                TransformationType::RenameColumn
                    | TransformationType::RemoveColumn
                    | TransformationType::ReorderColumns
            )
    )
}
