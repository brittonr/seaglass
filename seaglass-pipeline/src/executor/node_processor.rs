//! Unified per-node processing logic.
//!
//! `NodeProcessor` is the single implementation of validate → transform →
//! join → split for every execution mode. It does not mutate the `Node`
//! struct — the caller (orchestrator) stores results on the node and in
//! the output map.
//!
//! Functional core: no file I/O, no logging, no timing. Callers instrument.

use chrono::{DateTime, Utc};
use polars::prelude::IntoLazy;
use seaglass_dataframe_model::shared_df::{IntoSharedDataFrame, SharedDataFrame};
use seaglass_types::pipeline::validation_report::ValidationReport;
use std::sync::Arc;

use super::materialization::{NodeInput, NodeOutput};
use super::validation::{
    apply_node_validation_with_policy, NodeValidationContext, ValidationExecutionPolicy,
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
    pub now_utc: DateTime<Utc>,
    pub validation_policy: ValidationExecutionPolicy,
}

impl Default for ProcessingContext {
    fn default() -> Self {
        Self {
            node_outputs: Arc::new(std::collections::HashMap::new()),
            now_utc: DateTime::<Utc>::from(std::time::UNIX_EPOCH),
            validation_policy: ValidationExecutionPolicy::default(),
        }
    }
}

/// Convert a `ProcessingContext` into the legacy `ExecutionContext` for
/// downstream code that still uses the old type.
impl From<&ProcessingContext> for crate::lazy_execution::ExecutionContext {
    fn from(ctx: &ProcessingContext) -> Self {
        Self {
            node_outputs: Arc::clone(&ctx.node_outputs),
            now_utc: ctx.now_utc,
        }
    }
}

/// Convert the legacy lazy execution context into the processor context without
/// reopening an ambient timestamp boundary.
impl From<&crate::lazy_execution::ExecutionContext> for ProcessingContext {
    fn from(ctx: &crate::lazy_execution::ExecutionContext) -> Self {
        Self {
            node_outputs: Arc::clone(&ctx.node_outputs),
            now_utc: ctx.now_utc,
            validation_policy: ValidationExecutionPolicy::default(),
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
        // 1. Validation — requires materialized data
        let (validated_input, report) = run_validation(node, primary_input, ctx.validation_policy)?;

        // 2. Join — requires materialized left and right
        if has_join(node) {
            let result = run_join(node, validated_input, join_input)?;
            return Ok(NodeOutput {
                primary: result,
                unmatched: None,
                validation_report: report,
            });
        }

        // 3. Transformations
        let transformed = run_transforms(node, validated_input, ctx)?;

        // 4. ConditionalSplit — requires materialized output
        let (primary, unmatched) = run_split(node, transformed)?;

        Ok(NodeOutput {
            primary,
            unmatched,
            validation_report: report,
        })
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
) -> Result<(NodeInput, ValidationReport), ExecutorError> {
    if node.validations.is_empty() || !policy.enabled {
        return Ok((input, ValidationReport::new()));
    }

    // Validation needs rows — force materialization
    let df = input.materialize()?;
    let (_validated_df, report) = apply_node_validation_with_policy(
        &df,
        &node.validations,
        NodeValidationContext {
            node_id: &node.id,
            node_name: &node.name,
        },
        policy,
    )?;

    // Re-wrap as lazy so downstream transforms stay deferred
    let lazy = df.as_ref().clone().lazy();
    Ok((NodeInput::Lazy(lazy), report))
}

/// Check whether this node has an enabled Join transformation.
fn has_join(node: &Node) -> bool {
    node.transformations
        .iter()
        .any(|t| t.enabled && t.type_name == seaglass_types::parsed::TransformationType::Join)
}

/// Execute a Join transformation. Materializes both inputs.
fn run_join(
    node: &Node,
    left_input: NodeInput,
    join_input: Option<NodeInput>,
) -> Result<NodeInput, ExecutorError> {
    debug_assert!(!node.id.is_empty(), "join node id must not be empty");
    use seaglass_transform_polars::implementations::data_ops::join::{
        execute_join, extract_join_params, JoinExecution,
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

    let left_df = left_input.materialize()?;
    let right_df = right_input.materialize()?;

    let result = execute_join(JoinExecution {
        left: left_df.as_ref(),
        right: right_df.as_ref(),
        join_kind,
        left_on: &left_on,
        right_on: &right_on,
        suffix: &suffix,
    })
    .map_err(|e| ExecutorError::PipelineExecution(format!("Join failed: {e}")))?;

    Ok(NodeInput::Materialized(result.into_shared()))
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
    debug_assert!(!node.id.is_empty(), "split node id must not be empty");
    debug_assert!(
        !node.name.trim().is_empty(),
        "split node name must not be empty"
    );

    use seaglass_types::parsed::TransformationType;

    let split_transform = node
        .transformations
        .iter()
        .find(|t| t.enabled && t.type_name == TransformationType::ConditionalSplit);

    let transform = match split_transform {
        Some(t) => t,
        None => return Ok((output, None)),
    };

    let params = transform.params.as_ref().ok_or_else(|| {
        ExecutorError::TransformationFailed("ConditionalSplit requires parameters".to_string())
    })?;

    let where_clause = params
        .get("where_clause")
        .or_else(|| params.get("condition"))
        .ok_or_else(|| {
            ExecutorError::TransformationFailed(
                "ConditionalSplit requires a where_clause parameter".to_string(),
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
        let node = Node::new("n1", "NoOp");
        let input = NodeInput::Materialized(sample_df());
        let result = NodeProcessor::process(&node, input, None, &empty_ctx()).unwrap();
        let df = result.primary.materialize().unwrap();
        assert_eq!(df.height(), 3);
        assert!(result.unmatched.is_none());
        assert!(result.validation_report.errors.is_empty());
    }

    // -- transforms ----------------------------------------------------------

    #[test]
    fn node_with_transform_applies_it() {
        seaglass_transformations::init::init_builtin_transformations();
        let mut node = Node::new("n1", "Upper");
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
        let mut node = Node::new("n-schema", "Schema");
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
        let mut node = Node::new("n-error", "Schema error");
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
        .err()
        .expect("missing rename source must fail");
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
        let mut node = Node::new("n-export", "Export");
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
        .err()
        .expect("existing export must require overwrite");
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
        let mut node = Node::new("n-path", "Rejected sink");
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
        .err()
        .expect("absolute output path must fail");
        assert!(error.to_string().contains("output_path authority"));
        assert!(!error.to_string().contains("secret-runtime-export"));
    }
    #[test]
    fn disabled_transform_skipped() {
        let mut node = Node::new("n1", "Disabled");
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
        let node = Node::new("n1", "Lazy");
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

        let mut node = Node::new("j1", "JoinNode");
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

    #[test]
    fn join_without_join_input_errors() {
        let mut node = Node::new("j1", "JoinNode");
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
        let node = Node::new("j1", "JoinNode");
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
        let mut node = Node::new("j1", "JoinNode");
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
    }

    // -- validation ----------------------------------------------------------

    #[test]
    fn validation_report_populated() {
        let mut node = Node::new("v1", "Validated");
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
        let mut node = Node::new("v1", "Validated");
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
