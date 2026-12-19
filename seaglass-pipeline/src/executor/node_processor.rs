//! Unified per-node processing logic.
//!
//! `NodeProcessor` is the single implementation of validate → transform →
//! join → split for every execution mode. It does not mutate the `Node`
//! struct — the caller (orchestrator) stores results on the node and in
//! the output map.
//!
//! Functional core: no file I/O, no logging, no timing. Callers instrument.

use chrono::{DateTime, Utc};
use polars::prelude::{DataFrame, IntoLazy, LazyFrame, NamedFrom, Series};
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_types::pipeline::validation_report::ValidationReport;
use std::sync::Arc;

use super::materialization::{NodeInput, NodeOutput};
use super::validation::{
    apply_node_validation_with_policy_and_masks, rejected_mask, rejected_rows_frame,
    NodeValidationContext, ValidationExecutionPolicy,
};
use crate::executor::ExecutorError;
use crate::schema::Node;

/// Shared context passed to `NodeProcessor::process()`.
///
/// Read-only — `NodeProcessor` never writes to `node_outputs`.
/// The `node_outputs` map is used by `SqlQuery` to register cross-node
/// tables for multi-table SQL queries.
pub struct ProcessingContext {
    pub node_outputs: Arc<std::collections::HashMap<String, SharedDataFrame>>,
    pub(crate) named_source_keys: Arc<Vec<String>>,
    pub now_utc: DateTime<Utc>,
    pub validation_policy: ValidationExecutionPolicy,
    pub(crate) export_effects: Option<Arc<crate::export_effects::ExportEffectLog>>,
    pub(crate) provider_host: Option<seaglass_registry_model::ProviderHostCapability>,
    pub(crate) provider_receipts: Option<Arc<crate::host::first::ProviderReceiptLog>>,
    pub(crate) provider_stream_batch_rows: Option<usize>,
    pub(crate) chunk_index: usize,
    pub(crate) node_index: usize,
}

impl Default for ProcessingContext {
    fn default() -> Self {
        Self {
            node_outputs: Arc::new(std::collections::HashMap::new()),
            named_source_keys: Arc::new(Vec::new()),
            now_utc: DateTime::<Utc>::from(std::time::UNIX_EPOCH),
            validation_policy: ValidationExecutionPolicy::default(),
            export_effects: None,
            provider_host: None,
            provider_receipts: None,
            provider_stream_batch_rows: None,
            chunk_index: 0,
            node_index: 0,
        }
    }
}

/// Convert a `ProcessingContext` into the legacy `ExecutionContext` for
/// downstream code that still uses the old type.
impl From<&ProcessingContext> for crate::lazy_execution::ExecutionContext {
    fn from(ctx: &ProcessingContext) -> Self {
        Self {
            node_outputs: Arc::clone(&ctx.node_outputs),
            named_source_keys: Arc::clone(&ctx.named_source_keys),
            now_utc: ctx.now_utc,
            export_effects: ctx.export_effects.clone(),
            provider_host: ctx.provider_host.clone(),
            provider_receipts: ctx.provider_receipts.clone(),
            provider_stream_batch_rows: ctx.provider_stream_batch_rows,
            chunk_index: ctx.chunk_index,
            node_index: ctx.node_index,
        }
    }
}

/// Convert the legacy lazy execution context into the processor context without
/// reopening an ambient timestamp boundary.
impl From<&crate::lazy_execution::ExecutionContext> for ProcessingContext {
    fn from(ctx: &crate::lazy_execution::ExecutionContext) -> Self {
        Self {
            node_outputs: Arc::clone(&ctx.node_outputs),
            named_source_keys: Arc::clone(&ctx.named_source_keys),
            now_utc: ctx.now_utc,
            validation_policy: ValidationExecutionPolicy::default(),
            export_effects: ctx.export_effects.clone(),
            provider_host: ctx.provider_host.clone(),
            provider_receipts: ctx.provider_receipts.clone(),
            provider_stream_batch_rows: ctx.provider_stream_batch_rows,
            chunk_index: ctx.chunk_index,
            node_index: ctx.node_index,
        }
    }
}

/// Stateless processor for a single pipeline node.
pub struct NodeProcessor;

impl NodeProcessor {
    /// Process a node: validate → join or transform → split.
    ///
    /// Does NOT mutate `node`. Returns a `NodeOutput` that the caller
    /// stores on the node and in the output map.
    ///
    /// `primary_input` — the node's main input data.
    /// `join_input` — optional right-side data for Join nodes.
    /// `ctx` — read-only context for SqlQuery cross-node references.
    pub fn process(
        node: &Node,
        primary_input: NodeInput,
        join_input: Option<NodeInput>,
        ctx: &ProcessingContext,
    ) -> Result<NodeOutput, ExecutorError> {
        super::validate_join_transformation_mix(node)?;

        // 1. Validation — requires materialized data
        let (validated_input, report, rejected) =
            run_validation(node, primary_input, ctx.validation_policy)?;

        // 2. Join — requires materialized left and right
        if node.has_enabled_join() {
            let result = run_join(node, validated_input, join_input)
                .map_err(|error| with_phase_context(error, node, "join"))?;
            return Ok(NodeOutput {
                primary: result,
                unmatched: None,
                validation_report: report,
                rejected_rows: rejected,
            });
        }

        // 3. Transformations
        let transformed = run_transforms(node, validated_input, ctx)?;

        // 4. ConditionalSplit — requires materialized output
        let (primary, unmatched) = run_split(node, transformed)
            .map_err(|error| with_phase_context(error, node, "ConditionalSplit"))?;

        Ok(NodeOutput {
            primary,
            unmatched,
            validation_report: report,
            rejected_rows: rejected,
        })
    }
}

/// Name the node and phase of a join or split failure, as step failures do.
fn with_phase_context(error: ExecutorError, node: &Node, phase: &str) -> ExecutorError {
    let context = |message: String| {
        format!(
            "while running node '{}' {phase}: {message}",
            node.id.as_str().escape_debug()
        )
    };
    match error {
        ExecutorError::TransformationFailed(message) => {
            ExecutorError::TransformationFailed(context(message))
        }
        ExecutorError::PipelineExecution(message) => {
            ExecutorError::PipelineExecution(context(message))
        }
        other => other,
    }
}

// ---------------------------------------------------------------------------
// Internal helpers — each handles one phase
// ---------------------------------------------------------------------------

/// Run validation rules. Materializes input when rules exist.
/// Returns the (possibly same) input and the validation report.
fn run_validation(
    node: &Node,
    input: NodeInput,
    policy: ValidationExecutionPolicy,
) -> Result<(NodeInput, ValidationReport, Option<DataFrame>), ExecutorError> {
    if node.validations.is_empty() || !policy.enabled {
        return Ok((input, ValidationReport::new(), None));
    }

    // Validation needs rows — force materialization
    let df = input.materialize()?;
    let mut masks = Vec::new();
    let (_validated_df, report) = apply_node_validation_with_policy_and_masks(
        &df,
        &node.validations,
        NodeValidationContext {
            node_id: &node.id,
            node_name: &node.name,
        },
        policy,
        &mut masks,
    )?;
    let rejected = if policy.collect_rejects {
        rejected_rows_frame(&df, &node.id, &masks)?
    } else {
        None
    };

    // `split` removes failing rows from this node's output before downstream work.
    let kept = if policy.split_on_failure {
        match rejected_mask(&masks, df.height())? {
            Some(mask) => {
                let kept: Vec<bool> = mask
                    .iter()
                    .map(|rejected| !matches!(rejected, Some(true)))
                    .collect();
                let kept_series = Series::new("_seaglass_kept".into(), &kept);
                let kept_mask = kept_series
                    .bool()
                    .map_err(|error| {
                        ExecutorError::ValidationFailed(format!(
                            "failed to build kept-row mask for node '{}': {error}",
                            node.id
                        ))
                    })?
                    .clone();
                df.as_ref().clone().filter(&kept_mask).map_err(|error| {
                    ExecutorError::ValidationFailed(format!(
                        "failed to remove rejected rows from node '{}': {error}",
                        node.id
                    ))
                })?
            }
            None => df.as_ref().clone(),
        }
    } else {
        df.as_ref().clone()
    };
    let lazy = kept.lazy();
    Ok((NodeInput::Lazy(lazy), report, rejected))
}

/// Plan a Join transformation. Keys and columns are validated now; the joined
/// rows are produced when the output is collected.
pub(crate) fn run_join(
    node: &Node,
    left_input: NodeInput,
    join_input: Option<NodeInput>,
) -> Result<NodeInput, ExecutorError> {
    use seaglass_transform_polars::implementations::data_ops::join::{
        execute_join, extract_join_params, JoinExecution, JoinKind,
    };

    let right_input = join_input.ok_or_else(|| {
        ExecutorError::PipelineExecution(format!(
            "Node '{}' has a Join transformation but no join_source",
            node.name
        ))
    })?;

    let join_transform = node
        .transformations
        .iter()
        .find(|t| t.enabled && t.type_name == seaglass_types::parsed::TransformationType::Join)
        .ok_or_else(|| {
            ExecutorError::InvalidState(format!(
                "Node '{}' entered join execution without an enabled Join transformation",
                node.id
            ))
        })?;

    let params = join_transform.params.as_ref().ok_or_else(|| {
        ExecutorError::PipelineExecution(format!(
            "Node '{}' has a Join transformation but no Join parameters",
            node.name
        ))
    })?;
    let (join_kind, left_on, right_on, suffix) = extract_join_params(params)
        .map_err(|e| ExecutorError::PipelineExecution(format!("Join parameter error: {e}")))?;

    let (left, right) = if join_kind == JoinKind::Cross {
        cross_join_sides(left_input, right_input)?
    } else {
        (join_side(left_input)?, join_side(right_input)?)
    };

    let joined = execute_join(JoinExecution {
        left,
        right,
        join_kind,
        left_on: &left_on,
        right_on: &right_on,
        suffix: &suffix,
    })
    .map_err(|e| ExecutorError::PipelineExecution(format!("Join failed: {e}")))?;

    Ok(NodeInput::Lazy(joined))
}

/// Lazy view of one keyed-join input.
///
/// A lazy input resolves its schema here so a broken upstream plan fails with
/// the same error `NodeInput::materialize` reports for it.
fn join_side(input: NodeInput) -> Result<LazyFrame, ExecutorError> {
    match input {
        NodeInput::Materialized(df) => Ok(df.as_ref().clone().lazy()),
        NodeInput::Lazy(mut lazy) => {
            lazy.collect_schema().map_err(|e| {
                ExecutorError::TransformationFailed(format!("Failed to collect lazy frame: {e}"))
            })?;
            Ok(lazy)
        }
    }
}

/// Cross joins materialize both inputs so the projected row count is known
/// before the cartesian product is planned.
fn cross_join_sides(
    left_input: NodeInput,
    right_input: NodeInput,
) -> Result<(LazyFrame, LazyFrame), ExecutorError> {
    use seaglass_transform_polars::implementations::data_ops::join::warn_if_large_cross_join;

    let left_df = left_input.materialize()?;
    let right_df = right_input.materialize()?;
    warn_if_large_cross_join(left_df.height(), right_df.height());
    Ok((
        left_df.as_ref().clone().lazy(),
        right_df.as_ref().clone().lazy(),
    ))
}

/// Apply the node's transformation pipeline via lazy evaluation.
fn run_transforms(
    node: &Node,
    input: NodeInput,
    ctx: &ProcessingContext,
) -> Result<NodeInput, ExecutorError> {
    let enabled_count = node.transformations.iter().filter(|t| t.enabled).count();
    if enabled_count == 0 {
        return Ok(input);
    }

    crate::transformation_bridge::try_init_transformations()?;

    let executor = crate::lazy_execution::DefaultLazyExecutor::new();
    let plan = executor.build_node_plan(node)?;
    let exec_ctx: crate::lazy_execution::ExecutionContext = ctx.into();
    executor.execute_node_plan(&plan, input, &exec_ctx)
}

/// Executor-managed: ConditionalSplit bypasses the transformation registry.
///
/// Partitions the node's output into matched/unmatched DataFrames based on a
/// WHERE clause condition. This cannot be a registry transform because it
/// produces two outputs from a single input.
/// Both outputs preserve the relative input row order of their retained rows.
fn run_split(
    node: &Node,
    output: NodeInput,
) -> Result<(NodeInput, Option<NodeInput>), ExecutorError> {
    debug_assert_ne!(
        node.name.trim().len(),
        0,
        "split node name must not be empty"
    );

    use seaglass_types::parsed::TransformationType;

    let split_transform = node
        .transformations
        .iter()
        .filter(|t| t.enabled && t.type_name == TransformationType::ConditionalSplit)
        .min_by_key(|t| t.index);

    let transform = match split_transform {
        Some(t) => t,
        None => return Ok((output, None)),
    };

    let params = transform.params.as_ref().ok_or_else(|| {
        ExecutorError::TransformationFailed("ConditionalSplit requires parameters".to_string())
    })?;

    // `condition` is the canonical parameter (`T.conditional_split` writes `where_clause`);
    // node validation checks the same one, so a pipeline with both must not run on the other.
    let condition = params
        .get("condition")
        .filter(|text| !text.trim().is_empty());
    let alias = params
        .get("where_clause")
        .filter(|text| !text.trim().is_empty());
    if condition.is_some() && alias.is_some() {
        return Err(ExecutorError::TransformationFailed(
            "ConditionalSplit parameter 'where_clause': cannot be combined with 'condition'; set only one of them"
                .to_string(),
        ));
    }
    let where_clause = condition.or(alias).ok_or_else(|| {
        ExecutorError::TransformationFailed(
            "ConditionalSplit requires a condition parameter (params.condition, or params.where_clause from T.conditional_split)".to_string(),
        )
    })?;

    // Materialize to run the split filter
    let df = output.materialize()?;

    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let condition_expr = adapter.parse_where_clause(where_clause).map_err(|e| {
        ExecutorError::TransformationFailed(format!("ConditionalSplit condition parse error: {e}"))
    })?;

    let (matched, unmatched) =
        seaglass_transform_polars::data_registry::conditional_split::apply_conditional_split(
            df.as_ref(),
            condition_expr,
        )
        .map_err(|e| {
            ExecutorError::TransformationFailed(format!("ConditionalSplit execution failed: {e}"))
        })?;

    Ok((
        NodeInput::Materialized(matched.into_shared()),
        Some(NodeInput::Materialized(unmatched.into_shared())),
    ))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use polars::prelude::*;
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
    use std::collections::HashMap;

    fn sample_df() -> SharedDataFrame {
        let name = Series::new("name".into(), &["alice", "bob", "carol"]);
        let age = Series::new("age".into(), &[30i64, 25, 40]);
        DataFrame::new(3, vec![Column::from(name), Column::from(age)])
            .unwrap()
            .into_shared()
    }

    fn empty_ctx() -> ProcessingContext {
        ProcessingContext::default()
    }

    // -- zero transforms, no validation, no split ----------------------------

    #[test]
    fn passthrough_node_returns_input() {
        let node = Node::new(("n1").try_into().expect("valid fixture ID"), "NoOp");
        let input = NodeInput::Materialized(sample_df());
        let result = NodeProcessor::process(&node, input, None, &empty_ctx()).unwrap();
        let df = result.primary.materialize().unwrap();
        assert_eq!(df.height(), 3);
        assert!(result.unmatched.is_none());
        assert_eq!(result.validation_report.errors.len(), 0);
    }

    // -- transforms ----------------------------------------------------------

    #[test]
    fn node_with_transform_applies_it() {
        seaglass_transformations::init::init_builtin_transformations();
        let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "Upper");
        node.transformations
            .push(seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::UpperCase,
                column: "name".to_string(),
                enabled: true,
                ..Default::default()
            });
        assert_eq!(node.transformations.len(), 1);

        let input = NodeInput::Materialized(sample_df());
        let result = NodeProcessor::process(&node, input, None, &empty_ctx()).unwrap();
        let df = result.primary.materialize().unwrap();
        let names: Vec<&str> = df
            .column("name")
            .unwrap()
            .str()
            .unwrap()
            .iter()
            .flatten()
            .collect();
        assert_eq!(names, vec!["ALICE", "BOB", "CAROL"]);
    }

    // -- disabled transforms skipped -----------------------------------------

    fn transform(
        name: &str,
        column: &str,
        params: &[(&str, &str)],
    ) -> seaglass_types::pipeline::transformation::Transformation {
        let mut transformation =
            seaglass_types::pipeline::transformation::Transformation::new(name, column, "test");
        transformation.params = Some(
            params
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect(),
        );
        transformation
    }

    #[test]
    fn managed_schema_steps_preserve_order_between_lazy_transforms_and_split() {
        let mut node = Node::new(("n-schema").try_into().expect("valid fixture ID"), "Schema");
        node.transformations = vec![
            transform("UpperCase", "name", &[]),
            transform("RenameColumn", "name", &[("new_name", "person")]),
            transform(
                "ReorderColumns",
                "person",
                &[("column_order", r#"["age"]"#)],
            ),
            transform("RemoveColumn", "age", &[("columns", r#"["age"]"#)]),
            transform(
                "ConditionalSplit",
                "*",
                &[("where_clause", "person = 'ALICE'")],
            ),
        ];
        let result = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .unwrap();
        let matched = result.primary.materialize().unwrap();
        let unmatched = result.unmatched.unwrap().materialize().unwrap();
        assert_eq!(
            matched
                .get_column_names()
                .iter()
                .map(|col| col.as_str())
                .collect::<Vec<_>>(),
            ["person"]
        );
        assert_eq!(matched.height(), 1);
        assert_eq!(unmatched.height(), 2);
        assert_eq!(
            matched.column("person").unwrap().str().unwrap().get(0),
            Some("ALICE")
        );
    }

    #[test]
    fn schema_errors_surface_at_their_position() {
        let mut node = Node::new(
            ("n-error").try_into().expect("valid fixture ID"),
            "Schema error",
        );
        node.transformations = vec![
            transform("RenameColumn", "missing", &[("new_name", "person")]),
            transform("RemoveColumn", "age", &[("columns", r#"["age"]"#)]),
        ];
        let error = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .expect_err("missing rename source must fail");
        assert!(error
            .to_string()
            .contains("Column 'missing' does not exist"));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn export_writes_at_its_index_then_preserves_later_output_and_overwrite_policy() {
        let directory = tempfile::Builder::new()
            .prefix(".runtime-export-")
            .tempdir_in(".")
            .unwrap();
        let export_path = directory.path().join("before.csv");
        let relative_dir = directory.path().file_name().unwrap().to_string_lossy();
        let output_path = format!("{relative_dir}/before.csv");
        let after_path = directory.path().join("after.json");
        let after_output_path = format!("{relative_dir}/after.json");
        let mut node = Node::new(("n-export").try_into().expect("valid fixture ID"), "Export");
        node.transformations = vec![
            transform("UpperCase", "name", &[]),
            transform(
                "Export",
                "",
                &[
                    ("output_path", output_path.as_str()),
                    ("format", "csv"),
                    ("csv_delimiter", "semicolon"),
                ],
            ),
            transform("RenameColumn", "name", &[("new_name", "person")]),
            transform(
                "Export",
                "",
                &[
                    ("output_path", after_output_path.as_str()),
                    ("format", "json"),
                    ("overwrite", "true"),
                ],
            ),
            transform("RemoveColumn", "age", &[("columns", r#"["age"]"#)]),
        ];
        let output = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .unwrap()
        .primary
        .materialize()
        .unwrap();
        assert_eq!(
            output
                .get_column_names()
                .iter()
                .map(|col| col.as_str())
                .collect::<Vec<_>>(),
            ["person"]
        );
        let written = std::fs::read_to_string(&export_path).unwrap();
        assert!(written.starts_with("name;age\n"), "{written}");
        assert!(written.contains("ALICE;30"), "{written}");
        let later_export: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&after_path).unwrap()).unwrap();
        assert_eq!(later_export[0]["person"], "ALICE");
        assert_eq!(later_export[0]["age"], 30);
        assert!(later_export[0].get("name").is_none());
        let error = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .expect_err("existing export must require overwrite");
        assert!(error.to_string().contains("overwrite"), "{error}");
        node.transformations[1]
            .params
            .as_mut()
            .unwrap()
            .insert("overwrite".into(), "true".into());
        NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .unwrap();
        assert_eq!(std::fs::read_to_string(export_path).unwrap(), written);
    }

    #[test]
    fn export_rejects_absolute_sink_authority_before_later_schema_steps() {
        let mut node = Node::new(
            ("n-path").try_into().expect("valid fixture ID"),
            "Rejected sink",
        );
        node.transformations = vec![
            transform(
                "Export",
                "",
                &[
                    ("output_path", "/tmp/secret-runtime-export.csv"),
                    ("format", "csv"),
                    ("csv_delimiter", "comma"),
                ],
            ),
            transform("RenameColumn", "missing", &[("new_name", "later")]),
        ];
        let error = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .expect_err("absolute output path must fail");
        assert!(error.to_string().contains("output_path authority"));
        assert!(!error.to_string().contains("secret-runtime-export"));
    }
    #[test]
    fn disabled_transform_skipped() {
        let mut node = Node::new(("n1").try_into().expect("valid fixture ID"), "Disabled");
        node.transformations
            .push(seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::UpperCase,
                column: "name".to_string(),
                enabled: false,
                ..Default::default()
            });

        let input = NodeInput::Materialized(sample_df());
        let result = NodeProcessor::process(&node, input, None, &empty_ctx()).unwrap();
        let df = result.primary.materialize().unwrap();
        // name column should still be lowercase
        let first = df.column("name").unwrap().get(0).unwrap();
        assert_eq!(format!("{first}"), "\"alice\"");
    }

    // -- lazy input ----------------------------------------------------------

    #[test]
    fn accepts_lazy_input() {
        let node = Node::new(("n1").try_into().expect("valid fixture ID"), "Lazy");
        let lazy = sample_df().as_ref().clone().lazy();
        let input = NodeInput::Lazy(lazy);
        let result = NodeProcessor::process(&node, input, None, &empty_ctx()).unwrap();
        let df = result.primary.materialize().unwrap();
        assert_eq!(df.height(), 3);
    }

    // -- join ----------------------------------------------------------------

    #[test]
    fn join_node_produces_joined_output() {
        seaglass_transformations::init::init_builtin_transformations();

        let left = {
            let id = Series::new("id".into(), &[1i64, 2, 3]);
            let name = Series::new("name".into(), &["a", "b", "c"]);
            DataFrame::new(3, vec![Column::from(id), Column::from(name)])
                .unwrap()
                .into_shared()
        };
        let right = {
            let id = Series::new("id".into(), &[2i64, 3, 4]);
            let score = Series::new("score".into(), &[80i64, 90, 70]);
            DataFrame::new(3, vec![Column::from(id), Column::from(score)])
                .unwrap()
                .into_shared()
        };

        let mut node = Node::new(("j1").try_into().expect("valid fixture ID"), "JoinNode");
        let mut params = HashMap::new();
        params.insert("join_type".to_string(), "inner".to_string());
        params.insert("left_on".to_string(), r#"["id"]"#.to_string());
        params.insert("right_on".to_string(), r#"["id"]"#.to_string());
        node.transformations
            .push(seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::Join,
                column: String::new(),
                enabled: true,
                params: Some(params),
                ..Default::default()
            });

        let result = NodeProcessor::process(
            &node,
            NodeInput::Materialized(left),
            Some(NodeInput::Materialized(right)),
            &empty_ctx(),
        )
        .unwrap();
        let df = result.primary.materialize().unwrap();
        // Inner join on id: rows 2 and 3
        assert_eq!(df.height(), 2);
        assert!(df.column("score").is_ok());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn direct_processor_rejects_join_export_before_writing_in_either_order() {
        let directory = tempfile::Builder::new()
            .prefix(".join-export-")
            .tempdir_in(".")
            .unwrap();
        let artifact = directory.path().join("joined.csv");
        let relative_dir = directory.path().file_name().unwrap().to_string_lossy();
        let output_path = format!("{relative_dir}/joined.csv");
        let join = transform("Join", "", &[]);
        let export = transform(
            "Export",
            "",
            &[
                ("output_path", &output_path),
                ("format", "csv"),
                ("csv_delimiter", "comma"),
            ],
        );
        let mut node = Node::new(
            ("joined-export").try_into().expect("valid fixture ID"),
            "Joined export",
        );
        for steps in [
            [join.clone(), export.clone()],
            [export.clone(), join.clone()],
        ] {
            node.transformations = steps.into();
            let error = NodeProcessor::process(
                &node,
                NodeInput::Materialized(sample_df()),
                Some(NodeInput::Materialized(sample_df())),
                &empty_ctx(),
            )
            .expect_err("enabled Join must not silently skip Export");
            assert!(matches!(error, ExecutorError::PipelineExecution(_)));
            assert!(error
                .to_string()
                .contains("Join must be the only transformation"));
            assert!(!artifact.exists(), "rejected node must not export");
        }

        node.transformations = vec![join, export];
        node.transformations[1].enabled = false;
        let error = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .expect_err("enabled Join still requires its join input");
        assert!(error.to_string().contains("no join_source"));

        node.transformations[0].enabled = false;
        node.transformations[1].enabled = true;
        NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .expect("disabled Join must allow the Export");
        assert!(artifact.exists(), "Export must run without an enabled Join");
    }

    #[test]
    fn join_without_join_input_errors() {
        let mut node = Node::new(("j1").try_into().expect("valid fixture ID"), "JoinNode");
        node.transformations
            .push(seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::Join,
                column: String::new(),
                enabled: true,
                params: Some(HashMap::new()),
                ..Default::default()
            });

        let result = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        );
        assert!(result.is_err());
        let msg = result.unwrap_err().to_string();
        assert!(msg.contains("no join_source"), "got: {msg}");
    }

    #[test]
    fn join_invariant_drift_returns_invalid_state() {
        let node = Node::new(("j1").try_into().expect("valid fixture ID"), "JoinNode");
        let error = run_join(
            &node,
            NodeInput::Materialized(sample_df()),
            Some(NodeInput::Materialized(sample_df())),
        )
        .expect_err("missing Join transform should fail closed");

        assert!(matches!(error, ExecutorError::InvalidState(_)));
        assert!(error
            .to_string()
            .contains("without an enabled Join transformation"));
    }

    #[test]
    fn join_without_params_errors_before_defaulting() {
        let mut node = Node::new(("j1").try_into().expect("valid fixture ID"), "JoinNode");
        node.transformations
            .push(seaglass_types::pipeline::transformation::Transformation {
                type_name: seaglass_types::parsed::TransformationType::Join,
                column: String::new(),
                enabled: true,
                params: None,
                ..Default::default()
            });

        let error = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            Some(NodeInput::Materialized(sample_df())),
            &empty_ctx(),
        )
        .expect_err("missing Join params should fail closed");

        assert!(matches!(error, ExecutorError::PipelineExecution(_)));
        assert!(error
            .to_string()
            .contains("Join transformation but no Join parameters"));
        assert!(
            error.to_string().contains("while running node 'j1' join:"),
            "join failures name their node: {error}"
        );
    }

    // -- validation ----------------------------------------------------------

    #[test]
    fn validation_report_populated() {
        let mut node = Node::new(("v1").try_into().expect("valid fixture ID"), "Validated");
        node.validations.push(seaglass_types::pipeline::Validation {
            name: "age_check".to_string(),
            description: None,
            expression: Some("age > 50".to_string()),
            column: Some("age".to_string()),
            severity: Some("error".to_string()),
            active: true,
            where_clause: None,
            enabled: true,
            error_message: "age must be > 50".to_string(),
            mode: seaglass_types::validation::ValidationMode::Fail,
            index: 0,
            color: None,
            tags: Vec::new(),
        });

        let input = NodeInput::Materialized(sample_df());
        let result = NodeProcessor::process(&node, input, None, &empty_ctx()).unwrap();
        // All rows fail (30, 25, 40 are all <= 50)
        assert_eq!(result.validation_report.errors.len(), 3);
        // Output still has all rows (validation doesn't filter)
        let df = result.primary.materialize().unwrap();
        assert_eq!(df.height(), 3);
    }

    #[test]
    fn enabled_validation_without_expression_errors_before_skip() {
        let mut node = Node::new(("v1").try_into().expect("valid fixture ID"), "Validated");
        node.validations.push(seaglass_types::pipeline::Validation {
            name: "missing_expr".to_string(),
            description: None,
            expression: None,
            column: Some("age".to_string()),
            severity: Some("error".to_string()),
            active: true,
            where_clause: None,
            enabled: true,
            error_message: "age must be valid".to_string(),
            mode: Default::default(),
            index: 0,
            color: None,
            tags: Vec::new(),
        });

        let error = NodeProcessor::process(
            &node,
            NodeInput::Materialized(sample_df()),
            None,
            &empty_ctx(),
        )
        .expect_err("enabled validation without expression should fail closed");

        assert!(matches!(error, ExecutorError::ValidationFailed(_)));
        assert!(error
            .to_string()
            .contains("enabled but missing an expression"));
    }
}
