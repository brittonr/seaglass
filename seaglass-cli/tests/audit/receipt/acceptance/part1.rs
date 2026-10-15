// Cross-surface acceptance tests for deterministic audit receipts.
//
// These tests exercise the real CLI and headless runner binaries, then feed
// failure receipts through the browser display projection used by the web UI.

const FIXED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00Z";
const NORMALIZED_EXECUTION_TIMESTAMP: &str = "2026-05-05T00:00:00+00:00";
const PIPELINE_FILE: &str = "pipeline.ncl";
const INPUT_FILE: &str = "input.csv";
const OUTPUT_FILE: &str = "output.csv";

struct ReceiptFixture {
    dir: tempfile::TempDir,
    pipeline: std::path::PathBuf,
    output: std::path::PathBuf,
}

impl ReceiptFixture {
    fn dir_path(&self) -> &std::path::Path {
        self.dir.path()
    }
}

struct CliReceiptRun<'a> {
    fixture: &'a ReceiptFixture,
    receipt_name: &'a str,
    run_label: &'a str,
}

struct HeadlessReceiptRun<'a> {
    fixture: &'a ReceiptFixture,
    receipt_name: &'a str,
    summary_name: Option<&'a str>,
    run_label: &'a str,
}

struct CacheReceiptRun<'a> {
    fixture: &'a ReceiptFixture,
    receipt_name: &'a str,
    run_label: &'a str,
}

struct CacheReplayReceipts {
    first: serde_json::Value,
    second: serde_json::Value,
}

enum CacheSurface {
    Cli,
    Headless,
}

struct JsonParseInput<'a> {
    content: &'a str,
    context: &'a str,
}

#[test]
fn cli_fixed_timestamp_receipts_replay_byte_identically() {
    let fixture = success_fixture();
    let first = run_cli_success_receipt(CliReceiptRun {
        fixture: &fixture,
        receipt_name: "receipt-1.json",
        run_label: "first",
    });
    assert_success(&first, "first CLI receipt run");
    let output_1 = read_text(&fixture.output, "read first CLI output");
    let receipt_1 = read_text(
        &fixture.dir_path().join("receipt-1.json"),
        "read first receipt",
    );

    remove_output(&fixture.output);
    let second = run_cli_success_receipt(CliReceiptRun {
        fixture: &fixture,
        receipt_name: "receipt-2.json",
        run_label: "second",
    });
    assert_success(&second, "second CLI receipt run");
    let output_2 = read_text(&fixture.output, "read second CLI output");
    let receipt_2 = read_text(
        &fixture.dir_path().join("receipt-2.json"),
        "read second receipt",
    );

    assert_eq!(output_1, output_2, "fixed replay output must be stable");
    assert_eq!(receipt_1, receipt_2, "fixed replay receipt must be stable");
    assert_replay_receipt_identity(&parse_json(JsonParseInput {
        content: &receipt_1,
        context: "parse stable receipt",
    }));
}

#[test]
fn headless_fixed_timestamp_receipts_replay_byte_identically() {
    let fixture = success_fixture();
    let first = run_headless_success_receipt(HeadlessReceiptRun {
        fixture: &fixture,
        receipt_name: "headless-receipt-1.json",
        summary_name: None,
        run_label: "first",
    });
    assert_success(&first, "first headless receipt run");
    let output_1 = read_text(&fixture.output, "read first headless output");
    let receipt_1 = read_text(
        &fixture.dir_path().join("headless-receipt-1.json"),
        "read first headless receipt",
    );

    remove_output(&fixture.output);
    let second = run_headless_success_receipt(HeadlessReceiptRun {
        fixture: &fixture,
        receipt_name: "headless-receipt-2.json",
        summary_name: None,
        run_label: "second",
    });
    assert_success(&second, "second headless receipt run");
    let output_2 = read_text(&fixture.output, "read second headless output");
    let receipt_2 = read_text(
        &fixture.dir_path().join("headless-receipt-2.json"),
        "read second headless receipt",
    );

    assert_eq!(output_1, output_2, "fixed replay output must be stable");
    assert_eq!(receipt_1, receipt_2, "fixed replay receipt must be stable");
    assert_replay_receipt_identity(&parse_json(JsonParseInput {
        content: &receipt_1,
        context: "parse stable headless receipt",
    }));
}

#[test]
fn headless_status_report_points_to_written_success_receipt() {
    let fixture = success_fixture();
    let receipt_path = fixture.dir_path().join("headless-receipt.json");
    let summary_json_path = fixture.dir_path().join("headless-report.json");

    let result = runner()
        .current_dir(fixture.dir_path())
        .args([
            "-p",
            PIPELINE_FILE,
            "--output",
            OUTPUT_FILE,
            "--audit-receipt",
            "headless-receipt.json",
            "--execution-timestamp",
            FIXED_EXECUTION_TIMESTAMP,
            "--report-json",
            "headless-report.json",
        ])
        .output_or_abort("run headless receipt acceptance");
    assert_success(&result, "headless receipt run");

    let receipt = read_json(&receipt_path, "read headless receipt");
    let summary_json = read_json(&summary_json_path, "read headless status report");
    assert_eq!(summary_json["receipt"]["available"], true);
    assert_eq!(summary_json["receipt"]["kind"], "success");
    assert_eq!(summary_json["receipt"]["id"], receipt["run_id"]);
    assert_eq!(summary_json["receipt"]["path"], "headless-receipt.json");
    assert!(receipt["pipeline_digest"]["hex"].is_string());
    assert!(receipt["output_digest"]["hex"].is_string());
}

#[test]
fn headless_validation_failure_writes_failure_handoff_artifacts() {
    let fixture = validation_failure_fixture();
    let input = HeadlessReceiptRun {
        fixture: &fixture,
        receipt_name: "validation-failure-receipt.json",
        summary_name: Some("validation-failure-summary.json"),
        run_label: "validation failure",
    };

    let result = run_headless_failure_command(&input);
    assert_failure(&result, "headless validation failure receipt");
    assert!(
        !fixture.output.exists(),
        "validation failure should not write final output"
    );
    let receipt = read_json(
        &fixture.dir_path().join(input.receipt_name),
        "read validation failure receipt",
    );
    assert_failure_receipt_identity(&receipt);
    assert_eq!(receipt["failed_phase"], "validation");
    assert_headless_failure_summary(&input, &receipt);
}
