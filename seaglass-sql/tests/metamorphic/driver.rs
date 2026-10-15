/// Metamorphic driver: fixture registration, structured query generation,
/// rewrite execution with multiset comparison, reconciliation, and receipts.

const FIXTURE_EMP: &str = "emp";
const FIXTURE_DEPT: &str = "dept";

/// A generated query plan: the pieces are kept structured so the generator
/// controls every textual shape the catalog must handle.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryPlan {
    pub table: &'static str,
    pub projections: Vec<&'static str>,
    pub predicate: Option<String>,
    pub order_by: Option<&'static str>,
    /// (left, right, on-condition) for join shapes.
    pub join: Option<(&'static str, &'static str, String)>,
}

impl QueryPlan {
    pub fn to_sql(&self) -> String {
        let mut sql = format!("SELECT {} FROM {}", self.projections.join(", "), self.table);
        if let Some((left, right, condition)) = &self.join {
            sql = format!(
                "SELECT {} FROM {} JOIN {} ON {}",
                self.projections.join(", "),
                left,
                right,
                condition
            );
        }
        if let Some(predicate) = &self.predicate {
            sql.push_str(" WHERE ");
            sql.push_str(predicate);
        }
        if let Some(order_by) = self.order_by {
            sql.push_str(" ORDER BY ");
            sql.push_str(order_by);
        }
        sql
    }

    /// Deliberately non-equivalent counterpart of the join swap: turning the
    /// inner join into a LEFT JOIN makes operand order significant.
    pub fn to_sql_join_swapped(&self) -> Option<String> {
        let (left, right, condition) = self.join.as_ref()?;
        let mut sql = format!(
            "SELECT {} FROM {} JOIN {} ON {}",
            self.projections.join(", "),
            right,
            left,
            condition
        );
        if let Some(order_by) = self.order_by {
            sql.push_str(" ORDER BY ");
            sql.push_str(order_by);
        }
        Some(sql)
    }

    pub fn to_sql_join_swapped_outer(&self) -> Option<String> {
        // Swapped operands plus a contradictory condition: the result must be
        // empty, proving the comparator actually observes the rewritten form.
        let (left, right, _condition) = self.join.as_ref()?;
        let mut sql = format!(
            "SELECT {} FROM {} JOIN {} ON 1 = 0",
            self.projections.join(", "),
            right,
            left
        );
        if let Some(order_by) = self.order_by {
            sql.push_str(" ORDER BY ");
            sql.push_str(order_by);
        }
        Some(sql)
    }

    pub fn has_join(&self) -> bool {
        self.join.is_some()
    }
}

pub struct CaseSummary {
    pub applied_count: usize,
    pub family_counts: Vec<(&'static str, usize)>,
}

/// Register the deterministic in-memory fixtures used by every plan.
pub fn register_fixture_tables(
    engine: &mut seaglass_sql::engine::WasmEngine,
) -> Result<(), String> {
    let emp_id = Series::new("id".into(), vec![1i64, 2, 3, 4, 5, 6, 7, 8]);
    let emp_dept = Series::new(
        "dept".into(),
        vec![
            Some("eng"),
            Some("eng"),
            Some("ops"),
            Some("ops"),
            None,
            Some("eng"),
            Some("sales"),
            None,
        ],
    );
    let emp_salary = Series::new(
        "salary".into(),
        vec![100i64, 140, 90, 120, 200, 140, 80, 110],
    );
    let emp_active = Series::new(
        "active".into(),
        vec![
            Some(true),
            Some(false),
            Some(true),
            None,
            Some(true),
            Some(false),
            None,
            Some(true),
        ],
    );
    let emp = DataFrame::new(
        8usize,
        vec![
            Column::from(emp_id),
            Column::from(emp_dept),
            Column::from(emp_salary),
            Column::from(emp_active),
        ],
    )
    .map_err(|error| format!("build {FIXTURE_EMP}: {error}"))?;
    engine
        .register_table(FIXTURE_EMP, &emp)
        .map_err(|error| format!("register {FIXTURE_EMP}: {error}"))?;

    let dept_id = Series::new("id".into(), vec![1i64, 2, 3]);
    let dept_name = Series::new("name".into(), vec!["eng", "ops", "sales"]);
    let dept_budget = Series::new("budget".into(), vec![500i64, 400, 300]);
    let dept = DataFrame::new(
        3usize,
        vec![
            Column::from(dept_id),
            Column::from(dept_name),
            Column::from(dept_budget),
        ],
    )
    .map_err(|error| format!("build {FIXTURE_DEPT}: {error}"))?;
    engine
        .register_table(FIXTURE_DEPT, &dept)
        .map_err(|error| format!("register {FIXTURE_DEPT}: {error}"))?;
    Ok(())
}

use polars::prelude::{Column, DataFrame, NamedFrom, Series};

/// Run one plan through every applicable catalog entry and compare multisets.
/// Returns Err naming the family and query on divergence.
pub fn run_metamorphic_case(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &QueryPlan,
) -> Result<CaseSummary, String> {
    let sql = plan.to_sql();
    let original_rows = execute_lines(engine, &sql)?;

    let mut applied_count = 0usize;
    let mut family_counts: Vec<(&'static str, usize)> = Family::ALL
        .iter()
        .map(|family| (family.name(), 0usize))
        .collect();

    for entry in catalog() {
        // Join-only rewrites do not apply to single-table plans and vice versa.
        let Some(rewritten) = apply_rewrite(entry, plan, &sql) else {
            continue;
        };
        applied_count += 1;
        if let Some(total) = family_counts
            .iter_mut()
            .find(|(name, _)| *name == entry.family.name())
        {
            total.1 += 1;
        }

        let rewritten_rows = execute_lines(engine, &rewritten)?;
        // Only the rewritten side is un-permuted; the original keeps its
        // natural column order.
        let left = original_rows.clone();
        let right = permute_rows(rewritten_rows.clone(), entry.column_permutation());
        if !seaglass_sql::oracle_support::line_multisets_match(&left, &right) {
            return Err(format!(
                "family {}: original {:?} vs rewritten {:?} diverged\noriginal SQL: {sql}\nrewritten SQL: {rewritten}",
                entry.family.name(),
                original_rows,
                rewritten_rows
            ));
        }
    }
    Ok(CaseSummary {
        applied_count,
        family_counts,
    })
}

/// Reconciliation invariant: every catalog family must have been exercised.
pub fn reconcile_families_exercised(summaries: &[CaseSummary]) -> Result<(), String> {
    let mut totals: Vec<(&'static str, usize)> = Family::ALL
        .iter()
        .map(|family| (family.name(), 0usize))
        .collect();
    for summary in summaries {
        for (name, count) in &summary.family_counts {
            let total = totals
                .iter_mut()
                .find(|(entry_name, _)| entry_name == name)
                .expect("family counts come from the closed catalog");
            total.1 = total.1.saturating_add(*count);
        }
    }
    let never: Vec<&str> = totals
        .iter()
        .filter(|(_, count)| *count == 0usize)
        .map(|(name, _)| *name)
        .collect();
    if never.is_empty() {
        return Ok(());
    }
    Err(format!(
        "reconciliation failed: catalog entries never exercised: {}",
        never.join(", ")
    ))
}

/// Apply one catalog entry to a plan. Join-operand swaps compose from the
/// structured plan because the engine cannot resolve a textual operand swap
/// (clause references scope to a single join operand); all other families are
/// textual and stay on single-table shapes.
pub fn apply_rewrite(entry: RewriteEntry, plan: &QueryPlan, sql: &str) -> Option<String> {
    match entry.family {
        Family::JoinOperandSwap => {
            if plan.has_join() {
                plan.to_sql_join_swapped()
            } else {
                None
            }
        }
        _ => {
            if plan.has_join() {
                return None;
            }
            entry.apply(sql)
        }
    }
}

fn execute_lines(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<Vec<String>, String> {
    let dataframe = engine
        .execute_sql(sql)
        .map_err(|error| format!("execute {sql:?}: {error}"))?;
    let mut lines = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        let row = dataframe
            .get_row(row_index)
            .map_err(|error| format!("extract row {row_index}: {error}"))?;
        let cells: Vec<String> = row.0.iter().map(render_cell).collect();
        lines.push(cells.join(" | "));
    }
    Ok(lines)
}

fn render_cell(value: &polars::prelude::AnyValue) -> String {
    match value {
        polars::prelude::AnyValue::Null => "NULL".to_string(),
        other => format!("{other}"),
    }
}

fn permute_rows(rows: Vec<String>, permutation: Option<(usize, usize)>) -> Vec<String> {
    const CELL_SEPARATOR: &str = " | ";
    match permutation {
        None => rows,
        Some((first, second)) => rows
            .into_iter()
            .map(|line| {
                let cells: Vec<&str> = line.split(CELL_SEPARATOR).collect();
                if first < cells.len() && second < cells.len() {
                    let mut swapped = cells.to_vec();
                    swapped.swap(first, second);
                    swapped.join(CELL_SEPARATOR)
                } else {
                    line
                }
            })
            .collect(),
    }
}

/// Deterministic always-on surface covering every family and both shapes.
pub fn deterministic_surface() -> Vec<QueryPlan> {
    vec![
        QueryPlan {
            table: FIXTURE_DEPT,
            projections: vec!["name", "budget"],
            predicate: Some("budget > 300 AND id <= 3".to_string()),
            order_by: Some("budget"),
            join: None,
        },
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["id", "salary"],
            predicate: Some("salary >= 100".to_string()),
            order_by: Some("salary"),
            join: None,
        },
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["id", "dept"],
            predicate: Some("active = true OR salary > 130".to_string()),
            order_by: None,
            join: None,
        },
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["budget", "salary"],
            predicate: None,
            order_by: Some("salary"),
            join: Some((FIXTURE_EMP, FIXTURE_DEPT, "1 = 1".to_string())),
        },
    ]
}

const SINGLE_TABLE_PROJECTIONS: [&str; 4] = ["id", "dept", "salary", "active"];
const CONJUNCT_PREDICATES: [&str; 4] = [
    "salary > 100 AND id <= 4",
    "dept IS NOT NULL AND active = true",
    "salary >= 90 AND salary <= 150",
    "id >= 2 AND dept = 'eng'",
];
const DISJUNCT_PREDICATES: [&str; 2] = [
    "active = true OR salary > 130",
    "dept = 'ops' OR active = false",
];
const ORDERABLE_COLUMNS: [&str; 3] = ["id", "salary", "dept"];

/// Bounded generated query surface: single-table plans over the emp fixture.
pub fn generated_query_strategy() -> impl proptest::strategy::Strategy<Value = QueryPlan> {
    use proptest::prelude::*;
    let predicate = prop_oneof![
        Just(None),
        proptest::sample::select(CONJUNCT_PREDICATES.to_vec()).prop_map(Some),
        proptest::sample::select(DISJUNCT_PREDICATES.to_vec()).prop_map(Some),
    ];
    let order_by = proptest::option::of(proptest::sample::select(ORDERABLE_COLUMNS.to_vec()));
    let proj_start = 0usize..SINGLE_TABLE_PROJECTIONS.len();
    (predicate, order_by, proj_start).prop_map(|(predicate, order_by, proj_start)| {
        let second = (proj_start + 1usize) % SINGLE_TABLE_PROJECTIONS.len();
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec![
                SINGLE_TABLE_PROJECTIONS[proj_start],
                SINGLE_TABLE_PROJECTIONS[second],
            ],
            predicate: predicate.map(str::to_string),
            order_by,
            join: None,
        }
    })
}

/// Deterministic receipt payload recorded per run.
pub struct ReceiptData {
    pub seed: String,
    pub case_count: String,
    pub generated_query_count: usize,
    pub applied_rewrite_count: usize,
    pub family_counts: Vec<(&'static str, usize)>,
}

/// Render the deterministic JSON receipt. Contains no timestamps so two runs
/// under the same seed produce byte-identical receipts.
pub fn render_receipt(data: &ReceiptData) -> String {
    let families: serde_json::Map<String, serde_json::Value> = data
        .family_counts
        .iter()
        .map(|(name, count)| ((*name).to_string(), serde_json::json!(count)))
        .collect();
    serde_json::json!({
        "schema": RECEIPT_SCHEMA,
        "seed": data.seed,
        "case_count": data.case_count,
        "generated_query_count": data.generated_query_count,
        "applied_rewrite_count": data.applied_rewrite_count,
        "families": families,
    })
    .to_string()
}

/// Fail closed on a malformed or incomplete receipt, naming the problem.
pub fn validate_receipt(text: &str) -> Result<(), String> {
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
    let schema = object
        .get("schema")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    if schema != RECEIPT_SCHEMA {
        return Err(format!(
            "receipt schema {schema:?} does not match {RECEIPT_SCHEMA:?}"
        ));
    }
    Ok(())
}
