use serde::Serialize;
use std::path::Path;

use crate::synthetic::{data::generator, owner::boundary};

const UNSUPPORTED: [&str; 6] = [
    "joins",
    "aggregates",
    "full SQL solving",
    "Parquet/non-CSV fixtures",
    "remote/distributed execution",
    "public production use/SLA",
];

struct TestCase {
    surface: &'static str,
    package: &'static str,
    target: &'static str,
    filter: &'static str,
    min_passed: usize,
    exact: bool,
}

const TEST_CASES: [TestCase; 6] = [
    TestCase {
        surface: "provider valid/edge/invalid generation and constraint checks",
        package: "seaglass-sample-data-provider",
        target: "--lib",
        filter: "synthetic_data::tests",
        min_passed: 13,
        exact: false,
    },
    TestCase {
        surface: "generated valid CSV through local pipeline I/O",
        package: "seaglass-pipeline",
        target: "pipeline_io_matrix",
        filter: "synthetic_generated_csv_fixture_executes_through_pipeline_io",
        min_passed: 1,
        exact: true,
    },
    TestCase {
        surface: "pipeline-inferred valid CSV through local pipeline I/O",
        package: "seaglass-pipeline",
        target: "pipeline_io_matrix",
        filter: "pipeline_inferred_synthetic_csv_executes_through_pipeline_io",
        min_passed: 1,
        exact: true,
    },
    TestCase {
        surface: "valid CLI-generated CSV executes through runtime",
        package: "seaglass-cli",
        target: "cli_pipeline_e2e",
        filter: "synthetic_generate_data_cli_output_executes_through_runtime_cli",
        min_passed: 1,
        exact: true,
    },
    TestCase {
        surface: "edge CLI-generated CSV executes through runtime",
        package: "seaglass-cli",
        target: "cli_pipeline_e2e",
        filter: "synthetic_edge_cli_output_executes_through_runtime_cli",
        min_passed: 1,
        exact: true,
    },
    TestCase {
        surface: "invalid CLI-generated CSV reports strict validation diagnostics",
        package: "seaglass-cli",
        target: "cli_pipeline_e2e",
        filter: "synthetic_invalid_cli_output_reports_runtime_validation_diagnostics",
        min_passed: 1,
        exact: true,
    },
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("synthetic-data owner check failed: {0}")]
    Owner(#[from] boundary::Error),
    #[error("synthetic-data generator check failed: {0}")]
    Generator(#[from] generator::Error),
    #[error("could not run focused synthetic readiness check: {0}")]
    Command(#[source] std::io::Error),
    #[error("focused synthetic readiness check failed for {surface}: {detail}")]
    Test { surface: &'static str, detail: String },
    #[error("could not read generated readiness evidence: {0}")]
    Read(#[from] std::io::Error),
    #[error("invalid generated readiness evidence: {0}")]
    Evidence(String),
    #[error("could not parse generated readiness evidence: {0}")]
    Parse(#[from] serde_json::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    status: &'static str,
    owner: boundary::Report,
    tested: Vec<TestReceipt>,
    artifacts: Vec<ArtifactReceipt>,
    unsupported: [UnsupportedReceipt; UNSUPPORTED.len()],
}

#[derive(Serialize)]
struct TestReceipt {
    surface: &'static str,
    passed_tests: usize,
    output_blake3: String,
}

#[derive(Serialize)]
struct ArtifactReceipt {
    kind: &'static str,
    bytes: usize,
    blake3: String,
}

#[derive(Serialize)]
struct UnsupportedReceipt {
    surface: &'static str,
    status: &'static str,
}

pub fn default_out_dir(repo_root: &Path) -> std::path::PathBuf {
    repo_root.join("target/synthetic-readiness-check")
}

pub fn check(repo_root: &Path, out_dir: &Path) -> Result<Report> {
    let owner = boundary::check(repo_root)?;
    generator::run_check(repo_root, out_dir)?;
    let artifacts = validate_artifacts(out_dir)?;
    let mut tested = Vec::with_capacity(TEST_CASES.len());
    for test in &TEST_CASES {
        tested.push(run_test(repo_root, test)?);
    }
    let unsupported = UNSUPPORTED.map(|surface| UnsupportedReceipt {
        surface,
        status: "untested/unsupported",
    });
    Ok(Report {
        schema: "seaglass.synthetic-readiness/v1",
        status: "pass",
        owner,
        tested,
        artifacts,
        unsupported,
    })
}

fn run_test(repo_root: &Path, test: &TestCase) -> Result<TestReceipt> {
    let mut command = std::process::Command::new("cargo");
    command
        .args(["test", "--offline", "--locked", "-q", "-p", test.package]);
    if test.target == "--lib" {
        command.arg("--lib");
    } else {
        command.args(["--test", test.target]);
    }
    command.arg(test.filter);
    if test.exact {
        command.args(["--", "--exact"]);
    }
    let output = command
        .current_dir(repo_root)
        .env("RUSTC_WRAPPER", "")
        .output()
        .map_err(Error::Command)?;
    if !output.status.success() {
        return Err(Error::Test {
            surface: test.surface,
            detail: format!(
                "cargo test exited {}; {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ),
        });
    }
    let passed_tests = passed_test_count(&output.stdout).ok_or_else(|| Error::Test {
        surface: test.surface,
        detail: "cargo did not emit one valid test-result summary".into(),
    })?;
    if passed_tests < test.min_passed {
        return Err(Error::Test {
            surface: test.surface,
            detail: format!("expected at least {} executed tests; got {passed_tests}", test.min_passed),
        });
    }
    Ok(TestReceipt {
        surface: test.surface,
        passed_tests,
        output_blake3: blake3::hash(&output.stdout).to_hex().to_string(),
    })
}

fn passed_test_count(stdout: &[u8]) -> Option<usize> {
    let text = std::str::from_utf8(stdout).ok()?;
    let mut results = text
        .lines()
        .filter_map(|line| line.strip_prefix("test result: ok. "));
    let first = results.next()?;
    if results.next().is_some() {
        return None;
    }
    let (count, remaining) = first.split_once(" passed; 0 failed;")?;
    if remaining.is_empty() {
        return None;
    }
    count.parse().ok().filter(|count| *count > 0)
}

fn validate_artifacts(out_dir: &Path) -> Result<Vec<ArtifactReceipt>> {
    let summary_bytes = std::fs::read(out_dir.join("check-summary.json"))?;
    let summary: serde_json::Value = serde_json::from_slice(&summary_bytes)?;
    if summary.get("status").and_then(serde_json::Value::as_str) != Some("pass") {
        return Err(Error::Evidence("generation check did not pass".into()));
    }
    let evidence_root = out_dir.canonicalize()?;
    let mut artifacts = Vec::with_capacity(8);
    artifacts.push(digest("generation check", &summary_bytes)?);
    for (field, kind) in [
        ("valid_csv", "valid CSV"),
        ("edge_csv", "edge CSV"),
        ("invalid_csv", "invalid CSV"),
        ("summary_json", "valid generation summary"),
        ("bad_format_log", "unsupported non-CSV rejection"),
    ] {
        let filename = summary
            .get(field)
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| Error::Evidence(format!("generation check omitted {field}")))?;
        let path = Path::new(filename).canonicalize()?;
        if !path.starts_with(&evidence_root) {
            return Err(Error::Evidence(format!("{field} is outside readiness evidence")));
        }
        artifacts.push(digest(kind, &std::fs::read(path)?)?);
    }
    for (filename, mode, kind) in [
        ("edge-summary.json", "edge", "edge generation summary"),
        ("invalid-summary.json", "invalid", "invalid generation summary"),
    ] {
        let bytes = std::fs::read(out_dir.join(filename))?;
        let value: serde_json::Value = serde_json::from_slice(&bytes)?;
        if value.get("mode").and_then(serde_json::Value::as_str) != Some(mode) {
            return Err(Error::Evidence(format!("incorrect {mode} generation summary")));
        }
        artifacts.push(digest(kind, &bytes)?);
    }
    Ok(artifacts)
}

fn digest(kind: &'static str, bytes: &[u8]) -> Result<ArtifactReceipt> {
    if bytes.is_empty() {
        return Err(Error::Evidence(format!("missing {kind} content")));
    }
    Ok(ArtifactReceipt {
        kind,
        bytes: bytes.len(),
        blake3: blake3::hash(bytes).to_hex().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_and_invalid_generation_evidence() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(validate_artifacts(dir.path()), Err(Error::Read(_))));
        std::fs::write(dir.path().join("check-summary.json"), b"{").unwrap();
        assert!(matches!(validate_artifacts(dir.path()), Err(Error::Parse(_))));
        std::fs::write(dir.path().join("check-summary.json"), r#"{"status":"failed"}"#)
            .unwrap();
        assert!(matches!(validate_artifacts(dir.path()), Err(Error::Evidence(_))));
        std::fs::write(dir.path().join("check-summary.json"), r#"{"status":"pass"}"#)
            .unwrap();
        assert!(matches!(validate_artifacts(dir.path()), Err(Error::Evidence(_))));
    }

    #[test]
    fn rejects_missing_or_zero_test_execution() {
        assert_eq!(passed_test_count(b"running 0 tests\n"), None);
        assert_eq!(passed_test_count(b"test result: ok. 0 passed; 0 failed; 3 filtered out\n"), None);
        assert_eq!(passed_test_count(b"test result: FAILED. 1 passed; 1 failed;\n"), None);
    }
}
