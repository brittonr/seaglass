use polars::prelude::{AnyValue, Column, DataFrame, NamedFrom, Series};

const FIXTURE_TABLE: &str = "facts";
const MAX_FIXTURE_ROWS: usize = 8usize;
const MAX_FIXTURE_TABLES: usize = 1usize;
const MAX_PREDICATE_DEPTH: usize = 3usize;

/// Numeric fixture columns an aggregate may read; `*` is accepted for COUNT.
const AGGREGATE_ARGUMENTS: [&str; 2] = ["value", "id"];
const COUNT_STAR: &str = "*";
/// Fixture columns a GROUP BY / HAVING plan may group on (both nullable).
const GROUP_KEYS: [&str; 2] = ["category", "active"];

/// Aggregate functions the TLP aggregate oracles decompose over partitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AggregateFunction {
    Min,
    Max,
    Sum,
    Count,
    Avg,
}

impl AggregateFunction {
    pub const ALL: [AggregateFunction; 5] = [
        AggregateFunction::Min,
        AggregateFunction::Max,
        AggregateFunction::Sum,
        AggregateFunction::Count,
        AggregateFunction::Avg,
    ];

    pub fn sql_name(self) -> &'static str {
        match self {
            AggregateFunction::Min => "MIN",
            AggregateFunction::Max => "MAX",
            AggregateFunction::Sum => "SUM",
            AggregateFunction::Count => "COUNT",
            AggregateFunction::Avg => "AVG",
        }
    }
}

/// One aggregate call over a fixture column (or `*` for COUNT).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AggregateCall {
    pub function: AggregateFunction,
    pub argument: &'static str,
}

impl AggregateCall {
    pub fn new(function: AggregateFunction, argument: &'static str) -> Result<Self, String> {
        let is_star = argument == COUNT_STAR;
        if is_star && function != AggregateFunction::Count {
            return Err(format!(
                "unsupported construct in generated aggregate: {}(*)",
                function.sql_name()
            ));
        }
        if !is_star && !AGGREGATE_ARGUMENTS.contains(&argument) {
            return Err(format!(
                "unsupported construct in generated aggregate: non-numeric argument {argument}"
            ));
        }
        Ok(Self { function, argument })
    }

    pub fn sql(&self) -> String {
        format!("{}({})", self.function.sql_name(), self.argument)
    }
}

/// The query clause a TLP plan partitions. `Where` is the original
/// row-filter oracle; the others are the clause oracles of Rigger and Su
/// (OOPSLA 2020): aggregates, DISTINCT, GROUP BY, and HAVING.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OracleClause {
    Where,
    Aggregate(AggregateCall),
    Distinct,
    GroupBy {
        key: &'static str,
        aggregate: AggregateCall,
    },
    /// The subject predicate is partitioned in the HAVING clause, so it may
    /// reference aggregates and the group key.
    Having {
        key: &'static str,
        aggregate: AggregateCall,
    },
}

/// Features a complete TLP run must pass at least once.
const TLP_FEATURES: [&str; 9] = [
    "where", "min", "max", "sum", "count", "avg", "distinct", "group-by", "having",
];

impl OracleClause {
    /// Feature tag used for skip records, receipts, and reconciliation.
    pub fn feature(&self) -> &'static str {
        match self {
            OracleClause::Where => "where",
            OracleClause::Aggregate(call) => match call.function {
                AggregateFunction::Min => "min",
                AggregateFunction::Max => "max",
                AggregateFunction::Sum => "sum",
                AggregateFunction::Count => "count",
                AggregateFunction::Avg => "avg",
            },
            OracleClause::Distinct => "distinct",
            OracleClause::GroupBy { .. } => "group-by",
            OracleClause::Having { .. } => "having",
        }
    }

    pub fn group_key(&self) -> Option<&'static str> {
        match self {
            OracleClause::GroupBy { key, .. } | OracleClause::Having { key, .. } => Some(key),
            OracleClause::Where | OracleClause::Aggregate(_) | OracleClause::Distinct => None,
        }
    }

    pub fn partitions_in_having(&self) -> bool {
        matches!(self, OracleClause::Having { .. })
    }

    fn validate(&self) -> Result<(), String> {
        match self.group_key() {
            Some(key) if !GROUP_KEYS.contains(&key) => Err(format!(
                "unsupported construct in generated GROUP BY: key {key}"
            )),
            Some(_) | None => Ok(()),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OraclePlan {
    pub projections: Vec<&'static str>,
    pub base_predicate: Option<String>,
    pub subject_predicate: String,
    pub clause: OracleClause,
}

impl OraclePlan {
    pub fn new(
        projections: Vec<&'static str>,
        base_predicate: Option<&str>,
        subject_predicate: &str,
    ) -> Result<Self, String> {
        if projections.is_empty() {
            return Err("projection set must not be empty".to_string());
        }
        reject_unsupported(subject_predicate)?;
        if let Some(base) = base_predicate {
            reject_unsupported(base)?;
        }
        Ok(Self {
            projections,
            base_predicate: base_predicate.map(str::to_string),
            subject_predicate: subject_predicate.to_string(),
            clause: OracleClause::Where,
        })
    }

    /// Partition `clause` instead of the plain WHERE filter.
    pub fn with_clause(mut self, clause: OracleClause) -> Result<Self, String> {
        clause.validate()?;
        self.clause = clause;
        Ok(self)
    }

    pub fn projection_sql(&self) -> String {
        self.projections.join(", ")
    }

    pub fn base_sql(&self) -> String {
        match &self.base_predicate {
            Some(base) => format!(
                "SELECT {} FROM {FIXTURE_TABLE} WHERE {base}",
                self.projection_sql()
            ),
            None => format!("SELECT {} FROM {FIXTURE_TABLE}", self.projection_sql()),
        }
    }

    pub fn filtered_sql(&self) -> String {
        match &self.base_predicate {
            Some(base) => format!(
                "SELECT {} FROM {FIXTURE_TABLE} WHERE ({base}) AND ({})",
                self.projection_sql(),
                self.subject_predicate
            ),
            None => format!(
                "SELECT {} FROM {FIXTURE_TABLE} WHERE {}",
                self.projection_sql(),
                self.subject_predicate
            ),
        }
    }
}

fn reject_unsupported(predicate: &str) -> Result<(), String> {
    let upper = predicate.to_uppercase();
    const UNSUPPORTED: [&str; 6] = ["SELECT", "OVER ", "WINDOW", " UNION ", ";", " JOIN "];
    if let Some(token) = UNSUPPORTED.iter().find(|token| upper.contains(**token)) {
        return Err(format!(
            "unsupported construct in generated predicate: {token}"
        ));
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct GenerationBounds {
    pub max_rows: usize,
    pub max_tables: usize,
    pub max_predicate_depth: usize,
}

impl Default for GenerationBounds {
    fn default() -> Self {
        Self {
            max_rows: MAX_FIXTURE_ROWS,
            max_tables: MAX_FIXTURE_TABLES,
            max_predicate_depth: MAX_PREDICATE_DEPTH,
        }
    }
}

pub fn validate_bounds(bounds: &GenerationBounds) -> Result<(), String> {
    if bounds.max_rows < MAX_FIXTURE_ROWS {
        return Err(format!(
            "row cap {} is below fixture rows {MAX_FIXTURE_ROWS}",
            bounds.max_rows
        ));
    }
    if bounds.max_tables < MAX_FIXTURE_TABLES {
        return Err(format!(
            "table cap {} is below fixture table count {MAX_FIXTURE_TABLES}",
            bounds.max_tables
        ));
    }
    if bounds.max_predicate_depth < 1usize {
        return Err("predicate depth cap must be at least 1".to_string());
    }
    Ok(())
}

/// One row of the single `facts` fixture table. `id` is the 1-based row
/// position; the other columns are nullable so every truth class occurs.
#[derive(Clone, Debug, PartialEq)]
pub struct FixtureRow {
    pub value: Option<i64>,
    pub category: Option<&'static str>,
    pub active: Option<bool>,
}

/// The fixed fixture the always-on tests use: duplicates, NULLs in every
/// nullable column, and a NULL group key.
pub fn default_fixture_rows() -> Vec<FixtureRow> {
    let values = [
        Some(10i64),
        Some(10),
        Some(20),
        Some(30),
        None,
        Some(40),
        Some(40),
        Some(50),
    ];
    let categories = [
        Some("a"),
        Some("a"),
        Some("b"),
        Some("b"),
        Some("c"),
        Some("c"),
        Some("c"),
        None,
    ];
    let actives = [
        Some(true),
        Some(false),
        None,
        Some(true),
        Some(false),
        None,
        Some(true),
        Some(true),
    ];
    values
        .into_iter()
        .zip(categories)
        .zip(actives)
        .map(|((value, category), active)| FixtureRow {
            value,
            category,
            active,
        })
        .collect()
}

const GENERATED_CATEGORIES: [&str; 3] = ["a", "b", "c"];
const GENERATED_VALUE_STEP: i64 = 10i64;
const GENERATED_PRESENT_PROBABILITY: f64 = 0.75f64;

/// Seeded fixture generator: up to `MAX_FIXTURE_ROWS` rows with small,
/// duplicate-prone values and NULLs in every nullable column.
pub fn generated_fixture_strategy() -> impl proptest::strategy::Strategy<Value = Vec<FixtureRow>> {
    use proptest::prelude::*;
    let row = (
        proptest::option::weighted(
            GENERATED_PRESENT_PROBABILITY,
            (-2i64..=5i64).prop_map(|step| step * GENERATED_VALUE_STEP),
        ),
        proptest::option::weighted(
            GENERATED_PRESENT_PROBABILITY,
            proptest::sample::select(GENERATED_CATEGORIES.to_vec()),
        ),
        proptest::option::weighted(GENERATED_PRESENT_PROBABILITY, any::<bool>()),
    )
        .prop_map(|(value, category, active)| FixtureRow {
            value,
            category,
            active,
        });
    proptest::collection::vec(row, 1usize..=MAX_FIXTURE_ROWS)
}

/// Register `rows` as the `facts` table, failing closed past the row cap.
pub fn register_fixture_rows(
    engine: &mut seaglass_sql::engine::WasmEngine,
    rows: &[FixtureRow],
    bounds: &GenerationBounds,
) -> Result<(), String> {
    if rows.len() > bounds.max_rows {
        return Err(format!(
            "row cap {} exceeded by fixture with {} rows",
            bounds.max_rows,
            rows.len()
        ));
    }
    let ids: Vec<i64> = (1i64..).take(rows.len()).collect();
    let id = Series::new("id".into(), ids);
    let value = Series::new(
        "value".into(),
        rows.iter().map(|row| row.value).collect::<Vec<_>>(),
    );
    let category = Series::new(
        "category".into(),
        rows.iter().map(|row| row.category).collect::<Vec<_>>(),
    );
    let active = Series::new(
        "active".into(),
        rows.iter().map(|row| row.active).collect::<Vec<_>>(),
    );
    let frame = DataFrame::new(
        rows.len(),
        vec![
            Column::from(id),
            Column::from(value),
            Column::from(category),
            Column::from(active),
        ],
    )
    .map_err(|error| format!("build {FIXTURE_TABLE}: {error}"))?;
    engine
        .register_table(FIXTURE_TABLE, &frame)
        .map_err(|error| format!("register {FIXTURE_TABLE}: {error}"))
}

pub fn register_self_oracle_fixture(
    engine: &mut seaglass_sql::engine::WasmEngine,
) -> Result<(), String> {
    register_fixture_rows(
        engine,
        &default_fixture_rows(),
        &GenerationBounds::default(),
    )
}

/// Why an oracle query did not produce rows.
#[derive(Debug)]
pub enum OracleQueryError {
    /// The translator refused a construct it does not support. Oracles
    /// report the case as skipped; it never counts as passed.
    Unsupported(String),
    /// Any other failure, which the oracle surfaces as an error.
    Failed(String),
}

impl OracleQueryError {
    pub fn into_message(self) -> String {
        match self {
            OracleQueryError::Unsupported(message) => format!("unsupported: {message}"),
            OracleQueryError::Failed(message) => message,
        }
    }
}

pub fn execute_oracle_frame(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<DataFrame, OracleQueryError> {
    use seaglass_sql::error::ExpressionError;
    engine.execute_sql(sql).map_err(|error| match error {
        ExpressionError::UnsupportedOperation(_)
        | ExpressionError::UnsupportedType(_)
        | ExpressionError::FeatureNotSupported(_) => {
            OracleQueryError::Unsupported(format!("{sql:?}: {error}"))
        }
        other => OracleQueryError::Failed(format!("execute {sql:?}: {other}")),
    })
}

fn render_oracle_cell(value: &AnyValue) -> String {
    match value {
        AnyValue::Null => "NULL".to_string(),
        other => format!("{other}"),
    }
}

pub fn frame_rows(frame: &DataFrame) -> Result<Vec<Vec<String>>, OracleQueryError> {
    let mut rows = Vec::with_capacity(frame.height());
    for row_index in 0..frame.height() {
        let row = frame.get_row(row_index).map_err(|error| {
            OracleQueryError::Failed(format!("extract row {row_index}: {error}"))
        })?;
        rows.push(row.0.iter().map(render_oracle_cell).collect());
    }
    Ok(rows)
}

pub fn execute_classified_rows(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<Vec<Vec<String>>, OracleQueryError> {
    let frame = execute_oracle_frame(engine, sql)?;
    frame_rows(&frame)
}

pub fn execute_oracle_rows(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<Vec<Vec<String>>, String> {
    execute_classified_rows(engine, sql).map_err(OracleQueryError::into_message)
}

/// Strictly numeric cell: NULL is `None`; non-numeric values are an error
/// rather than a silent cast.
pub fn numeric_cell(value: &AnyValue) -> Result<Option<f64>, String> {
    let number = match value {
        AnyValue::Null => return Ok(None),
        AnyValue::Int8(v) => f64::from(*v),
        AnyValue::Int16(v) => f64::from(*v),
        AnyValue::Int32(v) => f64::from(*v),
        AnyValue::Int64(v) => *v as f64,
        AnyValue::UInt8(v) => f64::from(*v),
        AnyValue::UInt16(v) => f64::from(*v),
        AnyValue::UInt32(v) => f64::from(*v),
        AnyValue::UInt64(v) => *v as f64,
        AnyValue::Float32(v) => f64::from(*v),
        AnyValue::Float64(v) => *v,
        other => return Err(format!("expected a numeric aggregate cell, got {other:?}")),
    };
    Ok(Some(number))
}

/// A grouped (or ungrouped, with an empty key) row of aggregate results.
#[derive(Clone, Debug, PartialEq)]
pub struct AggregateRow {
    pub key: String,
    pub values: Vec<Option<f64>>,
}

/// Split each row into the rendered group key (first `key_columns` cells)
/// and its numeric aggregate cells.
pub fn aggregate_rows(
    frame: &DataFrame,
    key_columns: usize,
) -> Result<Vec<AggregateRow>, OracleQueryError> {
    let mut rows = Vec::with_capacity(frame.height());
    for row_index in 0..frame.height() {
        let row = frame.get_row(row_index).map_err(|error| {
            OracleQueryError::Failed(format!("extract row {row_index}: {error}"))
        })?;
        if row.0.len() < key_columns {
            return Err(OracleQueryError::Failed(format!(
                "row {row_index} has {} cells, expected at least {key_columns} key cells",
                row.0.len()
            )));
        }
        let (keys, aggregates) = row.0.split_at(key_columns);
        let key = keys
            .iter()
            .map(render_oracle_cell)
            .collect::<Vec<_>>()
            .join(" | ");
        let values = aggregates
            .iter()
            .map(numeric_cell)
            .collect::<Result<Vec<_>, _>>()
            .map_err(OracleQueryError::Failed)?;
        rows.push(AggregateRow { key, values });
    }
    Ok(rows)
}

pub fn render_number(value: Option<f64>) -> String {
    match value {
        Some(number) => format!("{number}"),
        None => "NULL".to_string(),
    }
}

pub fn multisets_match(left: &[Vec<String>], right: &[Vec<String>]) -> bool {
    seaglass_sql::oracle_support::row_multisets_match(left, right)
}

/// A case an oracle could not decide because the translator refused one of
/// its queries. Skips are counted per feature and never count as passes.
#[derive(Clone, Debug, PartialEq)]
pub struct OracleSkip {
    pub feature: &'static str,
    pub reason: String,
}

pub struct SelfOracleOutcome {
    pub tlp_partitions: usize,
    pub norec_variants: usize,
    pub feature: &'static str,
    pub skipped: Option<OracleSkip>,
}

pub fn run_self_oracle_case(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &OraclePlan,
) -> Result<SelfOracleOutcome, String> {
    let feature = plan.clause.feature();
    let tlp = match run_tlp_case(engine, plan, TlpMutation::None)? {
        TlpVerdict::Passed(outcome) => outcome,
        TlpVerdict::Skipped(skip) => {
            return Ok(SelfOracleOutcome {
                tlp_partitions: 0usize,
                norec_variants: 0usize,
                feature,
                skipped: Some(skip),
            })
        }
    };
    // NoREC rewrites the WHERE filter, so it only applies to WHERE plans; a
    // HAVING subject predicate may reference aggregates.
    let norec_variants = match plan.clause {
        OracleClause::Where => run_norec_case(engine, plan, NorecMutation::None)?.variant_count,
        OracleClause::Aggregate(_)
        | OracleClause::Distinct
        | OracleClause::GroupBy { .. }
        | OracleClause::Having { .. } => 0usize,
    };
    Ok(SelfOracleOutcome {
        tlp_partitions: tlp.partition_count,
        norec_variants,
        feature,
        skipped: None,
    })
}

const PROJECTIONS: [(&str, &str); 4] = [
    ("id", "value"),
    ("category", "value"),
    ("id", "active"),
    ("category", "active"),
];
const SUBJECT_PREDICATES: [&str; 5] = [
    "value > 20",
    "category = 'c'",
    "active = true",
    "value = 10",
    "category IS NOT NULL",
];
const BASE_PREDICATES: [Option<&str>; 3] = [None, Some("id >= 2"), Some("id <= 7")];
/// HAVING subject predicates over aggregates; each yields NULL for a group
/// whose aggregated values are all NULL.
const HAVING_PREDICATES: [&str; 5] = [
    "SUM(value) > 40",
    "COUNT(value) >= 2",
    "MAX(value) = 40",
    "MIN(id) <= 2",
    "AVG(value) > 25",
];
const CLAUSE_KINDS: usize = 5usize;

/// HAVING predicate over the group key itself: NULL for the NULL group.
fn group_key_predicate(key: &str) -> String {
    match key {
        "category" => "category = 'c'".to_string(),
        other => format!("{other} = true"),
    }
}

fn plan_with(
    projections: Vec<&'static str>,
    base: Option<&str>,
    subject: &str,
    clause: OracleClause,
) -> OraclePlan {
    OraclePlan::new(projections, base, subject)
        .and_then(|plan| plan.with_clause(clause))
        .expect("constant oracle surface is supported")
}

fn call(function: AggregateFunction, argument: &'static str) -> AggregateCall {
    AggregateCall::new(function, argument).expect("constant aggregate call is supported")
}

pub fn deterministic_oracle_surface() -> Vec<OraclePlan> {
    use AggregateFunction::{Avg, Count, Max, Min, Sum};
    vec![
        OraclePlan::new(vec!["id", "value"], None, "value > 20").expect("valid plan"),
        OraclePlan::new(vec!["category", "active"], Some("id >= 2"), "active = true")
            .expect("valid plan"),
        OraclePlan::new(vec!["category", "value"], Some("id <= 7"), "category = 'c'")
            .expect("valid plan"),
        plan_with(
            vec!["value"],
            None,
            "active = true",
            OracleClause::Aggregate(call(Min, "value")),
        ),
        plan_with(
            vec!["id"],
            Some("id >= 2"),
            "category = 'c'",
            OracleClause::Aggregate(call(Max, "id")),
        ),
        plan_with(
            vec!["value"],
            None,
            "active = true",
            OracleClause::Aggregate(call(Sum, "value")),
        ),
        plan_with(
            vec!["id"],
            Some("id <= 7"),
            "value > 20",
            OracleClause::Aggregate(call(Count, COUNT_STAR)),
        ),
        plan_with(
            vec!["value"],
            None,
            "active = true",
            OracleClause::Aggregate(call(Avg, "value")),
        ),
        plan_with(
            vec!["category", "active"],
            None,
            "value > 20",
            OracleClause::Distinct,
        ),
        plan_with(
            vec!["category"],
            None,
            "active = true",
            OracleClause::GroupBy {
                key: "category",
                aggregate: call(Avg, "value"),
            },
        ),
        plan_with(
            vec!["active"],
            Some("id >= 2"),
            "category = 'c'",
            OracleClause::GroupBy {
                key: "active",
                aggregate: call(Count, "value"),
            },
        ),
        plan_with(
            vec!["category"],
            None,
            "category = 'c'",
            OracleClause::Having {
                key: "category",
                aggregate: call(Sum, "value"),
            },
        ),
        plan_with(
            vec!["active"],
            None,
            "SUM(value) > 40",
            OracleClause::Having {
                key: "active",
                aggregate: call(Count, COUNT_STAR),
            },
        ),
    ]
}

/// Build a generated plan from strategy indexes; every index is reduced
/// modulo its non-empty constant set.
#[allow(clippy::too_many_arguments)]
fn generated_plan(
    clause_kind: usize,
    projection_index: usize,
    subject_index: usize,
    base_index: usize,
    function_index: usize,
    argument_index: usize,
    key_index: usize,
    having_index: usize,
) -> OraclePlan {
    let (first, second) = PROJECTIONS[projection_index % PROJECTIONS.len()];
    let base = BASE_PREDICATES[base_index % BASE_PREDICATES.len()];
    let subject = SUBJECT_PREDICATES[subject_index % SUBJECT_PREDICATES.len()];
    let function = AggregateFunction::ALL[function_index % AggregateFunction::ALL.len()];
    let argument = if function == AggregateFunction::Count && argument_index % 3usize == 2usize {
        COUNT_STAR
    } else {
        AGGREGATE_ARGUMENTS[argument_index % AGGREGATE_ARGUMENTS.len()]
    };
    let aggregate = call(function, argument);
    let key = GROUP_KEYS[key_index % GROUP_KEYS.len()];
    match clause_kind % CLAUSE_KINDS {
        0 => plan_with(vec![first, second], base, subject, OracleClause::Where),
        1 => plan_with(
            vec![first],
            base,
            subject,
            OracleClause::Aggregate(aggregate),
        ),
        2 => plan_with(vec![first, second], base, subject, OracleClause::Distinct),
        3 => plan_with(
            vec![key],
            base,
            subject,
            OracleClause::GroupBy { key, aggregate },
        ),
        _ => {
            let having = match HAVING_PREDICATES.get(having_index % (HAVING_PREDICATES.len() + 1)) {
                Some(predicate) => (*predicate).to_string(),
                None => group_key_predicate(key),
            };
            plan_with(
                vec![key],
                base,
                &having,
                OracleClause::Having { key, aggregate },
            )
        }
    }
}

pub fn generated_oracle_strategy() -> impl proptest::strategy::Strategy<Value = OraclePlan> {
    use proptest::prelude::*;
    (
        0usize..CLAUSE_KINDS,
        0usize..PROJECTIONS.len(),
        0usize..SUBJECT_PREDICATES.len(),
        0usize..BASE_PREDICATES.len(),
        0usize..AggregateFunction::ALL.len(),
        0usize..3usize,
        0usize..GROUP_KEYS.len(),
        0usize..=HAVING_PREDICATES.len(),
    )
        .prop_map(
            |(clause, projection, subject, base, function, argument, key, having)| {
                generated_plan(
                    clause, projection, subject, base, function, argument, key, having,
                )
            },
        )
}

/// Per-feature pass and skip tallies across a run.
#[derive(Clone, Debug, Default)]
pub struct FeatureTally {
    pub passed: std::collections::BTreeMap<&'static str, usize>,
    pub skipped: Vec<OracleSkip>,
}

impl FeatureTally {
    pub fn record(&mut self, outcome: &SelfOracleOutcome) {
        match &outcome.skipped {
            Some(skip) => self.skipped.push(skip.clone()),
            None => {
                let count = self.passed.entry(outcome.feature).or_insert(0usize);
                *count = count.saturating_add(1usize);
            }
        }
    }

    pub fn skipped_counts(&self) -> std::collections::BTreeMap<&'static str, usize> {
        let mut counts = std::collections::BTreeMap::new();
        for skip in &self.skipped {
            let count = counts.entry(skip.feature).or_insert(0usize);
            *count = count.saturating_add(1usize);
        }
        counts
    }
}

/// Every TLP feature must have passed at least once; a skipped feature is
/// not a pass.
pub fn reconcile_tlp_features(tally: &FeatureTally) -> Result<(), String> {
    let never: Vec<&str> = TLP_FEATURES
        .iter()
        .copied()
        .filter(|feature| tally.passed.get(feature).copied().unwrap_or(0usize) == 0usize)
        .collect();
    if never.is_empty() {
        return Ok(());
    }
    let skipped = tally
        .skipped
        .iter()
        .map(|skip| format!("{}: {}", skip.feature, skip.reason))
        .collect::<Vec<_>>();
    Err(format!(
        "TLP features never passed: {}; skipped cases: {skipped:?}",
        never.join(", ")
    ))
}

#[derive(serde::Serialize)]
pub struct SelfOracleReceipt {
    pub seed: String,
    pub case_count: String,
    pub generated_query_count: usize,
    pub tlp_partition_count: usize,
    pub norec_variant_count: usize,
    pub bounds: GenerationBounds,
    pub tlp_feature_counts: std::collections::BTreeMap<&'static str, usize>,
    pub skipped_feature_counts: std::collections::BTreeMap<&'static str, usize>,
    pub divergences: Vec<String>,
}

pub fn render_self_oracle_receipt(receipt: &SelfOracleReceipt) -> String {
    serde_json::json!({
        "schema": RECEIPT_SCHEMA,
        "seed": receipt.seed,
        "case_count": receipt.case_count,
        "generated_query_count": receipt.generated_query_count,
        "tlp_partition_count": receipt.tlp_partition_count,
        "norec_variant_count": receipt.norec_variant_count,
        "bounds": receipt.bounds,
        "tlp_feature_counts": receipt.tlp_feature_counts,
        "skipped_feature_counts": receipt.skipped_feature_counts,
        "divergences": receipt.divergences,
    })
    .to_string()
}

pub fn validate_self_oracle_receipt(text: &str) -> Result<(), String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|error| format!("malformed receipt JSON: {error}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "malformed receipt: top level must be an object".to_string())?;
    for field in RECEIPT_REQUIRED_FIELDS {
        if !object.contains_key(field) {
            return Err(format!("receipt missing required field '{field}'"));
        }
    }
    if object.get("schema").and_then(serde_json::Value::as_str) != Some(RECEIPT_SCHEMA) {
        return Err(format!("receipt schema must be {RECEIPT_SCHEMA}"));
    }
    Ok(())
}
