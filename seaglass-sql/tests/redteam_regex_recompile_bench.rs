//! Red-team benchmark: does the public row-level `ValidationAdapter` recompile
//! parsed SQL and regexes once per row? (evidence for harden-validation-row-adapter-regex)
//!
//! Run:
//!   CARGO_TARGET_DIR=$PWD/target cargo test -p seaglass-sql \
//!     --test redteam_regex_recompile_bench -- --nocapture
#![allow(clippy::print_stdout)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::underscore_in_module_filename,
        tigerstyle::ambient_clock,
        reason = "integration test binary name is cargo-controlled; benchmark arm timers are observational-only instrumentation"
    )
)]

const ITERATIONS: usize = 30_000;

fn row() -> std::collections::HashMap<String, seaglass_sql::adapters::AdapterValue> {
    let mut data = std::collections::HashMap::new();
    data.insert(
        "name".to_string(),
        seaglass_sql::adapters::AdapterValue::String("alphabet soup".into()),
    );
    data.insert(
        "age".to_string(),
        seaglass_sql::adapters::AdapterValue::Integer(30),
    );
    data
}

#[test]
fn report_per_row_parse_and_regex_recompilation_cost() -> Result<(), Box<dyn std::error::Error>> {
    let adapter = seaglass_sql::adapters::ValidationAdapter::new();
    let data = row();

    // Baseline: a constant expression with no regex (still parses per call).
    let start = std::time::Instant::now();
    for _ in 0..ITERATIONS {
        adapter.validate_row("age > 25", &data)?;
    }
    let baseline = start.elapsed();

    // LIKE: SQL parse per call plus regex::Regex::new per call.
    let start = std::time::Instant::now();
    for _ in 0..ITERATIONS {
        adapter.validate_row("name LIKE '%a%'", &data)?;
    }
    let like = start.elapsed();

    // MATCHES: SQL parse per call plus regex::Regex::new per call.
    let start = std::time::Instant::now();
    for _ in 0..ITERATIONS {
        adapter.validate_row("name MATCHES '.*t.*'", &data)?;
    }
    let matches = start.elapsed();

    let baseline_per_row = baseline.as_nanos() as f64 / ITERATIONS as f64;
    let like_per_row = like.as_nanos() as f64 / ITERATIONS as f64;
    let matches_per_row = matches.as_nanos() as f64 / ITERATIONS as f64;

    println!("rows validated per arm: {ITERATIONS}");
    println!("baseline (age > 25)      per-row: {baseline_per_row:.0} ns");
    println!(
        "LIKE (name LIKE '%a%')   per-row: {like_per_row:.0} ns  ratio={:.1}x",
        like_per_row / baseline_per_row
    );
    println!(
        "MATCHES (regex)          per-row: {matches_per_row:.0} ns  ratio={:.1}x",
        matches_per_row / baseline_per_row
    );

    // RT-6 regression gate: cached parsing and compiled patterns must keep
    // the regex arms within a small multiple of the scalar baseline. Before
    // the fix these arms were 40-48x slower per row.
    const REGRESSION_RATIO_CAP: f64 = 10.0;
    assert!(
        like_per_row < baseline_per_row * REGRESSION_RATIO_CAP,
        "LIKE arm regressed above {REGRESSION_RATIO_CAP}x the baseline; caching is broken"
    );
    assert!(
        matches_per_row < baseline_per_row * REGRESSION_RATIO_CAP,
        "MATCHES arm regressed above {REGRESSION_RATIO_CAP}x the baseline; caching is broken"
    );
    Ok(())
}
