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
        reason = "integration test binary name is cargo-controlled; the rail intentionally buffers whole query results and fixed-width answer files before row-by-row comparison, its helpers allocate Strings through external APIs, positional actual-versus-expected token pairs read clearly at their call sites, fallible Result propagation replaces assertions in comparison helpers, and fixture location, strictness, and sample-output overrides are deliberate shell-boundary environment inputs"
    )
)]
//! TPC-H scale-1 SQL correctness rail.
//!
//! Loads the pinned fixture cache, registers the eight TPC-H tables, and
//! runs all 22 adapted queries through the public SQL engine. Compares
//! 21 against pinned HF answers and q17 against the TPC-H v2.17.2
//! qualification sample. Skips with an explicit
//! diagnostic when fixtures are absent unless SEAGLASS_TPCH_REQUIRE=1.
//!
//! Run:
//!   cargo run -p seaglass-script-tools --bin fetch-tpch-scale1
//!   CARGO_TARGET_DIR=$PWD/target RUSTC_WRAPPER= cargo test -p seaglass-sql \
//!     --test tpch_correctness -- --nocapture

use seaglass_sql::engine::SqlEngine;

const ENV_FIXTURE_DIR: &str = "SEAGLASS_TPCH_FIXTURE_DIR";
const ENV_REQUIRE_FIXTURES: &str = "SEAGLASS_TPCH_REQUIRE";
const REQUIRE_VALUE: &str = "1";
const ENV_WRITE_SAMPLES_DIR: &str = "SEAGLASS_TPCH_WRITE_SAMPLES_DIR";
const DEFAULT_CACHE_RELPATH: &str = "target/benchmark-data/tpch-sf1";
const LIFECYCLE_MARKER_DIR: &str = ".cairn";

const TABLES_DIR_NAME: &str = "tables";
const ANSWERS_DIR_NAME: &str = "answers";

/// (table name, parquet file name) pairs registered with the SQL engine.
const TABLE_FILES: [(&str, &str); 8] = [
    ("customer", "customer.parquet"),
    ("lineitem", "lineitem.parquet"),
    ("nation", "nation.parquet"),
    ("orders", "orders.parquet"),
    ("part", "part.parquet"),
    ("partsupp", "partsupp.parquet"),
    ("region", "region.parquet"),
    ("supplier", "supplier.parquet"),
];

include!("tpch/queries.rs");
include!("tpch/differential.rs");
include!("tpch/differential_tests.rs");
include!("tpch/compare.rs");

fn main_result() -> Result<(), Box<dyn std::error::Error>> {
    let Some(repo_root) = find_repo_root() else {
        return Err("could not locate repository root (no .cairn ancestor)".into());
    };
    let Some(fixture_dir) = resolve_fixture_dir(&repo_root) else {
        return skip_or_require(&format!(
            "fixture cache missing (expected {} or ${ENV_FIXTURE_DIR}); \
             run: cargo run -p seaglass-script-tools --bin fetch-tpch-scale1",
            repo_root.join(DEFAULT_CACHE_RELPATH).display()
        ));
    };

    let mut engine = seaglass_sql::engine::create_engine();
    register_tables(&mut engine, &fixture_dir)?;
    write_samples_if_requested(&fixture_dir)?;

    let mut failures = Vec::new();
    for (query_id, sql) in SUPPORTED_QUERIES {
        let answer_path = answer_path_for_query(&repo_root, &fixture_dir, query_id)?;
        match run_supported_query(&mut engine, sql, query_id, &answer_path) {
            Ok(summary) => {
                println!("tpch {query_id}: PASS ({summary})");
            }
            Err(reason) => failures.push(format!("{query_id}: {reason}")),
        }
    }

    if failures.is_empty() {
        println!(
            "tpch correctness rail: {} supported queries matched reference answers",
            SUPPORTED_QUERIES.len()
        );
        return Ok(());
    }
    Err(format!(
        "{} of {} supported queries failed:\n{}",
        failures.len(),
        SUPPORTED_QUERIES.len(),
        failures.join("\n")
    )
    .into())
}

#[test]
fn tpch_supported_queries_match_reference_answers() -> Result<(), Box<dyn std::error::Error>> {
    main_result()
}

/// Keeps a second, independently computed numeric oracle for q17's inputs.
/// The main correctness rail validates q17 against TPC-H v2.17.2 §2.4.17.4–5.
#[test]
fn tpch_q17_matches_independent_pinned_data_reference(
) -> Result<(), Box<dyn std::error::Error>> {
    let repo_root = find_repo_root().ok_or("could not locate repository root")?;
    let Some(fixture_dir) = resolve_fixture_dir(&repo_root) else {
        return skip_or_require("q17 independent reference requires the pinned TPC-H fixture");
    };
    let mut engine = seaglass_sql::engine::create_engine();
    register_tables(&mut engine, &fixture_dir)?;
    let actual = engine.execute_sql(Q17_INDEPENDENT_SQL)?;
    let expected_headers = ["matched_lines", "extendedprice_sum", "avg_yearly"];
    if actual.get_column_names() != expected_headers {
        return Err(format!(
            "q17 independent-reference column order {:?} != {expected_headers:?}",
            actual.get_column_names()
        )
        .into());
    }
    let rows = frame_to_rows(&actual)?;
    if rows.len() != 1 {
        return Err(format!("q17 independent-reference row count {} != 1", rows.len()).into());
    }
    let matched_lines: u64 = rows[0][0].parse()?;
    let sum: f64 = rows[0][1].parse()?;
    let avg_yearly: f64 = rows[0][2].parse()?;
    if matched_lines != 587
        || (sum - 2_438_842.38).abs() > 0.000_001
        || (avg_yearly - 348_406.054_285_714_3).abs() > 0.000_000_01
    {
        return Err(format!(
            "q17 independent DuckDB reference mismatch: \
             lines {matched_lines}, sum {sum}, avg_yearly {avg_yearly}"
        )
        .into());
    }
    println!(
        "tpch q17: INDEPENDENT REFERENCE PASS (587 lines, sum 2438842.38, \
         avg_yearly {avg_yearly}); TPC validation sample is 348406.05"
    );
    Ok(())
}

fn skip_or_require(reason: &str) -> Result<(), Box<dyn std::error::Error>> {
    let is_required =
        std::env::var(ENV_REQUIRE_FIXTURES).is_ok_and(|value| value == REQUIRE_VALUE);
    if is_required {
        return Err(reason.into());
    }
    println!("tpch SKIP: {reason}");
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
    for (table_name, file_name) in TABLE_FILES {
        let path = fixture_dir.join(TABLES_DIR_NAME).join(file_name);
        let dataframe = read_parquet_table(&path)?;
        engine
            .register_table(table_name, &dataframe)
            .map_err(|error| format!("register table {table_name}: {error}"))?;
    }
    Ok(())
}
