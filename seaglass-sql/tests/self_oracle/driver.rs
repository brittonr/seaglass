use polars::prelude::{Column, DataFrame, NamedFrom, Series};

const FIXTURE_TABLE: &str = "facts";
const MAX_FIXTURE_ROWS: usize = 8usize;
const MAX_FIXTURE_TABLES: usize = 1usize;
const MAX_PREDICATE_DEPTH: usize = 3usize;

#[derive(Clone, Debug, PartialEq)]
pub struct OraclePlan {
    pub projections: Vec<&'static str>,
    pub base_predicate: Option<String>,
    pub subject_predicate: String,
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
        })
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

pub fn register_self_oracle_fixture(
    engine: &mut seaglass_sql::engine::WasmEngine,
) -> Result<(), String> {
    let id = Series::new("id".into(), vec![1i64, 2, 3, 4, 5, 6, 7, 8]);
    let value = Series::new(
        "value".into(),
        vec![
            Some(10i64),
            Some(10),
            Some(20),
            Some(30),
            None,
            Some(40),
            Some(40),
            Some(50),
        ],
    );
    let category = Series::new(
        "category".into(),
        vec![
            Some("a"),
            Some("a"),
            Some("b"),
            Some("b"),
            Some("c"),
            Some("c"),
            Some("c"),
            None,
        ],
    );
    let active = Series::new(
        "active".into(),
        vec![
            Some(true),
            Some(false),
            None,
            Some(true),
            Some(false),
            None,
            Some(true),
            Some(true),
        ],
    );
    let frame = DataFrame::new(
        MAX_FIXTURE_ROWS,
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

pub fn execute_oracle_rows(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<Vec<Vec<String>>, String> {
    let frame = engine
        .execute_sql(sql)
        .map_err(|error| format!("execute {sql:?}: {error}"))?;
    let mut rows = Vec::with_capacity(frame.height());
    for row_index in 0..frame.height() {
        let row = frame
            .get_row(row_index)
            .map_err(|error| format!("extract row {row_index}: {error}"))?;
        rows.push(
            row.0
                .iter()
                .map(|value| match value {
                    polars::prelude::AnyValue::Null => "NULL".to_string(),
                    other => format!("{other}"),
                })
                .collect(),
        );
    }
    Ok(rows)
}

pub fn multisets_match(left: &[Vec<String>], right: &[Vec<String>]) -> bool {
    seaglass_sql::oracle_support::row_multisets_match(left, right)
}

pub struct SelfOracleOutcome {
    pub tlp_partitions: usize,
    pub norec_variants: usize,
}

pub fn run_self_oracle_case(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &OraclePlan,
) -> Result<SelfOracleOutcome, String> {
    let tlp = run_tlp_case(engine, plan, TlpMutation::None)?;
    let norec = run_norec_case(engine, plan, NorecMutation::None)?;
    Ok(SelfOracleOutcome {
        tlp_partitions: tlp.partition_count,
        norec_variants: norec.variant_count,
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

pub fn deterministic_oracle_surface() -> Vec<OraclePlan> {
    vec![
        OraclePlan::new(vec!["id", "value"], None, "value > 20").expect("valid plan"),
        OraclePlan::new(vec!["category", "active"], Some("id >= 2"), "active = true")
            .expect("valid plan"),
        OraclePlan::new(vec!["category", "value"], Some("id <= 7"), "category = 'c'")
            .expect("valid plan"),
    ]
}

pub fn generated_oracle_strategy() -> impl proptest::strategy::Strategy<Value = OraclePlan> {
    use proptest::prelude::*;
    (
        0usize..PROJECTIONS.len(),
        0usize..SUBJECT_PREDICATES.len(),
        0usize..BASE_PREDICATES.len(),
    )
        .prop_map(|(projection_index, subject_index, base_index)| {
            let (first, second) = PROJECTIONS[projection_index];
            OraclePlan::new(
                vec![first, second],
                BASE_PREDICATES[base_index],
                SUBJECT_PREDICATES[subject_index],
            )
            .expect("constant generated surface is supported")
        })
}

#[derive(serde::Serialize)]
pub struct SelfOracleReceipt {
    pub seed: String,
    pub case_count: String,
    pub generated_query_count: usize,
    pub tlp_partition_count: usize,
    pub norec_variant_count: usize,
    pub bounds: GenerationBounds,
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
