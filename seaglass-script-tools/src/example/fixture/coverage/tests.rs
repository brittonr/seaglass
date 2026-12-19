use super::*;

const POSITIVE_PATH: &str = "examples/good.ncl";
const NEGATIVE_PATH: &str = "examples/bad.ncl";
const INVENTORY_PATH: &str = "examples/alternate.ncl";
const RUNTIME_FAILURE_PATH: &str = "examples/runtime-gap.ncl";
const MISSING_PATH: &str = "examples/missing.ncl";
const RAIL: &str = "scripts/check-example-fixture-coverage.sh";
const REASON: &str = "fixture is intentionally covered by this test";
const EXPECTED_ENTRY_COUNT: usize = 4;
const EXPECTED_ORACLE_LEVEL_COUNT: usize = 4;

#[test]
fn accepts_complete_positive_negative_and_inventory_manifest() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = complete_entries();

    let report = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect("complete manifest should pass");

    assert_eq!(report.discovered_fixtures, report.manifest_entries);
    assert_eq!(report.manifest_entries, EXPECTED_ENTRY_COUNT);
    assert_eq!(report.positive_fixtures, 2);
    assert_eq!(report.negative_fixtures, 1);
    assert_eq!(report.inventory_only_fixtures, 1);
    assert_eq!(report.executed_fixtures, 2);
    assert_eq!(report.expected_runtime_failures, 1);
    assert_eq!(report.oracle_levels, EXPECTED_ORACLE_LEVEL_COUNT);
    assert_eq!(report.output_exact_oracles, 1);
    assert_eq!(report.expected_runtime_failure_oracles, 1);
    assert_eq!(report.inventory_only_oracles, 1);
    assert_eq!(report.runtime_smoke_oracles, 1);
}

#[test]
fn rejects_manifest_that_omits_discovered_fixture() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = vec![
        entry_with_oracle(
            POSITIVE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            CLI_ROOT_EXAMPLES_EXECUTION,
            OUTPUT_EXACT_ORACLE,
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
        ),
    ];

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("missing inventory fixture should fail");

    assert!(error.to_string().contains(INVENTORY_PATH));
}

#[test]
fn rejects_manifest_that_references_unknown_fixture() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let mut entries = complete_entries();
    entries.push(entry(
        MISSING_PATH,
        "pipeline-contract",
        POSITIVE_OUTCOME,
        CLI_ROOT_EXAMPLES_EXECUTION,
    ));

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("unknown fixture should fail");

    assert!(error.to_string().contains(MISSING_PATH));
}

#[test]
fn rejects_duplicate_manifest_path() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let mut entries = complete_entries();
    entries.push(entry(
        POSITIVE_PATH,
        "pipeline-contract",
        POSITIVE_OUTCOME,
        CLI_ROOT_EXAMPLES_EXECUTION,
    ));

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("duplicate fixture should fail");

    assert!(error.to_string().contains(POSITIVE_PATH));
}

#[test]
fn rejects_unknown_coverage_kind() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = vec![
        entry_with_oracle(
            POSITIVE_PATH,
            "unknown",
            POSITIVE_OUTCOME,
            CLI_ROOT_EXAMPLES_EXECUTION,
            OUTPUT_EXACT_ORACLE,
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            INVENTORY_PATH,
            "alternate-pipeline-schema-inventory",
            INVENTORY_ONLY_OUTCOME,
            INVENTORY_ONLY_EXECUTION,
        ),
        entry(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
        ),
    ];

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("unknown coverage should fail");

    assert!(error.to_string().contains("unknown coverage"));
}

#[test]
fn rejects_unknown_execution_kind() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = vec![
        entry_with_oracle(
            POSITIVE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            "unknown-execution",
            OUTPUT_EXACT_ORACLE,
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            INVENTORY_PATH,
            "alternate-pipeline-schema-inventory",
            INVENTORY_ONLY_OUTCOME,
            INVENTORY_ONLY_EXECUTION,
        ),
        entry(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
        ),
    ];

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("unknown execution should fail");

    assert!(error.to_string().contains("unknown execution"));
}

#[test]
fn rejects_unknown_oracle_level() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = vec![
        entry_with_oracle(
            POSITIVE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            CLI_ROOT_EXAMPLES_EXECUTION,
            "unknown-oracle",
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            INVENTORY_PATH,
            "alternate-pipeline-schema-inventory",
            INVENTORY_ONLY_OUTCOME,
            INVENTORY_ONLY_EXECUTION,
        ),
        entry(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
        ),
    ];

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("unknown oracle level should fail");

    assert!(error.to_string().contains("unknown oracle level"));
}

#[test]
fn rejects_manifest_without_output_exact_oracle() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = vec![
        entry(
            POSITIVE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            CLI_ROOT_EXAMPLES_EXECUTION,
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            INVENTORY_PATH,
            "alternate-pipeline-schema-inventory",
            INVENTORY_ONLY_OUTCOME,
            INVENTORY_ONLY_EXECUTION,
        ),
        entry(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
        ),
    ];

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("missing output-exact oracle should fail");

    assert!(error.to_string().contains("output-exact oracle"));
}

#[test]
fn rejects_manifest_without_expected_runtime_failure_oracle() {
    let discovered_paths = fixture_paths(&[
        POSITIVE_PATH,
        NEGATIVE_PATH,
        INVENTORY_PATH,
        RUNTIME_FAILURE_PATH,
    ]);
    let entries = vec![
        entry_with_oracle(
            POSITIVE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            CLI_ROOT_EXAMPLES_EXECUTION,
            OUTPUT_EXACT_ORACLE,
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            INVENTORY_PATH,
            "alternate-pipeline-schema-inventory",
            INVENTORY_ONLY_OUTCOME,
            INVENTORY_ONLY_EXECUTION,
        ),
        entry_with_oracle(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
            RUNTIME_SMOKE_ORACLE,
        ),
    ];

    let error = validate::check(CheckInput {
        discovered_paths,
        entries,
    })
    .expect_err("missing expected-runtime-failure oracle should fail");

    assert!(error
        .to_string()
        .contains("expected-runtime-failure oracle"));
}

#[test]
fn parses_one_line_manifest_entries() {
    let manifest = format!(
        r#"
let FixtureCoverageEntry = {{ path | String, coverage | String, expected_outcome | String, execution | String, oracle_level | String, rail | String, reason | String }} in
let ExampleFixtureCoverageManifest = {{ fixtures | Array FixtureCoverageEntry }} in
{{
  fixtures = [
    {{ path = "{POSITIVE_PATH}", coverage = "pipeline-contract", expected_outcome = "{POSITIVE_OUTCOME}", execution = "{CLI_ROOT_EXAMPLES_EXECUTION}", oracle_level = "{OUTPUT_EXACT_ORACLE}", rail = "{RAIL}", reason = "{REASON}" }},
  ],
}} | ExampleFixtureCoverageManifest
"#,
    );

    let entries = parse::manifest_entries(&manifest).expect("entry parses");

    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].path, POSITIVE_PATH);
    assert_eq!(entries[0].coverage, "pipeline-contract");
    assert_eq!(entries[0].execution, CLI_ROOT_EXAMPLES_EXECUTION);
    assert_eq!(entries[0].oracle_level, OUTPUT_EXACT_ORACLE);
}

fn complete_entries() -> Vec<Entry> {
    vec![
        entry_with_oracle(
            POSITIVE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            CLI_ROOT_EXAMPLES_EXECUTION,
            OUTPUT_EXACT_ORACLE,
        ),
        entry(
            NEGATIVE_PATH,
            "audit-receipt-negative",
            NEGATIVE_OUTCOME,
            AUDIT_RECEIPT_EXAMPLES_EXECUTION,
        ),
        entry(
            INVENTORY_PATH,
            "alternate-pipeline-schema-inventory",
            INVENTORY_ONLY_OUTCOME,
            INVENTORY_ONLY_EXECUTION,
        ),
        entry(
            RUNTIME_FAILURE_PATH,
            "pipeline-contract",
            POSITIVE_OUTCOME,
            EXPECTED_RUNTIME_FAILURE_EXECUTION,
        ),
    ]
}

fn fixture_paths(paths: &[&str]) -> PathSet {
    paths.iter().map(|path| (*path).to_string()).collect()
}

fn entry(path: &str, coverage: &str, expected_outcome: &str, execution: &str) -> Entry {
    let oracle_level = match execution {
        CONTRACT_ONLY_EXECUTION => CONTRACT_ONLY_ORACLE,
        EXPECTED_RUNTIME_FAILURE_EXECUTION => EXPECTED_RUNTIME_FAILURE_ORACLE,
        INVENTORY_ONLY_EXECUTION => INVENTORY_ONLY_ORACLE,
        _ => RUNTIME_SMOKE_ORACLE,
    };
    entry_with_oracle(path, coverage, expected_outcome, execution, oracle_level)
}

fn entry_with_oracle(
    path: &str,
    coverage: &str,
    expected_outcome: &str,
    execution: &str,
    oracle_level: &str,
) -> Entry {
    Entry {
        path: path.to_string(),
        coverage: coverage.to_string(),
        expected_outcome: expected_outcome.to_string(),
        execution: execution.to_string(),
        oracle_level: oracle_level.to_string(),
        rail: RAIL.to_string(),
        reason: REASON.to_string(),
    }
}
