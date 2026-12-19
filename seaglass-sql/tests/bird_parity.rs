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
        reason = "integration test binary name is cargo-controlled; the rail intentionally buffers whole result sets and sealed answer files before multiset comparison, helpers allocate Strings through external APIs, sorted actual-versus-expected row pairs read clearly at their call sites, fallible Result propagation replaces assertions in comparison helpers, and fixture location, strictness, and dialect adaptations are deliberate shell-boundary environment inputs"
    )
)]
//! BIRD-SQL dev california_schools engine-parity rail.
//!
//! Runs the curated gold-query set through the public Seaglass SQL engine on
//! Parquet-converted tables and compares results to answers sealed from
//! SQLite itself during fixture fetch (`fetch-bird-sql-dev`). Rows are
//! compared as sorted multisets because gold ORDER BY clauses may leave ties
//! in engine-specific order. Skips with an explicit diagnostic when fixtures
//! are absent unless SEAGLASS_BIRD_REQUIRE=1.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-bird-sql-dev
//!   CARGO_TARGET_DIR=$PWD/target RUSTC_WRAPPER= cargo test -p seaglass-sql \
//!     --test bird_parity -- --nocapture

use seaglass_sql::engine::SqlEngine;

const ENV_FIXTURE_DIR: &str = "SEAGLASS_BIRD_FIXTURE_DIR";
const ENV_REQUIRE_FIXTURES: &str = "SEAGLASS_BIRD_REQUIRE";
const REQUIRE_VALUE: &str = "1";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/bird-sql-dev";
const LIFECYCLE_MARKER_DIR: &str = ".cairn";
const TABLES_DIR_NAME: &str = "tables";
const ANSWERS_DIR_NAME: &str = "answers";

const TABLE_NAMES: [&str; 3] = ["frpm", "satscores", "schools"];
/// Curated supported gold query ids; mirrors fetch-bird-sql-dev's sealed set.
/// q30 is deferred: see tests/bird/SUPPORT_MATRIX.md.
const GOLD_QUERY_IDS: [u32; 13] = [1, 2, 3, 4, 5, 9, 14, 15, 16, 22, 29, 38, 40];
/// Deferred curated queries with the unsupported construct that blocks them.
const DEFERRED_QUERIES: [(&str, &str); 1] = [(
    "q30",
    "LIMIT 5 splits a three-way tie on SUM, so the gold answer is not unique",
)];

const REL_TOLERANCE: f64 = 0.000_000_001;
const ROUNDING_TOLERANCE_FLOOR: f64 = 0.000_001;
const ROUNDING_HALF_STEP: f64 = 0.51;
const TEN: f64 = 10.0;

fn main_result() -> Result<(), Box<dyn std::error::Error>> {
    let Some(repo_root) = find_repo_root() else {
        return Err("could not locate repository root (no .cairn ancestor)".into());
    };
    let Some(fixture_dir) = resolve_fixture_dir(&repo_root) else {
        return skip_or_require(&format!(
            "fixture cache missing (expected {} or ${ENV_FIXTURE_DIR}); \
             run: cargo run -p seaglass-script-tools --bin fetch-bird-sql-dev",
            repo_root.join(DEFAULT_CACHE_RELPATH).display()
        ));
    };

    let mut engine = seaglass_sql::engine::create_engine();
    register_tables(&mut engine, &fixture_dir)?;

    let mut failures = Vec::new();
    let mut matched = 0usize;
    for query_id in GOLD_QUERY_IDS {
        let answer_path = fixture_dir
            .join(ANSWERS_DIR_NAME)
            .join(format!("q{query_id}.json"));
        match run_gold_query(&mut engine, &answer_path) {
            Ok(rows_matched) => {
                matched += 1;
                println!("bird q{query_id}: PASS ({rows_matched} sealed rows matched)");
            }
            Err(reason) => failures.push(format!("q{query_id}: {reason}")),
        }
    }

    if failures.is_empty() {
        println!("bird parity rail: {matched} curated queries match sealed SQLite answers");
        for (query_id, reason) in DEFERRED_QUERIES {
            println!("bird {query_id}: DEFERRED ({reason})");
        }
        return Ok(());
    }
    Err(format!(
        "{} of {} curated queries failed:\n{}",
        failures.len(),
        GOLD_QUERY_IDS.len(),
        failures.join("\n")
    )
    .into())
}

#[test]
fn bird_gold_queries_match_sealed_sqlite_answers() -> Result<(), Box<dyn std::error::Error>> {
    main_result()
}

fn skip_or_require(reason: &str) -> Result<(), Box<dyn std::error::Error>> {
    let is_required = std::env::var(ENV_REQUIRE_FIXTURES).is_ok_and(|value| value == REQUIRE_VALUE);
    if is_required {
        return Err(reason.into());
    }
    println!("bird SKIP: {reason}");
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
    let default_dir = repo_root.join(DEFAULT_CACHE_RELPATH);
    default_dir.is_dir().then_some(default_dir)
}

fn register_tables(
    engine: &mut dyn SqlEngine,
    fixture_dir: &std::path::Path,
) -> Result<(), Box<dyn std::error::Error>> {
    for table_name in TABLE_NAMES {
        let path = fixture_dir
            .join(TABLES_DIR_NAME)
            .join(format!("{table_name}.parquet"));
        let bytes =
            std::fs::read(&path).map_err(|error| format!("read {}: {error}", path.display()))?;
        let dataframe = seaglass_data_io::parquet::read_parquet_bytes(
            &bytes,
            seaglass_data_io::parquet::ParquetReadOptions {},
        )
        .map_err(|error| format!("read parquet {}: {error}", path.display()))?;
        engine
            .register_table(table_name, &dataframe)
            .map_err(|error| format!("register table {table_name}: {error}"))?;
    }
    Ok(())
}

struct SealedAnswer {
    sql: String,
    rows: Vec<Vec<serde_json::Value>>,
}

fn parse_answer(answer_path: &std::path::Path) -> Result<SealedAnswer, String> {
    let bytes = std::fs::read(answer_path)
        .map_err(|error| format!("read {}: {error}", answer_path.display()))?;
    let value: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|error| format!("parse {}: {error}", answer_path.display()))?;
    let sql = value["sql"]
        .as_str()
        .ok_or_else(|| format!("{} missing sql", answer_path.display()))?
        .to_string();
    let rows = value["rows"]
        .as_array()
        .ok_or_else(|| format!("{} missing rows", answer_path.display()))?
        .iter()
        .map(|row| row.as_array().cloned().unwrap_or_default())
        .collect();
    Ok(SealedAnswer { sql, rows })
}

/// Applies the mechanical dialect adaptations recorded in tests/bird/SUPPORT_MATRIX.md.
fn adapt_gold_sql(sql: &str) -> String {
    sql.replace('`', "\"").replace("AS REAL", "AS DOUBLE")
}

fn run_gold_query(
    engine: &mut dyn SqlEngine,
    answer_path: &std::path::Path,
) -> Result<usize, String> {
    let answer = parse_answer(answer_path)?;
    let adapted = adapt_gold_sql(&answer.sql);
    let actual = engine
        .execute_sql(&adapted)
        .map_err(|error| format!("execute adapted sql: {error}"))?;
    let actual_rows = frame_to_rows(&actual)?;
    let expected_rows: Vec<Vec<String>> = answer
        .rows
        .iter()
        .map(|row| row.iter().map(json_cell_to_string).collect())
        .collect();
    if actual_rows.len() != expected_rows.len() {
        return Err(format!(
            "row count {} != sealed {}",
            actual_rows.len(),
            expected_rows.len()
        ));
    }

    let mut actual_sorted = actual_rows.clone();
    actual_sorted.sort();
    let mut expected_sorted = expected_rows.clone();
    expected_sorted.sort();
    for (row_index, (actual_row, expected_row)) in
        actual_sorted.iter().zip(expected_sorted.iter()).enumerate()
    {
        for (cell_index, (actual_cell, expected_cell)) in
            actual_row.iter().zip(expected_row.iter()).enumerate()
        {
            if !cells_match(actual_cell, expected_cell) {
                return Err(format!(
                    "sorted row {row_index} cell {cell_index}: '{actual_cell}' != '{expected_cell}'"
                ));
            }
        }
    }
    Ok(actual_rows.len())
}

fn json_cell_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Null => "null".to_string(),
        serde_json::Value::Bool(flag) => flag.to_string(),
        serde_json::Value::Number(number) => number.to_string(),
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn frame_to_rows(dataframe: &polars::prelude::DataFrame) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::with_capacity(dataframe.height());
    for row_index in 0..dataframe.height() {
        let row = dataframe
            .get_row(row_index)
            .map_err(|error| format!("extract row {row_index}: {error}"))?;
        rows.push(row.0.iter().map(anyvalue_to_string).collect());
    }
    Ok(rows)
}

fn anyvalue_to_string(value: &polars::prelude::AnyValue) -> String {
    match value {
        polars::prelude::AnyValue::String(text) => text.to_string(),
        polars::prelude::AnyValue::Int64(number) => number.to_string(),
        polars::prelude::AnyValue::Int128(number) => number.to_string(),
        polars::prelude::AnyValue::Int32(number) => number.to_string(),
        polars::prelude::AnyValue::UInt32(number) => number.to_string(),
        polars::prelude::AnyValue::UInt64(number) => number.to_string(),
        polars::prelude::AnyValue::UInt128(number) => number.to_string(),
        polars::prelude::AnyValue::Float64(number) => number.to_string(),
        polars::prelude::AnyValue::Float32(number) => number.to_string(),
        polars::prelude::AnyValue::Boolean(flag) => flag.to_string(),
        polars::prelude::AnyValue::Null => "null".to_string(),
        other => format!("{other}"),
    }
}

/// Shared numeric tolerance rules from the TPC-H comparison helpers.
fn cells_match(actual: &str, expected: &str) -> bool {
    let actual = actual.trim();
    let expected = expected.trim();
    match (actual.parse::<f64>(), expected.parse::<f64>()) {
        (Ok(actual_value), Ok(expected_value)) => {
            let decimals = decimal_places(expected);
            let rounding_tolerance = ROUNDING_HALF_STEP * TEN.powi(-(decimals as i32));
            let tolerance = ROUNDING_TOLERANCE_FLOOR.max(rounding_tolerance)
                + REL_TOLERANCE * expected_value.abs();
            (actual_value - expected_value).abs() <= tolerance
        }
        _ => actual == expected,
    }
}

fn decimal_places(token: &str) -> usize {
    match token.split_once('.') {
        Some((_, fraction)) => fraction.len(),
        None => 0,
    }
}
