#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]

const OPT_IN_ENV: &str = "SEAGLASS_S3_NYC_TLC_LIVE";
const OPT_IN_MARKER: &str = "SEAGLASS_S3_NYC_TLC_LIVE=1";
const KEY_ENV: &str = "SEAGLASS_S3_NYC_TLC_KEY";
const RECEIPT_ENV: &str = "SEAGLASS_S3_NYC_TLC_RECEIPT";
const PROFILE: &str = "s3-nyc-tlc";
const ENDPOINT: &str = "https://s3.amazonaws.com";
const REGION: &str = "us-east-1";
const BUCKET: &str = "nyc-tlc";
const PREFIX: &str = "trip data/";
const DATASET: &str = "nyc-tlc-public-trip-data";
const CREDENTIAL_REF: &str = "anonymous-public";
const RANGE_BYTES: u64 = 1_048_576;
const RANGE_LAST_BYTE: u64 = RANGE_BYTES - 1;
const MIN_ROWS: u64 = 1;
const MAX_ROWS: u64 = 100_000;
const NON_DATA_LINE_COUNT: usize = 2;
const TEMP_PATH: &str = "target/benchmark-data/nyc-tlc-range.csv";
const FAILURE_EXIT_CODE: u8 = 1;

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("nyc-tlc S3 live rail error: {error}");
            std::process::ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("--self-test") {
        validate_row_count(MIN_ROWS)?;
        assert!(validate_row_count(0).is_err());
        assert!(validate_key(PREFIX).is_err());
        println!("nyc-tlc S3 live rail self-test passed");
        return Ok(());
    }
    if std::env::var(OPT_IN_ENV).as_deref() != Ok("1") {
        println!("nyc-tlc S3 live rail skipped: set {OPT_IN_MARKER} and {KEY_ENV} under the reviewed prefix");
        return Ok(());
    }
    let key = std::env::var(KEY_ENV).map_err(|_| format!("missing {KEY_ENV}"))?;
    validate_key(&key)?;
    let temp = std::path::Path::new(TEMP_PATH);
    if let Some(parent) = temp.parent() {
        std::fs::create_dir_all(parent).map_err(|error| format!("create range cache: {error}"))?;
    }
    let started = std::time::Instant::now();
    let range = format!("bytes=0-{RANGE_LAST_BYTE}");
    let output = std::process::Command::new("aws")
        .args([
            "s3api",
            "get-object",
            "--endpoint-url",
            ENDPOINT,
            "--region",
            REGION,
            "--bucket",
            BUCKET,
            "--key",
            &key,
            "--range",
            &range,
            "--no-sign-request",
            "--no-cli-pager",
        ])
        .arg(temp)
        .output()
        .map_err(|error| format!("start aws S3 adapter command: {error}"))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(temp);
        return Err(
            "public nyc-tlc object unavailable through the bounded S3 adapter command".to_string(),
        );
    }
    let bytes =
        std::fs::read(temp).map_err(|error| format!("read bounded object range: {error}"))?;
    let _ = std::fs::remove_file(temp);
    if bytes.is_empty() || u64::try_from(bytes.len()).unwrap_or(u64::MAX) > RANGE_BYTES {
        return Err("bounded S3 object range exceeded its byte cap".to_string());
    }
    let row_count = bounded_csv_row_count(&bytes)?;
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    let receipt = receipt(&key, row_count, duration_ms)?;
    if let Ok(path) = std::env::var(RECEIPT_ENV) {
        std::fs::write(&path, receipt.as_bytes())
            .map_err(|error| format!("write redacted S3 receipt `{path}`: {error}"))?;
    }
    println!("{receipt}");
    Ok(())
}

fn validate_key(key: &str) -> Result<(), String> {
    if key.starts_with(PREFIX) && key.len() > PREFIX.len() && !key.contains("..") {
        Ok(())
    } else {
        Err(format!(
            "{KEY_ENV} must name one object under the reviewed key class"
        ))
    }
}

fn bounded_csv_row_count(bytes: &[u8]) -> Result<u64, String> {
    let line_count = bytes.split(|byte| *byte == b'\n').count();
    let data_rows = line_count.saturating_sub(NON_DATA_LINE_COUNT);
    let row_count = u64::try_from(data_rows).map_err(|error| format!("row count: {error}"))?;
    validate_row_count(row_count)?;
    Ok(row_count)
}

fn validate_row_count(row_count: u64) -> Result<(), String> {
    if (MIN_ROWS..=MAX_ROWS).contains(&row_count) {
        Ok(())
    } else {
        Err(format!(
            "nyc-tlc bounded row count {row_count} outside {MIN_ROWS}..={MAX_ROWS}"
        ))
    }
}

fn digest(value: &str) -> String {
    seaglass_content_identity::fingerprint_canonical_bytes(
        seaglass_content_identity::FingerprintDomain::ConnectorEvidence,
        value.as_bytes(),
    )
    .digest
}

fn receipt(key: &str, row_count: u64, duration_ms: u64) -> Result<String, String> {
    let receipt = serde_json::json!({
        "profile": PROFILE,
        "status": "passed",
        "hash_algorithm": "blake3-256",
        "hash_domain": "seaglass.connector-evidence.v1",
        "hash_canonicalization": "seaglass.raw-bytes.v2",
        "endpoint_hash": digest(ENDPOINT),
        "dataset_hash": digest(DATASET),
        "object_or_schema_hash": digest(key),
        "credential_ref_hash": digest(CREDENTIAL_REF),
        "row_count": row_count,
        "duration_ms": duration_ms,
    });
    let body = serde_json::to_string_pretty(&receipt)
        .map_err(|error| format!("serialize redacted S3 receipt: {error}"))?;
    seaglass_test_harness::live_benchmark_connectors::validate_benchmark_connector_receipt(&body)
        .map_err(|error| error.to_string())?;
    Ok(body)
}
