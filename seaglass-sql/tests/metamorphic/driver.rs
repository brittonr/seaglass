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
    /// Seed of the plan's EET rewrites (random `p`, `p'`, `e'`, and rule
    /// choices); generated at test time.
    pub eet_seed: u64,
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
    pub eet_rule_counts: std::collections::BTreeMap<EetRule, usize>,
    pub skipped: Vec<RewriteSkip>,
}

/// A rewrite the run could not decide: the translator refused it, or EET
/// could not type the plan. Skips are reported and never count as applied.
#[derive(Clone, Debug, PartialEq)]
pub struct RewriteSkip {
    pub family: &'static str,
    pub reason: String,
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
    run_metamorphic_case_with(engine, plan, EetMutation::None)
}

/// One rewritten query and, for EET, the rules that produced it.
struct PendingRewrite {
    sql: String,
    eet_rules: std::collections::BTreeMap<EetRule, usize>,
}

/// Rewrites of `entry` for `plan`; EET runs several independently seeded
/// variants and records the plans it cannot type as skips.
fn pending_rewrites(
    entry: RewriteEntry,
    plan: &QueryPlan,
    sql: &str,
    eet_mutation: EetMutation,
    skipped: &mut Vec<RewriteSkip>,
) -> Vec<PendingRewrite> {
    if entry.family != Family::ExpressionEquivalence {
        return apply_rewrite(entry, plan, sql)
            .map(|sql| PendingRewrite {
                sql,
                eet_rules: std::collections::BTreeMap::new(),
            })
            .into_iter()
            .collect();
    }
    let bounds = EetBounds::default();
    let mut rewrites = Vec::new();
    for seed in eet_variant_seeds(plan.eet_seed) {
        match plan.to_sql_expression_equivalent(seed, &bounds, eet_mutation) {
            Ok(rewrite) => rewrites.push(PendingRewrite {
                sql: rewrite.sql,
                eet_rules: rewrite.rules,
            }),
            Err(EetInapplicable::Shape) => {}
            Err(EetInapplicable::Unsupported(reason)) => {
                skipped.push(RewriteSkip {
                    family: entry.family.name(),
                    reason,
                });
                break;
            }
        }
    }
    rewrites
}

/// `run_metamorphic_case` with a seeded EET mistranslation rendered into
/// the EET rewrites.
pub fn run_metamorphic_case_with(
    engine: &mut seaglass_sql::engine::WasmEngine,
    plan: &QueryPlan,
    eet_mutation: EetMutation,
) -> Result<CaseSummary, String> {
    let sql = plan.to_sql();
    let original_rows = execute_lines(engine, &sql)?;

    let mut applied_count = 0usize;
    let mut family_counts: Vec<(&'static str, usize)> = Family::ALL
        .iter()
        .map(|family| (family.name(), 0usize))
        .collect();
    let mut eet_rule_counts = std::collections::BTreeMap::new();
    let mut skipped = Vec::new();

    for entry in catalog() {
        // Join-only rewrites do not apply to single-table plans and vice versa.
        for rewrite in pending_rewrites(entry, plan, &sql, eet_mutation, &mut skipped) {
            let rewritten = rewrite.sql;
            let rewritten_rows = match execute_classified_lines(engine, &rewritten) {
                Ok(rows) => rows,
                Err(RewriteQueryError::Unsupported(reason)) => {
                    skipped.push(RewriteSkip {
                        family: entry.family.name(),
                        reason,
                    });
                    continue;
                }
                Err(RewriteQueryError::Failed(message)) => {
                    return Err(format!(
                        "family {}: rewritten query failed: {message}\noriginal SQL: {sql}",
                        entry.family.name()
                    ))
                }
            };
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
            applied_count += 1;
            if let Some(total) = family_counts
                .iter_mut()
                .find(|(name, _)| *name == entry.family.name())
            {
                total.1 += 1;
            }
            for (rule, count) in rewrite.eet_rules {
                let total = eet_rule_counts.entry(rule).or_insert(0usize);
                *total = total.saturating_add(count);
            }
        }
    }
    Ok(CaseSummary {
        applied_count,
        family_counts,
        eet_rule_counts,
        skipped,
    })
}

/// Reconciliation invariant: every EET rule of Table 2 must have fired in a
/// rewrite that executed and matched.
pub fn reconcile_eet_rules_exercised(summaries: &[CaseSummary]) -> Result<(), String> {
    let never: Vec<&str> = EetRule::ALL
        .iter()
        .filter(|rule| {
            summaries.iter().all(|summary| {
                summary.eet_rule_counts.get(rule).copied().unwrap_or(0usize) == 0usize
            })
        })
        .map(|rule| rule.name())
        .collect();
    if never.is_empty() {
        return Ok(());
    }
    Err(format!(
        "reconciliation failed: EET rules never exercised: {}",
        never.join(", ")
    ))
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
        Family::ExpressionEquivalence => plan
            .to_sql_expression_equivalent(plan.eet_seed, &EetBounds::default(), EetMutation::None)
            .ok()
            .map(|rewrite| rewrite.sql),
        _ => {
            if plan.has_join() {
                return None;
            }
            entry.apply(sql)
        }
    }
}

/// Why a rewritten query did not produce rows.
#[derive(Debug)]
pub enum RewriteQueryError {
    /// The translator refused a construct it does not support; the rewrite
    /// is reported as skipped, never as applied.
    Unsupported(String),
    /// Any other failure, which fails the run.
    Failed(String),
}

fn execute_classified_lines(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<Vec<String>, RewriteQueryError> {
    use seaglass_sql::error::ExpressionError;
    let dataframe = engine.execute_sql(sql).map_err(|error| match error {
        ExpressionError::UnsupportedOperation(_)
        | ExpressionError::UnsupportedType(_)
        | ExpressionError::FeatureNotSupported(_) => {
            RewriteQueryError::Unsupported(format!("{sql:?}: {error}"))
        }
        other => RewriteQueryError::Failed(format!("execute {sql:?}: {other}")),
    })?;
    let mut lines = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        let row = dataframe.get_row(row_index).map_err(|error| {
            RewriteQueryError::Failed(format!("extract row {row_index}: {error}"))
        })?;
        let cells: Vec<String> = row.0.iter().map(render_cell).collect();
        lines.push(cells.join(" | "));
    }
    Ok(lines)
}

fn execute_lines(
    engine: &mut seaglass_sql::engine::WasmEngine,
    sql: &str,
) -> Result<Vec<String>, String> {
    execute_classified_lines(engine, sql).map_err(|error| match error {
        RewriteQueryError::Unsupported(message) => format!("unsupported: {message}"),
        RewriteQueryError::Failed(message) => message,
    })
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
            eet_seed: 0x4545_5401u64,
        },
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["id", "salary"],
            predicate: Some("salary >= 100".to_string()),
            order_by: Some("salary"),
            join: None,
            eet_seed: 0x4545_5402u64,
        },
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["id", "dept"],
            predicate: Some("active = true OR salary > 130".to_string()),
            order_by: None,
            join: None,
            eet_seed: 0x4545_5403u64,
        },
        QueryPlan {
            table: FIXTURE_EMP,
            projections: vec!["budget", "salary"],
            predicate: None,
            order_by: Some("salary"),
            join: Some((FIXTURE_EMP, FIXTURE_DEPT, "1 = 1".to_string())),
            eet_seed: 0x4545_5404u64,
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
    (predicate, order_by, proj_start, any::<u64>()).prop_map(
        |(predicate, order_by, proj_start, eet_seed)| {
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
                eet_seed,
            }
        },
    )
}

/// Deterministic receipt payload recorded per run.
pub struct ReceiptData {
    pub seed: String,
    pub case_count: String,
    pub generated_query_count: usize,
    pub applied_rewrite_count: usize,
    pub family_counts: Vec<(&'static str, usize)>,
    pub eet_rule_counts: Vec<(&'static str, usize)>,
    pub skipped_counts: Vec<(&'static str, usize)>,
}

fn counts_object(counts: &[(&'static str, usize)]) -> serde_json::Map<String, serde_json::Value> {
    counts
        .iter()
        .map(|(name, count)| ((*name).to_string(), serde_json::json!(count)))
        .collect()
}

/// Render the deterministic JSON receipt. Contains no timestamps so two runs
/// under the same seed produce byte-identical receipts.
pub fn render_receipt(data: &ReceiptData) -> String {
    let families = counts_object(&data.family_counts);
    serde_json::json!({
        "schema": RECEIPT_SCHEMA,
        "seed": data.seed,
        "case_count": data.case_count,
        "generated_query_count": data.generated_query_count,
        "applied_rewrite_count": data.applied_rewrite_count,
        "families": families,
        "eet_rules": counts_object(&data.eet_rule_counts),
        "skipped": counts_object(&data.skipped_counts),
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
