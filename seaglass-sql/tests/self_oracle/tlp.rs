/// Ternary Logic Partitioning: partition a query by P, NOT P, and P IS NULL.
///
/// WHERE and HAVING plans compare the original multiset with the multiset
/// union of the partitions. The clause oracles of Rigger and Su (OOPSLA
/// 2020) recombine instead: MIN/MAX take the extremum of the partition
/// results, SUM/COUNT add them (an empty partition's SUM is NULL and adds
/// nothing), AVG divides the partitioned SUM by the partitioned COUNT,
/// DISTINCT takes the set union, and GROUP BY recombines per group key.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TlpMutation {
    None,
    /// Recombine without the `P IS NULL` partition.
    DropNullClass,
    /// Recombine without the `NOT P` partition.
    DropFalseClass,
    /// Recombine AVG as the mean of the partition averages instead of the
    /// partitioned SUM over the partitioned COUNT.
    AverageOfAverages,
    /// Recombine DISTINCT partitions as a multiset union instead of a set
    /// union.
    MultisetUnion,
}

impl TlpMutation {
    pub fn name(self) -> &'static str {
        match self {
            TlpMutation::None => "none",
            TlpMutation::DropNullClass => "dropped null class",
            TlpMutation::DropFalseClass => "dropped false class",
            TlpMutation::AverageOfAverages => "average of partition averages",
            TlpMutation::MultisetUnion => "multiset union of distinct partitions",
        }
    }
}

pub struct TlpQueries {
    pub original: String,
    pub truthy: String,
    pub falsey: String,
    pub nullish: String,
}

/// Select list of the original query.
fn original_select_list(plan: &OraclePlan) -> String {
    match plan.clause {
        OracleClause::Where | OracleClause::Distinct => plan.projection_sql(),
        OracleClause::Aggregate(aggregate) => aggregate.sql(),
        OracleClause::GroupBy { key, aggregate } | OracleClause::Having { key, aggregate } => {
            format!("{key}, {}", aggregate.sql())
        }
    }
}

/// Partial aggregates each partition computes so the original aggregate can
/// be recombined. Aliased so two partials over one column keep distinct
/// output names.
fn partial_aggregates(aggregate: AggregateCall, mutation: TlpMutation) -> String {
    let argument = aggregate.argument;
    match aggregate.function {
        AggregateFunction::Avg if mutation == TlpMutation::AverageOfAverages => {
            format!("AVG({argument}) AS partial_avg")
        }
        AggregateFunction::Avg => {
            format!("SUM({argument}) AS partial_sum, COUNT({argument}) AS partial_count")
        }
        AggregateFunction::Min
        | AggregateFunction::Max
        | AggregateFunction::Sum
        | AggregateFunction::Count => format!("{} AS partial", aggregate.sql()),
    }
}

/// Select list of each partition query.
fn partition_select_list(plan: &OraclePlan, mutation: TlpMutation) -> String {
    match plan.clause {
        OracleClause::Where | OracleClause::Distinct | OracleClause::Having { .. } => {
            original_select_list(plan)
        }
        OracleClause::Aggregate(aggregate) => partial_aggregates(aggregate, mutation),
        OracleClause::GroupBy { key, aggregate } => {
            format!("{key}, {}", partial_aggregates(aggregate, mutation))
        }
    }
}

/// Assemble one query: the truth class goes into WHERE, or into HAVING for
/// HAVING plans.
fn clause_sql(plan: &OraclePlan, select_list: &str, truth_class: Option<&str>) -> String {
    let distinct = if plan.clause == OracleClause::Distinct {
        "DISTINCT "
    } else {
        ""
    };
    let mut sql = format!("SELECT {distinct}{select_list} FROM {FIXTURE_TABLE}");
    let (where_class, having_class) = if plan.clause.partitions_in_having() {
        (None, truth_class)
    } else {
        (truth_class, None)
    };
    match (&plan.base_predicate, where_class) {
        (Some(base), Some(class)) => sql.push_str(&format!(" WHERE ({base}) AND ({class})")),
        (Some(base), None) => sql.push_str(&format!(" WHERE {base}")),
        (None, Some(class)) => sql.push_str(&format!(" WHERE {class}")),
        (None, None) => {}
    }
    if let Some(key) = plan.clause.group_key() {
        sql.push_str(&format!(" GROUP BY {key}"));
    }
    if let Some(class) = having_class {
        sql.push_str(&format!(" HAVING {class}"));
    }
    sql
}

pub fn build_tlp_queries(plan: &OraclePlan, mutation: TlpMutation) -> TlpQueries {
    let subject = &plan.subject_predicate;
    let partition_list = partition_select_list(plan, mutation);
    let partition = |truth_class: String| clause_sql(plan, &partition_list, Some(&truth_class));
    TlpQueries {
        original: clause_sql(plan, &original_select_list(plan), None),
        truthy: partition(format!("({subject})")),
        falsey: partition(format!("NOT ({subject})")),
        nullish: partition(format!("({subject}) IS NULL")),
    }
}

#[derive(Debug)]
pub struct TlpOutcome {
    pub partition_count: usize,
    pub original_rows: usize,
    pub partition_rows: usize,
    pub null_rows: usize,
}

/// A TLP case either passed or was skipped because the translator refused
/// one of its queries; a skip is never a pass.
#[derive(Debug)]
pub enum TlpVerdict {
    Passed(TlpOutcome),
    Skipped(OracleSkip),
}

impl TlpVerdict {
    pub fn expect_passed(self, context: &str) -> TlpOutcome {
        match self {
            TlpVerdict::Passed(outcome) => outcome,
            TlpVerdict::Skipped(skip) => panic!("{context}: TLP case skipped: {skip:?}"),
        }
    }
}

/// Partition frames of one TLP case, in truthy, falsey, nullish order.
struct TlpFrames {
    original: DataFrame,
    truthy: DataFrame,
    falsey: DataFrame,
    nullish: DataFrame,
}

fn execute_tlp_frames(
    engine: &mut seaglass_sql::engine::WasmEngine,
    queries: &TlpQueries,
) -> Result<TlpFrames, OracleQueryError> {
    Ok(TlpFrames {
        original: execute_oracle_frame(engine, &queries.original)?,
        truthy: execute_oracle_frame(engine, &queries.truthy)?,
        falsey: execute_oracle_frame(engine, &queries.falsey)?,
        nullish: execute_oracle_frame(engine, &queries.nullish)?,
    })
}

/// Partitions the recombination keeps under `mutation`.
fn kept_partitions(frames: &TlpFrames, mutation: TlpMutation) -> Vec<&DataFrame> {
    let mut kept = vec![&frames.truthy];
    if mutation != TlpMutation::DropFalseClass {
        kept.push(&frames.falsey);
    }
    if mutation != TlpMutation::DropNullClass {
        kept.push(&frames.nullish);
    }
    kept
}

/// Rows the original produced and rows the partitions recombine to; both
/// sides are rendered alike so the shared multiset comparison applies.
struct Recombined {
    original: Vec<Vec<String>>,
    combined: Vec<Vec<String>>,
}

fn recombine_rows(
    plan: &OraclePlan,
    frames: &TlpFrames,
    mutation: TlpMutation,
) -> Result<Recombined, OracleQueryError> {
    let original = frame_rows(&frames.original)?;
    let mut combined = Vec::new();
    for frame in kept_partitions(frames, mutation) {
        combined.extend(frame_rows(frame)?);
    }
    if plan.clause == OracleClause::Distinct && mutation != TlpMutation::MultisetUnion {
        combined.sort();
        combined.dedup();
    }
    Ok(Recombined { original, combined })
}

/// Recombine one group's partial aggregate rows into the original aggregate.
fn recombine_aggregate(
    aggregate: AggregateCall,
    mutation: TlpMutation,
    partials: &[&[Option<f64>]],
) -> Result<Option<f64>, String> {
    let column = |index: usize| -> Result<Vec<Option<f64>>, String> {
        partials
            .iter()
            .map(|values| {
                values
                    .get(index)
                    .copied()
                    .ok_or_else(|| format!("partial row {values:?} lacks aggregate column {index}"))
            })
            .collect()
    };
    let present = |values: Vec<Option<f64>>| values.into_iter().flatten().collect::<Vec<f64>>();
    let sum_or_null = |values: Vec<f64>| -> Option<f64> {
        if values.is_empty() {
            None
        } else {
            Some(values.iter().sum())
        }
    };
    match aggregate.function {
        AggregateFunction::Min => Ok(present(column(0)?).into_iter().reduce(f64::min)),
        AggregateFunction::Max => Ok(present(column(0)?).into_iter().reduce(f64::max)),
        AggregateFunction::Sum => Ok(sum_or_null(present(column(0)?))),
        AggregateFunction::Count => {
            let counts = column(0)?;
            if counts.iter().any(Option::is_none) {
                return Err(format!("COUNT partial returned NULL: {counts:?}"));
            }
            Ok(Some(present(counts).iter().sum()))
        }
        AggregateFunction::Avg if mutation == TlpMutation::AverageOfAverages => {
            let averages = present(column(0)?);
            Ok(sum_or_null(averages.clone()).map(|total| total / averages.len() as f64))
        }
        AggregateFunction::Avg => {
            let total = sum_or_null(present(column(0)?));
            let counts = column(1)?;
            if counts.iter().any(Option::is_none) {
                return Err(format!("COUNT partial returned NULL: {counts:?}"));
            }
            let count: f64 = present(counts).iter().sum();
            if count == 0.0f64 {
                return Ok(None);
            }
            Ok(total.map(|sum| sum / count))
        }
    }
}

fn recombine_aggregates(
    aggregate: AggregateCall,
    key_columns: usize,
    frames: &TlpFrames,
    mutation: TlpMutation,
) -> Result<Recombined, OracleQueryError> {
    let render = |key: &str, value: Option<f64>| -> Vec<String> {
        let mut row = Vec::with_capacity(2usize);
        if key_columns > 0usize {
            row.push(key.to_string());
        }
        row.push(render_number(value));
        row
    };
    let original = aggregate_rows(&frames.original, key_columns)?
        .into_iter()
        .map(|row| match row.values.as_slice() {
            [value] => Ok(render(&row.key, *value)),
            other => Err(OracleQueryError::Failed(format!(
                "original aggregate row {other:?} must have one aggregate cell"
            ))),
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut groups: std::collections::BTreeMap<String, Vec<Vec<Option<f64>>>> =
        std::collections::BTreeMap::new();
    for frame in kept_partitions(frames, mutation) {
        for row in aggregate_rows(frame, key_columns)? {
            groups.entry(row.key).or_default().push(row.values);
        }
    }
    let mut combined = Vec::with_capacity(groups.len());
    for (key, partials) in &groups {
        let slices: Vec<&[Option<f64>]> = partials.iter().map(Vec::as_slice).collect();
        let value = recombine_aggregate(aggregate, mutation, &slices)
            .map_err(|error| OracleQueryError::Failed(format!("group {key:?}: {error}")))?;
        combined.push(render(key, value));
    }
    Ok(Recombined { original, combined })
}

pub fn run_tlp_case(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &OraclePlan,
    mutation: TlpMutation,
) -> Result<TlpVerdict, String> {
    let feature = plan.clause.feature();
    let queries = build_tlp_queries(plan, mutation);
    let frames = match execute_tlp_frames(engine, &queries) {
        Ok(frames) => frames,
        Err(OracleQueryError::Unsupported(reason)) => {
            return Ok(TlpVerdict::Skipped(OracleSkip { feature, reason }))
        }
        Err(OracleQueryError::Failed(message)) => return Err(message),
    };
    let recombined = match plan.clause {
        OracleClause::Where | OracleClause::Distinct | OracleClause::Having { .. } => {
            recombine_rows(plan, &frames, mutation)
        }
        OracleClause::Aggregate(aggregate) => {
            recombine_aggregates(aggregate, 0usize, &frames, mutation)
        }
        OracleClause::GroupBy { aggregate, .. } => {
            recombine_aggregates(aggregate, 1usize, &frames, mutation)
        }
    }
    .map_err(OracleQueryError::into_message)?;

    let null_rows = frames.nullish.height();
    if !multisets_match(&recombined.original, &recombined.combined) {
        return Err(format!(
            "TLP divergence ({}) for {feature} query {:?}: original {} rows {:?}, partition recombination {} rows {:?}; null class {null_rows} rows; partitions: {:?}, {:?}, {:?}",
            mutation.name(),
            queries.original,
            recombined.original.len(),
            recombined.original,
            recombined.combined.len(),
            recombined.combined,
            queries.truthy,
            queries.falsey,
            queries.nullish,
        ));
    }

    Ok(TlpVerdict::Passed(TlpOutcome {
        partition_count: 3usize,
        original_rows: recombined.original.len(),
        partition_rows: recombined.combined.len(),
        null_rows,
    }))
}
