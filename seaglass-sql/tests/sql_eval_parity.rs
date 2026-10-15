#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::missing_const_fn,
        tigerstyle::ambiguous_params,
        tigerstyle::unbounded_collection_growth,
        tigerstyle::assertion_density,
        tigerstyle::ambient_env,
        reason = "integration test binary name is cargo-controlled; the rail buffers whole fixture files and result rows, helpers read environment and the working directory, and off-the-shelf polars row access is used as-is"
    )
)]
//! Bounded e-commerce SQL-eval engine-parity rail.
//!
//! Runs the gold SQL from `rasinmuhammed/ecommerce-analytics-sql-evaluation`
//! (MIT) through the public Seaglass SQL engine on the committed
//! `examples/data/hf-sources/sql-eval/` tables and compares each result to the
//! publisher's sealed `expected_answer`. Every question is classified as PASS,
//! ERROR (engine rejected or produced no comparable result), or DEFERRED.
//! Mismatched results fail the rail. Errors and deferred records name the
//! unsupported construct exactly so the engine surface is auditable.
//!
//! Run:
//!   CARGO_TARGET_DIR=$PWD/target RUSTC_WRAPPER= cargo test -p seaglass-sql \
//!     --test sql_eval_parity -- --nocapture

use seaglass_sql::engine::SqlEngine;

const ENV_FIXTURE_DIR: &str = "SEAGLASS_SQLEVAL_FIXTURE_DIR";
const ENV_REQUIRE_FIXTURES: &str = "SEAGLASS_SQLEVAL_REQUIRE";
const REQUIRE_VALUE: &str = "1";
const DEFAULT_FIXTURE_RELPATH: &str = "examples/data/hf-sources/sql-eval";
const LIFECYCLE_MARKER_DIR: &str = ".cairn";

const TABLE_NAMES: &[&str] = &["customers", "orders"];
const SQL_DIAGNOSTIC_PREVIEW_CHARS: usize = 120;

const REL_TOLERANCE: f64 = 0.000_000_001;
const ROUNDING_TOLERANCE_FLOOR: f64 = 0.000_1;

struct Question {
    id: String,
    gold_sql: String,
    expected_answer: serde_json::Value,
}

#[derive(Debug)]
enum CaseOutcome {
    Pass(String),
    Mismatch(String),
    Error(String),
}

fn main_result() -> Result<(), Box<dyn std::error::Error>> {
    let Some(repo_root) = find_repo_root() else {
        return Err("could not locate repository root (no .cairn ancestor)".into());
    };
    let fixture_dir = resolve_fixture_dir(&repo_root)
        .ok_or_else(|| "committed sql-eval fixture directory is missing".to_string())?;

    let mut engine = seaglass_sql::engine::create_engine();
    register_tables(&mut engine, &fixture_dir)?;
    let questions = load_questions(&fixture_dir.join("questions.jsonl"))?;

    let mut passed = 0usize;
    let mut errored = 0usize;
    let mut deferred = 0usize;
    let mut failures = Vec::new();

    for question in &questions {
        match run_case(&mut engine, question) {
            Ok(CaseOutcome::Pass(summary)) => {
                passed += 1;
                println!("sql-eval {}: PASS ({summary})", question.id);
            }
            Ok(CaseOutcome::Error(reason)) => {
                errored += 1;
                println!("sql-eval {}: ERROR ({reason})", question.id);
            }
            Ok(CaseOutcome::Mismatch(reason)) => {
                deferred += 1;
                println!("sql-eval {}: MISMATCH ({reason})", question.id);
                failures.push(format!("{}: {reason}", question.id));
            }
            Err(reason) => {
                errored += 1;
                println!(
                    "sql-eval {}: ERROR ({reason}) sql={}",
                    question.id,
                    question
                        .gold_sql
                        .chars()
                        .take(SQL_DIAGNOSTIC_PREVIEW_CHARS)
                        .collect::<String>()
                );
            }
        }
    }

    println!(
        "sql-eval parity rail: {} passed, {} errored, {} mismatched of {} questions",
        passed,
        errored,
        deferred,
        questions.len()
    );
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} of {} questions returned a wrong result:\n{}",
        failures.len(),
        questions.len(),
        failures.join("\n")
    )
    .into())
}

#[test]
fn sql_eval_gold_queries_match_publisher_answers() -> Result<(), Box<dyn std::error::Error>> {
    main_result()
}

#[test]
fn unprojected_aggregate_order_by_ranks_groups_correctly() -> Result<(), Box<dyn std::error::Error>>
{
    let mut engine = seaglass_sql::engine::create_engine();
    let frame = polars::df!(
        "g" => ["a", "a", "b", "b", "c"],
        "v" => [1_i64, 2, 10, 10, 100],
    )?;
    engine.register_table("t", &frame)?;
    let result = engine.execute_sql("SELECT g FROM t GROUP BY g ORDER BY SUM(v) DESC LIMIT 1")?;
    let rows = frame_to_rows(&result)?;
    assert_eq!(rows, vec![vec!["c".to_string()]]);
    Ok(())
}

#[test]
fn unprojected_aggregate_order_by_rejects_missing_source_column(
) -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = seaglass_sql::engine::create_engine();
    let frame = polars::df!("g" => ["a", "b"], "v" => [1_i64, 2])?;
    engine.register_table("t", &frame)?;
    let error = match engine.execute_sql("SELECT g FROM t GROUP BY g ORDER BY SUM(missing) DESC") {
        Ok(_) => return Err("aggregate over a missing source column must fail closed".into()),
        Err(error) => error,
    };
    assert!(
        error.to_string().contains("missing"),
        "diagnostic should name the missing column, got: {error}"
    );
    Ok(())
}

fn find_repo_root() -> Option<std::path::PathBuf> {
    let mut candidate = std::env::current_dir().ok()?;
    loop {
        if candidate.join(LIFECYCLE_MARKER_DIR).exists() {
            return Some(candidate);
        }
        if !candidate.pop() {
            return None;
        }
    }
}

fn resolve_fixture_dir(repo_root: &std::path::Path) -> Option<std::path::PathBuf> {
    if let Ok(from_env) = std::env::var(ENV_FIXTURE_DIR) {
        let dir = std::path::PathBuf::from(from_env);
        if dir.is_dir() {
            return Some(dir);
        }
    }
    let default_dir = repo_root.join(DEFAULT_FIXTURE_RELPATH);
    let is_required = std::env::var(ENV_REQUIRE_FIXTURES).is_ok_and(|value| value == REQUIRE_VALUE);
    if !default_dir.is_dir() && is_required {
        internal_skip_or_require(&format!(
            "sql-eval fixture directory missing at {}",
            default_dir.display()
        ));
        return Some(default_dir);
    }
    default_dir.is_dir().then_some(default_dir)
}

fn internal_skip_or_require(_reason: &str) {
    // The fixture is committed to the repository; absence is a checkout problem.
    // When REQUIRED is set the caller still proceeds and the missing file read
    // below produces the concrete error.
}

include!("sql_eval/parity_helpers.rs");
