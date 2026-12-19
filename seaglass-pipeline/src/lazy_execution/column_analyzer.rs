//! Exact source-column requirements for projected input loads.
//!
//! The analysis simulates column *names* (never data) through every node that
//! reads the pipeline's initial input. A source column may be skipped only if
//! no transformation reads it and it is gone before every observation point:
//! each validated node input, each `Export`, row-wide comparisons, and every
//! node output (node outputs feed receipts, caches and downstream nodes).
//!
//! A second simulation over the reduced column set must then reproduce the
//! same column names, in the same order, at every observation point. Anything
//! that cannot be modeled exactly makes the analysis return `None`, which
//! means "read every column".

use super::{ExecutionEngine, OptimizedTransformation, QueryPlanner};
use crate::executor::transformations::schema_ops::schema_transform_plan_for_transformation;
use crate::schema::{Node, Pipeline, Transformation};
use crate::InputSource;
use chrono::{DateTime, Utc};
use polars::prelude::{DataTypeExpr, Expr, PlSmallStr};
use seaglass_registry_model::TransformPlanOp;
use seaglass_types::parsed::TransformationType;
use std::collections::HashSet;

/// Explicit inputs for source projection analysis.
pub(crate) struct SourceProjectionRequest<'a> {
    /// Pipeline whose nodes consume the loaded source.
    pub pipeline: &'a Pipeline,
    /// Source column names in file order.
    pub source_columns: &'a [PlSmallStr],
    /// Timestamp used only to build transformation expressions; column
    /// references never depend on it.
    pub now_utc: DateTime<Utc>,
}

/// A simulated column: its current name and the source column whose position
/// it holds (`None` for columns appended by a transformation).
type FrameColumn = (PlSmallStr, Option<PlSmallStr>);

/// Column facts recorded while simulating one node.
#[derive(Debug, Default)]
struct NodeTrace {
    /// Source columns that were read or observed.
    used_sources: HashSet<PlSmallStr>,
    /// Column names at every observation point, in order.
    observations: Vec<Vec<PlSmallStr>>,
}

/// Plan which source columns to read.
///
/// Returns ascending source indices when the pipeline provably needs a strict,
/// non-empty subset of the source columns, and `None` (read everything)
/// otherwise.
pub(crate) fn plan_source_projection(request: &SourceProjectionRequest<'_>) -> Option<Vec<usize>> {
    let pipeline = request.pipeline;
    let source_columns = request.source_columns;
    debug_assert_eq!(
        source_columns.iter().collect::<HashSet<_>>().len(),
        source_columns.len(),
        "source column names must be unique"
    );
    if source_columns.is_empty() || !supports_projection(pipeline) {
        return None;
    }
    crate::transformation_bridge::try_init_transformations().ok()?;

    let consumers: Vec<&Node> = pipeline
        .pipeline
        .iter()
        .filter(|node| reads_initial_input(node))
        .collect();
    let full_frame: Vec<FrameColumn> = source_columns
        .iter()
        .map(|name| (name.clone(), Some(name.clone())))
        .collect();

    let mut required: HashSet<PlSmallStr> = HashSet::with_capacity(source_columns.len());
    let mut full_traces = Vec::with_capacity(consumers.len());
    for node in &consumers {
        let trace = trace_node(node, full_frame.clone(), request.now_utc)?;
        required.extend(trace.used_sources.iter().cloned());
        full_traces.push(trace);
    }
    if required.is_empty() || required.len() >= source_columns.len() {
        return None;
    }

    let projected_frame: Vec<FrameColumn> = full_frame
        .into_iter()
        .filter(|(name, _)| required.contains(name))
        .collect();
    for (node, full_trace) in consumers.iter().zip(&full_traces) {
        let projected_trace = trace_node(node, projected_frame.clone(), request.now_utc)?;
        if projected_trace.observations != full_trace.observations {
            return None;
        }
    }

    Some(
        source_columns
            .iter()
            .enumerate()
            .filter(|(_, name)| required.contains(*name))
            .map(|(index, _)| index)
            .collect(),
    )
}

/// Pipeline-wide shapes the analysis models: at least one node reads the
/// initial input and no node takes a second (join) input.
fn supports_projection(pipeline: &Pipeline) -> bool {
    pipeline.pipeline.iter().any(reads_initial_input)
        && pipeline
            .pipeline
            .iter()
            .all(|node| node.join_source.is_none() || !node.has_enabled_join())
}

fn reads_initial_input(node: &Node) -> bool {
    matches!(node.input_source, InputSource::Original | InputSource::File)
}

/// Simulate one node over `frame`; `None` when any step is not modeled exactly
/// or would fail.
fn trace_node(node: &Node, frame: Vec<FrameColumn>, now_utc: DateTime<Utc>) -> Option<NodeTrace> {
    let enabled: Vec<&Transformation> = node.transformations.iter().filter(|t| t.enabled).collect();
    let has_unmodeled_step = enabled.iter().any(|transformation| {
        matches!(
            transformation.type_name,
            TransformationType::Join | TransformationType::ConditionalSplit
        )
    });
    if has_unmodeled_step {
        return None;
    }

    let plan = QueryPlanner::new().build_node_plan(node).ok()?;
    if plan.transformations.len() != enabled.len() {
        // A post-execution step was planned out of the lazy plan.
        return None;
    }

    let mut tracer = NodeTracer {
        frame,
        trace: NodeTrace::default(),
        now_utc,
        missing: None,
        trace_computed: false,
    };
    if !node.validations.is_empty() {
        tracer.observe();
    }
    for operation in &plan.transformations {
        tracer.apply(operation)?;
    }
    tracer.observe();
    Some(tracer.trace)
}

/// Apply a schema step to a projection slice.
///
/// The analyzer deliberately traces a frame that holds only the columns some
/// step reads, so schema steps must tolerate names the slice does not carry; a
/// strict resolver would reject the slice and defeat the projection entirely.
fn apply_schema_op_to_entries(frame: &mut Vec<FrameColumn>, op: &TransformPlanOp) {
    match op {
        TransformPlanOp::RenameColumn { from, to } => {
            for (name, _) in frame.iter_mut() {
                if name.as_str() == from.as_str() {
                    *name = PlSmallStr::from(to.as_str());
                }
            }
        }
        TransformPlanOp::RemoveColumn { name } => {
            frame.retain(|(column, _)| column.as_str() != name.as_str());
        }
        TransformPlanOp::ReorderColumns { names } => {
            let mut ordered: Vec<FrameColumn> = Vec::with_capacity(frame.len());
            for requested in names {
                if let Some(index) = frame
                    .iter()
                    .position(|(column, _)| column.as_str() == requested.as_str())
                {
                    ordered.push(frame.remove(index));
                }
            }
            ordered.append(frame);
            *frame = ordered;
        }
        TransformPlanOp::AddLiteralColumn { .. }
        | TransformPlanOp::FilterExpr { .. }
        | TransformPlanOp::Project { .. } => {}
    }
}

struct NodeTracer {
    frame: Vec<FrameColumn>,
    trace: NodeTrace,
    now_utc: DateTime<Utc>,
    /// The column a step read that the frame does not hold.
    missing: Option<PlSmallStr>,
    /// Trace ComputedColumn steps by their built expression. The projection
    /// planner keeps them unmodeled; `validate`'s strict check models them.
    trace_computed: bool,
}

impl NodeTracer {
    fn apply(&mut self, operation: &OptimizedTransformation) -> Option<()> {
        match operation {
            OptimizedTransformation::Single(transformation) => self.apply_column(transformation),
            OptimizedTransformation::RowOperation { transformation, .. } => {
                self.apply_row(transformation)
            }
            OptimizedTransformation::ExecutorManaged(transformation) => {
                self.apply_managed(transformation)
            }
        }
    }

    /// `with_columns(expr.alias(output))`: replaces in place or appends.
    fn apply_column(&mut self, transformation: &Transformation) -> Option<()> {
        let has_where_clause = transformation
            .where_clause
            .as_ref()
            .is_some_and(|clause| !clause.trim().is_empty());
        if has_where_clause
            || (transformation.type_name == TransformationType::ComputedColumn
                && !self.trace_computed)
        {
            return None;
        }
        let expr = crate::transformation_bridge::execute_transformation_expr_at(
            transformation,
            self.now_utc,
        )
        .ok()?;
        for name in expr_column_reads(&expr)? {
            self.read(&name)?;
        }
        self.write(column_output_name(transformation));
        Some(())
    }

    fn apply_row(&mut self, transformation: &Transformation) -> Option<()> {
        let engine = ExecutionEngine::new();
        match transformation.type_name {
            TransformationType::Filter => {
                let condition = engine.get_filter_condition(transformation).ok()?;
                for name in expr_column_reads(&condition)? {
                    self.read(&name)?;
                }
            }
            TransformationType::Sort => {
                let sort = engine.get_sort_params(transformation).ok()?;
                for spec in &sort.columns {
                    if is_pattern_name(&spec.column) {
                        return None;
                    }
                    self.read(&spec.column)?;
                }
            }
            TransformationType::Deduplicate => {
                let deduplicate = engine.get_deduplicate_params(transformation).ok()?;
                if deduplicate.columns.is_empty() {
                    // Whole rows are compared.
                    self.observe();
                }
                // The subset selector is strict, so every key must exist; an absent key
                // fails the run, which reads every column to report it.
                for name in &deduplicate.columns {
                    self.read(name)?;
                }
            }
            _ => return None,
        }
        Some(())
    }

    fn apply_managed(&mut self, transformation: &Transformation) -> Option<()> {
        match transformation.type_name {
            TransformationType::Export => self.observe(),
            TransformationType::RenameColumn
            | TransformationType::RemoveColumn
            | TransformationType::ReorderColumns => {
                let plan = schema_transform_plan_for_transformation(transformation).ok()?;
                for step in &plan.steps {
                    apply_schema_op_to_entries(&mut self.frame, &step.op);
                }
            }
            _ => return None,
        }
        Some(())
    }

    /// Every current column is visible to a consumer of this frame.
    fn observe(&mut self) {
        let mut names = Vec::with_capacity(self.frame.len());
        for (name, origin) in &self.frame {
            if let Some(origin) = origin {
                self.trace.used_sources.insert(origin.clone());
            }
            names.push(name.clone());
        }
        self.trace.observations.push(names);
    }

    /// Read a column that must exist; `None` when it does not.
    fn read(&mut self, name: &str) -> Option<()> {
        let Some((_, origin)) = self
            .frame
            .iter()
            .find(|(column, _)| column.as_str() == name)
        else {
            self.missing = Some(PlSmallStr::from(name));
            return None;
        };
        if let Some(origin) = origin {
            self.trace.used_sources.insert(origin.clone());
        }
        Some(())
    }

    fn write(&mut self, name: PlSmallStr) {
        if !self.frame.iter().any(|(column, _)| *column == name) {
            self.frame.push((name, None));
        }
    }
}

/// Output column of a lazy column transformation; mirrors
/// `ExecutionEngine::apply_single_transformation`.
fn column_output_name(transformation: &Transformation) -> PlSmallStr {
    PlSmallStr::from(transformation.get_output_column_name())
}

/// Columns an expression reads, or `None` when they cannot be named exactly
/// (wildcards, regex or dtype selectors, sub-plans, struct-field scopes, or
/// dtypes derived from other expressions).
fn expr_column_reads(expr: &Expr) -> Option<Vec<PlSmallStr>> {
    let mut reads = Vec::new();
    for node in expr {
        match node {
            Expr::Column(name) => {
                if is_pattern_name(name) {
                    return None;
                }
                reads.push(name.clone());
            }
            Expr::Cast { dtype, .. } => {
                if !matches!(dtype, DataTypeExpr::Literal(_)) {
                    return None;
                }
            }
            Expr::Selector(_)
            | Expr::SubPlan(..)
            | Expr::DataTypeFunction(_)
            | Expr::Field(_)
            | Expr::Eval { .. }
            | Expr::StructEval { .. }
            | Expr::Display { .. } => return None,
            _ => {}
        }
    }
    Some(reads)
}

/// Polars `col()` treats `*` and `^...$` names as selectors, not columns.
fn is_pattern_name(name: &str) -> bool {
    name == "*" || (name.starts_with('^') && name.ends_with('$'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    const SOURCE: [&str; 4] = ["id", "name", "notes", "score"];

    fn request_for(pipeline: &Pipeline, source: &[PlSmallStr]) -> Option<Vec<usize>> {
        plan_source_projection(&SourceProjectionRequest {
            pipeline,
            source_columns: source,
            now_utc: DateTime::<Utc>::from(std::time::UNIX_EPOCH),
        })
    }

    fn source() -> Vec<PlSmallStr> {
        SOURCE.iter().map(|name| PlSmallStr::from(*name)).collect()
    }

    fn transform(type_name: &str, column: &str, params: &[(&str, &str)]) -> Transformation {
        let mut transformation = Transformation::new(type_name, column, "projection test");
        transformation.params = Some(
            params
                .iter()
                .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
                .collect::<HashMap<_, _>>(),
        );
        transformation
    }

    fn pipeline_with(nodes: Vec<Node>) -> Pipeline {
        let mut pipeline = Pipeline::new();
        pipeline.pipeline = nodes;
        pipeline
    }

    fn node(id: &str, transformations: Vec<Transformation>) -> Node {
        let mut node = Node::new((id).try_into().expect("valid fixture ID"), id);
        node.transformations = transformations;
        node
    }

    #[test]
    fn columns_removed_before_any_observation_are_skipped() {
        let pipeline = pipeline_with(vec![node(
            "n1",
            vec![
                transform("UpperCase", "name", &[]),
                transform("RemoveColumn", "", &[("columns", r#"["notes","score"]"#)]),
            ],
        )]);

        assert_eq!(request_for(&pipeline, &source()), Some(vec![0, 1]));
    }

    #[test]
    fn a_read_before_removal_keeps_the_column() {
        let pipeline = pipeline_with(vec![node(
            "n1",
            vec![
                transform("Filter", "", &[("condition", "score > 10")]),
                transform("RemoveColumn", "", &[("columns", r#"["notes","score"]"#)]),
            ],
        )]);

        assert_eq!(request_for(&pipeline, &source()), Some(vec![0, 1, 3]));
    }

    #[test]
    fn export_before_removal_observes_every_column() {
        let pipeline = pipeline_with(vec![node(
            "n1",
            vec![
                transform(
                    "Export",
                    "",
                    &[("output_path", "out.csv"), ("format", "csv")],
                ),
                transform("RemoveColumn", "", &[("columns", r#"["notes"]"#)]),
            ],
        )]);

        assert_eq!(request_for(&pipeline, &source()), None);
    }

    #[test]
    fn removal_in_a_downstream_node_does_not_prune_the_upstream_output() {
        let mut downstream = node(
            "n2",
            vec![transform(
                "RemoveColumn",
                "",
                &[("columns", r#"["notes"]"#)],
            )],
        );
        downstream.input_source =
            InputSource::Node(("n1".to_string()).try_into().expect("valid fixture ID"));
        let pipeline = pipeline_with(vec![
            node("n1", vec![transform("UpperCase", "name", &[])]),
            downstream,
        ]);

        assert_eq!(request_for(&pipeline, &source()), None);
    }

    #[test]
    fn unmodeled_steps_read_every_column() {
        for transformation in [
            transform("SqlQuery", "", &[("query", "SELECT id FROM input")]),
            transform("ComputedColumn", "total", &[("expression", "score + 1")]),
            transform("ConditionalSplit", "*", &[("where_clause", "score > 1")]),
        ] {
            let pipeline = pipeline_with(vec![node(
                "n1",
                vec![
                    transformation,
                    transform("RemoveColumn", "", &[("columns", r#"["notes"]"#)]),
                ],
            )]);

            assert_eq!(request_for(&pipeline, &source()), None);
        }
    }

    #[test]
    fn renamed_columns_still_require_their_source_column() {
        let pipeline = pipeline_with(vec![node(
            "n1",
            vec![
                transform("RenameColumn", "name", &[("new_name", "label")]),
                transform("RemoveColumn", "", &[("columns", r#"["score"]"#)]),
            ],
        )]);

        assert_eq!(request_for(&pipeline, &source()), Some(vec![0, 1, 2]));
    }
}

/// A transformation that reads a column its node's input will not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingInputColumn {
    pub node_id: String,
    /// One-based position among the node's enabled transformations.
    pub transformation: usize,
    pub problem: InputStepProblem,
    /// Columns the step could read, in order.
    pub available: Vec<String>,
}

/// Why a traced step will fail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputStepProblem {
    /// The step reads a column its input will not have.
    MissingColumn(String),
    /// A SqlQuery step fails for a reason that does not depend on the input's
    /// column types: an unknown function or table, a select item that needs a
    /// GROUP BY, or a literal zero divisor.
    InvalidSql(String),
}

/// The first step that reads a column its node's input will not have, once the
/// earlier steps of that node are applied. Nodes reading the pipeline input
/// start from `source_columns`; a node fed by another node starts from that
/// node's output when every step of it was traced. Only steps the analyzer
/// models exactly are checked and a node's walk stops at the first step it
/// cannot model, so a report is a certain execution failure while silence
/// proves nothing.
pub fn first_missing_input_column(
    pipeline: &Pipeline,
    source_columns: &[String],
    now_utc: DateTime<Utc>,
) -> Option<MissingInputColumn> {
    crate::transformation_bridge::try_init_transformations().ok()?;
    let mut outputs: std::collections::HashMap<String, Vec<FrameColumn>> =
        std::collections::HashMap::new();
    let mut done: HashSet<usize> = HashSet::new();
    let source: Vec<FrameColumn> = source_columns
        .iter()
        .map(|name| {
            (
                PlSmallStr::from(name.as_str()),
                Some(PlSmallStr::from(name.as_str())),
            )
        })
        .collect();
    // Nodes may be listed before their upstream; repeat until nothing new resolves.
    loop {
        let mut progressed = false;
        for (position, node) in pipeline.pipeline.iter().enumerate() {
            if done.contains(&position) {
                continue;
            }
            let input = match &node.input_source {
                InputSource::Original | InputSource::File => source.clone(),
                InputSource::Node(upstream) => match outputs.get(upstream.as_str()) {
                    Some(frame) => frame.clone(),
                    None => continue,
                },
                // A split's unmatched rows keep the node's columns.
                InputSource::NodeUnmatched(upstream) => match outputs.get(upstream.as_str()) {
                    Some(frame) => frame.clone(),
                    None => continue,
                },
            };
            let trace = if node.has_enabled_join() {
                // Join is the node's only step; its second input must be traced first.
                let right = match &node.join_source {
                    Some(InputSource::Original | InputSource::File) => Some(source.clone()),
                    Some(InputSource::Node(upstream) | InputSource::NodeUnmatched(upstream)) => {
                        match outputs.get(upstream.as_str()) {
                            Some(frame) => Some(frame.clone()),
                            None => continue,
                        }
                    }
                    None => None,
                };
                match right {
                    Some(right) => trace_join(node, &input, &right),
                    None => StrictTrace::Unmodeled,
                }
            } else {
                trace_node_strictly(node, input, now_utc)
            };
            done.insert(position);
            progressed = true;
            match trace {
                StrictTrace::Missing(missing) => return Some(missing),
                StrictTrace::Output(frame) => {
                    outputs.insert(node.id.to_string(), frame);
                }
                StrictTrace::Unmodeled => {}
            }
        }
        if !progressed {
            return None;
        }
    }
}

enum StrictTrace {
    Missing(MissingInputColumn),
    Output(Vec<FrameColumn>),
    Unmodeled,
}

/// Trace every enabled step of `node`, treating the names a schema step
/// references as reads (the run refuses unknown ones).
fn trace_node_strictly(
    node: &Node,
    input: Vec<FrameColumn>,
    now_utc: DateTime<Utc>,
) -> StrictTrace {
    let enabled: Vec<&Transformation> = node.transformations.iter().filter(|t| t.enabled).collect();
    let is_split = |t: &&Transformation| t.type_name == TransformationType::ConditionalSplit;
    let Ok(plan) = QueryPlanner::new().build_node_plan(node) else {
        return StrictTrace::Unmodeled;
    };
    // The planner leaves a ConditionalSplit out; the executor runs it after the plan.
    // Position of each planned step among the node's enabled steps, for messages.
    let planned_positions: Vec<usize> = enabled
        .iter()
        .enumerate()
        .filter(|(_, t)| !is_split(t))
        .map(|(position, _)| position)
        .collect();
    if plan.transformations.len() != planned_positions.len() {
        return StrictTrace::Unmodeled;
    }
    let mut tracer = NodeTracer {
        frame: input,
        trace: NodeTrace::default(),
        now_utc,
        missing: None,
        trace_computed: true,
    };
    for (index, operation) in plan.transformations.iter().enumerate() {
        let transformation = match operation {
            OptimizedTransformation::ExecutorManaged(transformation)
            | OptimizedTransformation::Single(transformation)
            | OptimizedTransformation::RowOperation { transformation, .. } => transformation,
        };
        if transformation.type_name == TransformationType::Join {
            return StrictTrace::Unmodeled;
        }
        if let OptimizedTransformation::RowOperation {
            operation_type,
            transformation,
        } = operation
        {
            if operation_type == "SqlQuery" {
                match trace_sql_query(transformation, &tracer.frame, now_utc) {
                    SqlTrace::Columns(names) => {
                        tracer.frame = names.into_iter().map(|name| (name, None)).collect();
                        continue;
                    }
                    SqlTrace::Missing(column) => {
                        return StrictTrace::Missing(MissingInputColumn {
                            node_id: node.id.to_string(),
                            transformation: planned_positions
                                .get(index)
                                .copied()
                                .unwrap_or(index)
                                .saturating_add(1),
                            problem: InputStepProblem::MissingColumn(column),
                            available: tracer
                                .frame
                                .iter()
                                .map(|(name, _)| name.to_string())
                                .collect(),
                        });
                    }
                    SqlTrace::Invalid(reason) => {
                        return StrictTrace::Missing(MissingInputColumn {
                            node_id: node.id.to_string(),
                            transformation: planned_positions
                                .get(index)
                                .copied()
                                .unwrap_or(index)
                                .saturating_add(1),
                            problem: InputStepProblem::InvalidSql(reason),
                            available: tracer
                                .frame
                                .iter()
                                .map(|(name, _)| name.to_string())
                                .collect(),
                        });
                    }
                    SqlTrace::Unmodeled => return StrictTrace::Unmodeled,
                }
            }
        }
        let referenced = schema_step_references(operation);
        let traced = referenced.iter().all(|name| tracer.read(name).is_some())
            && tracer.apply(operation).is_some();
        if !traced {
            return match tracer.missing.take() {
                Some(column) => StrictTrace::Missing(MissingInputColumn {
                    node_id: node.id.to_string(),
                    transformation: planned_positions
                        .get(index)
                        .copied()
                        .unwrap_or(index)
                        .saturating_add(1),
                    problem: InputStepProblem::MissingColumn(column.to_string()),
                    available: tracer
                        .frame
                        .iter()
                        .map(|(name, _)| name.to_string())
                        .collect(),
                }),
                None => StrictTrace::Unmodeled,
            };
        }
    }
    // The split condition reads the node output; both branches keep its columns.
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    for (index, split) in enabled.iter().enumerate().filter(|(_, t)| is_split(t)) {
        let condition = split.params.as_ref().and_then(|params| {
            params
                .get("condition")
                .or_else(|| params.get("where_clause"))
        });
        let Some(Ok(columns)) = condition.map(|condition| adapter.extract_columns(condition))
        else {
            return StrictTrace::Unmodeled;
        };
        for column in columns {
            if tracer.read(&column).is_none() {
                return StrictTrace::Missing(MissingInputColumn {
                    node_id: node.id.to_string(),
                    transformation: index.saturating_add(1),
                    problem: InputStepProblem::MissingColumn(column),
                    available: tracer
                        .frame
                        .iter()
                        .map(|(name, _)| name.to_string())
                        .collect(),
                });
            }
        }
    }
    StrictTrace::Output(tracer.frame)
}

/// Column names a rename, remove, or reorder step requires to exist.
fn schema_step_references(operation: &OptimizedTransformation) -> Vec<String> {
    let OptimizedTransformation::ExecutorManaged(transformation) = operation else {
        return Vec::new();
    };
    let Ok(plan) = schema_transform_plan_for_transformation(transformation) else {
        return Vec::new();
    };
    plan.steps
        .iter()
        .flat_map(|step| match &step.op {
            TransformPlanOp::RenameColumn { from, .. } => vec![from.to_string()],
            TransformPlanOp::RemoveColumn { name } => vec![name.to_string()],
            TransformPlanOp::ReorderColumns { names } => {
                names.iter().map(ToString::to_string).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

/// An enabled validation rule naming a column its node's input will not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingRuleColumn {
    pub node_id: String,
    pub rule: String,
    pub column: String,
}

/// Enabled validation rules, in nodes that read the pipeline's input directly,
/// whose expression or `where_clause` names a column absent from
/// `source_columns`. Rules run on the node input before its steps, so the
/// source header is exactly what they see. A clause the parser cannot read is
/// skipped (the run reports it).
pub fn missing_validation_columns(
    pipeline: &Pipeline,
    source_columns: &[String],
) -> Vec<MissingRuleColumn> {
    let adapter = seaglass_sql::WhereClauseAdapter::new();
    let mut missing = Vec::new();
    for node in pipeline
        .pipeline
        .iter()
        .filter(|node| reads_initial_input(node))
    {
        for rule in node.validations.iter().filter(|rule| rule.enabled) {
            let clauses = [rule.expression.as_deref(), rule.where_clause.as_deref()];
            for clause in clauses
                .into_iter()
                .flatten()
                .filter(|clause| !clause.trim().is_empty())
            {
                let Ok(columns) = adapter.extract_columns(clause) else {
                    continue;
                };
                for column in columns {
                    let absent = !source_columns.contains(&column);
                    let entry = MissingRuleColumn {
                        node_id: node.id.to_string(),
                        rule: rule.name.clone(),
                        column,
                    };
                    if absent && !missing.contains(&entry) {
                        missing.push(entry);
                    }
                }
            }
        }
    }
    missing
}

enum SqlTrace {
    Columns(Vec<PlSmallStr>),
    Missing(String),
    Invalid(String),
    Unmodeled,
}

/// Plan a SqlQuery step against an empty frame holding `frame`'s column names
/// (as text). Result names do not depend on the column types. A query that
/// reads other nodes' tables, or fails for any reason except an unqualified
/// column the frame lacks, is left unmodeled.
fn trace_sql_query(
    transformation: &Transformation,
    frame: &[FrameColumn],
    now_utc: DateTime<Utc>,
) -> SqlTrace {
    use seaglass_sql::engine::SqlEngine;
    let Some(params) = transformation.params.as_ref() else {
        return SqlTrace::Unmodeled;
    };
    let Some(query) = params.get("query") else {
        return SqlTrace::Unmodeled;
    };
    if params
        .get("additional_tables")
        .is_some_and(|tables| !tables.trim().is_empty() && tables.trim() != "{}")
    {
        return SqlTrace::Unmodeled;
    }
    let table = params.get("table_name").map_or("input", String::as_str);
    let columns: Vec<polars::prelude::Column> = frame
        .iter()
        .map(|(name, _)| {
            polars::prelude::Column::new_empty(name.clone(), &polars::prelude::DataType::String)
        })
        .collect();
    let Ok(empty) = polars::prelude::DataFrame::new(0, columns) else {
        return SqlTrace::Unmodeled;
    };
    let mut engine = seaglass_sql::engine::create_engine_at(now_utc);
    if engine.register_table(table, &empty).is_err() {
        return SqlTrace::Unmodeled;
    }
    match engine.execute_sql(query) {
        Ok(result) => SqlTrace::Columns(
            super::execution_engine::unqualify_sql_result_columns(result)
                .get_column_names()
                .into_iter()
                .cloned()
                .collect(),
        ),
        Err(error) => {
            if let Some(reason) = type_independent_sql_error(&error) {
                return SqlTrace::Invalid(reason);
            }
            let message = error.to_string();
            let missing = message
                .split_once("unable to find column \"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(name, _)| name.to_string())
                .filter(|name| {
                    !name.contains('.') && !frame.iter().any(|(column, _)| column.as_str() == name)
                });
            missing.map_or(SqlTrace::Unmodeled, SqlTrace::Missing)
        }
    }
}

/// The error text when planning against empty all-text frames fails in a way the
/// real column types cannot change. Type errors (`SUM` over the text stand-ins)
/// are not reported.
fn type_independent_sql_error(error: &seaglass_sql::ExpressionError) -> Option<String> {
    use seaglass_sql::ExpressionError;
    let message = error.to_string();
    let relevant = match error {
        ExpressionError::UnknownFunction(_) | ExpressionError::DivisionByZero { .. } => true,
        ExpressionError::EvaluationError(text) => {
            text.starts_with("table '") && text.contains("' not found")
        }
        ExpressionError::UnsupportedOperation(text) => {
            text.contains("needs a GROUP BY") || text.contains("is not a GROUP BY key")
        }
        _ => false,
    };
    relevant.then_some(message)
}

/// Run the executor's own join on empty all-String frames holding each side's
/// column names: the result names follow its suffix and ordering rules, and a
/// key naming a column a side lacks fails the same way it would at run time.
fn trace_join(node: &Node, left: &[FrameColumn], right: &[FrameColumn]) -> StrictTrace {
    use seaglass_dataframe_model::shared_df::IntoSharedDataFrame;
    let empty = |frame: &[FrameColumn]| {
        polars::prelude::DataFrame::new(
            0,
            frame
                .iter()
                .map(|(name, _)| {
                    polars::prelude::Column::new_empty(
                        name.clone(),
                        &polars::prelude::DataType::String,
                    )
                })
                .collect(),
        )
        .ok()
    };
    let (Some(left_frame), Some(right_frame)) = (empty(left), empty(right)) else {
        return StrictTrace::Unmodeled;
    };
    let joined = crate::executor::node_processor::run_join(
        node,
        crate::executor::materialization::NodeInput::Materialized(left_frame.into_shared()),
        Some(crate::executor::materialization::NodeInput::Materialized(
            right_frame.into_shared(),
        )),
    );
    match joined.and_then(|output| output.materialize()) {
        Ok(output) => StrictTrace::Output(
            output
                .get_column_names()
                .into_iter()
                .map(|name| (name.clone(), None))
                .collect(),
        ),
        Err(error) => {
            let message = error.to_string();
            let missing = message
                .split_once("Column '")
                .and_then(|(_, rest)| rest.split_once("' not found in "))
                .map(|(name, side)| (name.to_string(), side.starts_with("right")));
            match missing {
                Some((column, on_right)) => {
                    let side = if on_right { right } else { left };
                    if side.iter().any(|(name, _)| name.as_str() == column) {
                        return StrictTrace::Unmodeled;
                    }
                    let position = node
                        .transformations
                        .iter()
                        .filter(|t| t.enabled)
                        .count()
                        .max(1);
                    StrictTrace::Missing(MissingInputColumn {
                        node_id: node.id.to_string(),
                        transformation: position,
                        problem: InputStepProblem::MissingColumn(column),
                        available: side.iter().map(|(name, _)| name.to_string()).collect(),
                    })
                }
                None => StrictTrace::Unmodeled,
            }
        }
    }
}

/// A SqlQuery step that fails when planned against the input's (sampled) column types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlTypeWarning {
    pub node_id: String,
    /// One-based position among the node's enabled transformations.
    pub transformation: usize,
    pub reason: String,
}

/// SqlQuery steps that run first in a node reading the pipeline input and fail
/// when planned on empty columns of `schema`'s types. Errors that do not depend on
/// types, or name a missing column, are left to [`first_missing_input_column`].
/// Sampled CSV types can differ from the loaded ones, so these are warnings.
pub fn sql_type_warnings(
    pipeline: &Pipeline,
    schema: &polars::prelude::Schema,
    now_utc: DateTime<Utc>,
) -> Vec<SqlTypeWarning> {
    use seaglass_sql::engine::SqlEngine;
    let Ok(empty) = polars::prelude::DataFrame::new(
        0,
        schema
            .iter()
            .map(|(name, dtype)| polars::prelude::Column::new_empty(name.clone(), dtype))
            .collect(),
    ) else {
        return Vec::new();
    };
    let mut warnings = Vec::new();
    for node in pipeline
        .pipeline
        .iter()
        .filter(|node| reads_initial_input(node) && !node.has_enabled_join())
    {
        let Some(first) = node
            .transformations
            .iter()
            .filter(|t| t.enabled)
            .min_by_key(|t| t.index)
        else {
            continue;
        };
        if first.type_name != TransformationType::SqlQuery {
            continue;
        }
        let Some(params) = first.params.as_ref() else {
            continue;
        };
        let Some(query) = params.get("query") else {
            continue;
        };
        if params
            .get("additional_tables")
            .is_some_and(|tables| !tables.trim().is_empty() && tables.trim() != "{}")
        {
            continue;
        }
        let table = params.get("table_name").map_or("input", String::as_str);
        let mut engine = seaglass_sql::engine::create_engine_at(now_utc);
        if engine.register_table(table, &empty).is_err() {
            continue;
        }
        let Err(error) = engine.execute_sql(query) else {
            continue;
        };
        let reason = error.to_string();
        if type_independent_sql_error(&error).is_some() || reason.contains("unable to find column")
        {
            continue;
        }
        warnings.push(SqlTypeWarning {
            node_id: node.id.to_string(),
            transformation: 1,
            reason,
        });
    }
    warnings
}
