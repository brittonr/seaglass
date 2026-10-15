//! Browser E2E timing telemetry records and JSONL sink.
//!
//! Functional core: `TimingRecord` is pure serializable data. Imperative shell:
//! `append_timing_record` synchronizes append-only writes to a JSONL artifact.

use std::io::Write;

mod fs {
    pub use std::fs::create_dir_all;
}

mod io {
    pub use std::io::{Error, Result};
}

pub const TIMING_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_TIMING_JSONL: &str = "target/test-artifacts/timings.jsonl";
pub const TIMING_JSONL_ENV: &str = "SEAGLASS_TIMING_JSONL";

static TIMING_WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimingSpanKind {
    Lifecycle,
    Wait,
    Action,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimingOutcome {
    Success,
    Error,
    Timeout,
    Panic,
}

#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TimingRecord {
    pub schema_version: u32,
    pub test_name: String,
    pub span_kind: TimingSpanKind,
    pub operation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    pub outcome: TimingOutcome,
    pub elapsed_ms: u128,
}

/// Typed input for one timing record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimingRecordFacts {
    pub test_name: String,
    pub span_kind: TimingSpanKind,
    pub operation: String,
    pub target: Option<String>,
    pub outcome: TimingOutcome,
    pub elapsed_ms: u128,
}

impl TimingRecord {
    #[cfg_attr(
        any(dylint, dylint_lib = "tigerstyle"),
        allow(
            tigerstyle::too_many_parameters,
            reason = "the public constructor preserves source compatibility while new orchestration code uses the typed TimingRecordFacts request"
        )
    )]
    pub fn new(
        test_name: impl Into<String>,
        span_kind: TimingSpanKind,
        operation: impl Into<String>,
        target: Option<String>,
        outcome: TimingOutcome,
        elapsed_ms: u128,
    ) -> Self {
        Self::from_facts(TimingRecordFacts {
            test_name: test_name.into(),
            span_kind,
            operation: operation.into(),
            target,
            outcome,
            elapsed_ms,
        })
    }

    pub fn from_facts(facts: TimingRecordFacts) -> Self {
        Self {
            schema_version: TIMING_SCHEMA_VERSION,
            test_name: facts.test_name,
            span_kind: facts.span_kind,
            operation: facts.operation,
            target: facts.target,
            outcome: facts.outcome,
            elapsed_ms: facts.elapsed_ms,
        }
    }
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::ambient_env,
        reason = "the imperative shell captures optional process configuration and passes validated facts into deterministic helpers"
    )
)]
pub fn default_timing_jsonl_path() -> std::path::PathBuf {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .map(std::path::Path::to_path_buf)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    timing_jsonl_path_from_override(std::env::var_os(TIMING_JSONL_ENV), &workspace_root)
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"
    )
)]
fn timing_jsonl_path_from_override(
    override_path: Option<std::ffi::OsString>,
    workspace_root: &std::path::Path,
) -> std::path::PathBuf {
    match override_path {
        Some(value) if !value.is_empty() => {
            let path = std::path::PathBuf::from(value);
            if path.is_absolute() {
                path
            } else {
                workspace_root.join(path)
            }
        }
        Some(_) | None => workspace_root.join(DEFAULT_TIMING_JSONL),
    }
}

pub fn append_timing_record(path: &std::path::Path, record: &TimingRecord) -> io::Result<()> {
    let _guard = TIMING_WRITE_LOCK
        .lock()
        .map_err(|_| io::Error::other("timing writer lock poisoned"))?;
    append_timing_record_locked(path, record)
}

fn append_timing_record_locked(path: &std::path::Path, record: &TimingRecord) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let line = timing_record_jsonl_line(record)?;
    file.write_all(&line)?;
    Ok(())
}

fn timing_record_jsonl_line(record: &TimingRecord) -> io::Result<Vec<u8>> {
    let mut line = serde_json::to_vec(record).map_err(io::Error::other)?;
    line.push(b'\n');
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXPECTED_RECORD_COUNT: usize = 2;
    const FIRST_ELAPSED_MS: u128 = 42;
    const SECOND_ELAPSED_MS: u128 = 7;

    #[test]
    fn timing_record_serializes_snake_case_json() {
        let record = TimingRecord::new(
            "interaction_add_transformation",
            TimingSpanKind::Wait,
            "wait_for_selector",
            Some("[data-testid=apply-button]".to_owned()),
            TimingOutcome::Success,
            FIRST_ELAPSED_MS,
        );

        let json = serde_json::to_string(&record).expect("record serializes");

        assert!(json.contains("\"schema_version\":1"));
        assert!(json.contains("\"span_kind\":\"wait\""));
        assert!(json.contains("\"outcome\":\"success\""));
        assert!(json.contains("wait_for_selector"));
    }

    #[test]
    fn timing_record_omits_absent_target() {
        let record = TimingRecord::new(
            "interaction_add_transformation",
            TimingSpanKind::Lifecycle,
            "body",
            None,
            TimingOutcome::Error,
            SECOND_ELAPSED_MS,
        );

        let json = serde_json::to_string(&record).expect("record serializes");

        assert!(!json.contains("target"));
    }

    #[test]
    fn timing_record_jsonl_line_contains_record_and_newline() {
        let record = TimingRecord::new(
            "interaction_add_transformation",
            TimingSpanKind::Action,
            "click_by_test_id",
            Some("apply-button".to_owned()),
            TimingOutcome::Success,
            FIRST_ELAPSED_MS,
        );

        let line = timing_record_jsonl_line(&record).expect("record serializes as jsonl line");
        let text = String::from_utf8(line).expect("jsonl line is UTF-8");

        assert!(text.ends_with('\n'));
        assert_eq!(text.lines().count(), 1);
        assert!(text.contains("interaction_add_transformation"));
        assert!(text.contains("click_by_test_id"));
    }

    #[test]
    fn timing_jsonl_path_prefers_run_scoped_override() {
        let root = std::path::Path::new("/workspace");

        let relative =
            timing_jsonl_path_from_override(Some("target/run/timings.jsonl".into()), root);
        let absolute = timing_jsonl_path_from_override(Some("/tmp/timings.jsonl".into()), root);
        let defaulted = timing_jsonl_path_from_override(None, root);

        assert_eq!(relative, root.join("target/run/timings.jsonl"));
        assert_eq!(absolute, std::path::PathBuf::from("/tmp/timings.jsonl"));
        assert_eq!(defaulted, root.join(DEFAULT_TIMING_JSONL));
    }

    #[test]
    fn append_timing_record_writes_json_lines() {
        let temp_dir = tempfile::tempdir().expect("temp dir");
        let path = temp_dir.path().join("nested/timings.jsonl");
        let first = TimingRecord::new(
            "test_one",
            TimingSpanKind::Lifecycle,
            "ready",
            None,
            TimingOutcome::Success,
            FIRST_ELAPSED_MS,
        );
        let second = TimingRecord::new(
            "test_two",
            TimingSpanKind::Action,
            "click_by_test_id",
            Some("apply-button".to_owned()),
            TimingOutcome::Success,
            SECOND_ELAPSED_MS,
        );

        append_timing_record(&path, &first).expect("first append");
        append_timing_record(&path, &second).expect("second append");

        let contents = std::fs::read_to_string(&path).expect("timing file readable");
        let lines = contents.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), EXPECTED_RECORD_COUNT);
        assert!(lines[0].contains("test_one"));
        assert!(lines[1].contains("click_by_test_id"));
    }
}
