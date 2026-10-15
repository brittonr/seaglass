#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const OPT_IN_ENV: &str = "SEAGLASS_POSTGRES_TPCH_LIVE";
const OPT_IN_MARKER: &str = "SEAGLASS_POSTGRES_TPCH_LIVE=1";
const RECEIPT_ENV: &str = "SEAGLASS_POSTGRES_TPCH_RECEIPT";
const CREDENTIAL_REF_ENV: &str = "SEAGLASS_POSTGRES_CREDENTIAL_REF";
const PROFILE: &str = "postgres-tpch";
const DATASET: &str = "tpch-local-bounded-fixtures";
const SCHEMA: &str = "seaglass_tpch_benchmark";
const EXPECTED_TABLES: usize = 4;
const EXPECTED_ROWS_PER_TABLE: u64 = 2;
const EXPECTED_TOTAL_ROWS: u64 = 8;
const DEFAULT_PORT: &str = "5432";
const FAILURE_EXIT_CODE: u8 = 1;

const SETUP_SQL: &str = r#"
DROP SCHEMA IF EXISTS seaglass_tpch_benchmark CASCADE;
CREATE SCHEMA seaglass_tpch_benchmark;
CREATE TABLE seaglass_tpch_benchmark.customer (c_custkey bigint PRIMARY KEY, c_name text NOT NULL);
CREATE TABLE seaglass_tpch_benchmark.orders (o_orderkey bigint PRIMARY KEY, o_custkey bigint NOT NULL);
CREATE TABLE seaglass_tpch_benchmark.lineitem (l_orderkey bigint NOT NULL, l_linenumber bigint NOT NULL);
CREATE TABLE seaglass_tpch_benchmark.supplier (s_suppkey bigint PRIMARY KEY, s_name text NOT NULL);
INSERT INTO seaglass_tpch_benchmark.customer VALUES (1, 'Customer#1'), (2, 'Customer#2');
INSERT INTO seaglass_tpch_benchmark.orders VALUES (10, 1), (20, 2);
INSERT INTO seaglass_tpch_benchmark.lineitem VALUES (10, 1), (20, 1);
INSERT INTO seaglass_tpch_benchmark.supplier VALUES (100, 'Supplier#1'), (200, 'Supplier#2');
"#;
const QUERY_SQL: &str = r#"
SELECT 'customer=' || count(*) FROM seaglass_tpch_benchmark.customer
UNION ALL SELECT 'orders=' || count(*) FROM seaglass_tpch_benchmark.orders
UNION ALL SELECT 'lineitem=' || count(*) FROM seaglass_tpch_benchmark.lineitem
UNION ALL SELECT 'supplier=' || count(*) FROM seaglass_tpch_benchmark.supplier;
"#;
const TEARDOWN_SQL: &str = "DROP SCHEMA IF EXISTS seaglass_tpch_benchmark CASCADE;";

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("TPC-H Postgres live rail error: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("--self-test") {
        let rows = parse_counts("customer=2\norders=2\nlineitem=2\nsupplier=2\n")?;
        assert_eq!(rows, EXPECTED_TOTAL_ROWS);
        assert!(parse_counts("customer=2\norders=1\n").is_err());
        println!("TPC-H Postgres live rail self-test passed");
        return Ok(());
    }
    if std::env::var(OPT_IN_ENV).as_deref() != Ok("1") {
        println!("TPC-H Postgres live rail skipped: set {OPT_IN_MARKER} with host-owned local Postgres policy");
        return Ok(());
    }
    require_postgres_environment()?;
    let started = std::time::Instant::now();
    run_psql(SETUP_SQL)?;
    let query_result = run_psql(QUERY_SQL).and_then(|output| parse_counts(&output));
    let teardown_result = run_psql(TEARDOWN_SQL);
    let row_count = query_result?;
    teardown_result.map_err(|error| format!("TPC-H fixture teardown failed: {error}"))?;
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let receipt = receipt(row_count, duration_ms)?;
    if let Ok(path) = std::env::var(RECEIPT_ENV) {
        std::fs::write(&path, receipt.as_bytes())
            .map_err(|error| format!("write redacted Postgres receipt `{path}`: {error}"))?;
    }
    println!("{receipt}");
    Ok(())
}

fn require_postgres_environment() -> Result<(), String> {
    for key in [
        "PGHOST",
        "PGDATABASE",
        "PGUSER",
        "PGPASSWORD",
        CREDENTIAL_REF_ENV,
    ] {
        if std::env::var(key).is_err() {
            return Err(format!("missing host-owned Postgres setting {key}"));
        }
    }
    if std::env::var("PGSSLMODE").as_deref() != Ok("require") {
        return Err("PGSSLMODE must be require".to_string());
    }
    Ok(())
}

fn run_psql(sql: &str) -> Result<String, String> {
    let output = std::process::Command::new("psql")
        .args([
            "--no-psqlrc",
            "--set=ON_ERROR_STOP=1",
            "--tuples-only",
            "--no-align",
            "--command",
            sql,
        ])
        .output()
        .map_err(|error| format!("start psql connector shell: {error}"))?;
    if !output.status.success() {
        return Err(
            "local Postgres unavailable or rejected the bounded TPC-H fixture operation"
                .to_string(),
        );
    }
    String::from_utf8(output.stdout).map_err(|error| format!("psql output is not UTF-8: {error}"))
}

fn parse_counts(output: &str) -> Result<u64, String> {
    let rows = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    if rows.len() != EXPECTED_TABLES {
        return Err(format!(
            "expected {EXPECTED_TABLES} TPC-H table counts, got {}",
            rows.len()
        ));
    }
    let expected_names = ["customer", "orders", "lineitem", "supplier"];
    let mut total = 0_u64;
    for (row, expected_name) in rows.iter().zip(expected_names) {
        let (name, count_text) = row
            .split_once('=')
            .ok_or_else(|| format!("invalid TPC-H count row `{row}`"))?;
        let count = count_text
            .parse::<u64>()
            .map_err(|error| format!("invalid TPC-H count `{count_text}`: {error}"))?;
        if name != expected_name || count != EXPECTED_ROWS_PER_TABLE {
            return Err(format!(
                "TPC-H table `{name}` row count {count} != {EXPECTED_ROWS_PER_TABLE}"
            ));
        }
        total = total.saturating_add(count);
    }
    if total != EXPECTED_TOTAL_ROWS {
        return Err(format!(
            "TPC-H total row count {total} != {EXPECTED_TOTAL_ROWS}"
        ));
    }
    Ok(total)
}

fn digest(value: &str) -> String {
    seaglass_content_identity::fingerprint_canonical_bytes(
        seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
        value.as_bytes(),
    )
    .digest
}

fn receipt(row_count: u64, duration_ms: u64) -> Result<String, String> {
    let host = std::env::var("PGHOST").map_err(|_| "missing PGHOST".to_string())?;
    let port = std::env::var("PGPORT").unwrap_or_else(|_| DEFAULT_PORT.to_string());
    let database = std::env::var("PGDATABASE").map_err(|_| "missing PGDATABASE".to_string())?;
    let credential_ref =
        std::env::var(CREDENTIAL_REF_ENV).map_err(|_| format!("missing {CREDENTIAL_REF_ENV}"))?;
    let receipt = serde_json::json!({
        "profile": PROFILE,
        "status": "passed",
        "hash_algorithm": "blake3-256",
        "hash_domain": "seaglass.connector-evidence.v1",
        "hash_canonicalization": "seaglass.raw-bytes.v2",
        "endpoint_hash": digest(&format!("{host}:{port}")),
        "dataset_hash": digest(&format!("{DATASET}:{database}")),
        "object_or_schema_hash": digest(SCHEMA),
        "credential_ref_hash": digest(&credential_ref),
        "row_count": row_count,
        "duration_ms": duration_ms,
    });
    let body = serde_json::to_string_pretty(&receipt)
        .map_err(|error| format!("serialize redacted Postgres receipt: {error}"))?;
    seaglass_test_harness::live_benchmark_connectors::validate_benchmark_connector_receipt(&body)
        .map_err(|error| error.to_string())?;
    Ok(body)
}
