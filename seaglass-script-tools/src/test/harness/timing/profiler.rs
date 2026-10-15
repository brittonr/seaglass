const ABSENT_TARGET_LABEL: &str = "(none)";
const FIELD_ELAPSED_MS: &str = "elapsed_ms";
const FIELD_OPERATION: &str = "operation";
const FIELD_OUTCOME: &str = "outcome";
const FIELD_SCHEMA_VERSION: &str = "schema_version";
const FIELD_SPAN_KIND: &str = "span_kind";
const FIELD_TARGET: &str = "target";
const FIELD_TEST_NAME: &str = "test_name";
const EXPECTED_NON_EMPTY_STRING: &str = "non-empty string";
const EXPECTED_OPTIONAL_STRING: &str = "string, null, or omitted";
const EXPECTED_SCHEMA_VERSION: &str = "supported schema version number";
const EXPECTED_UNSIGNED_INTEGER: &str = "unsigned integer milliseconds";
const REPORT_TITLE: &str = "## timing hotspots";
const RETRY_ATTEMPT_OPERATION: &str = "retry_attempt";
const SPAN_KIND_ACTION: &str = "action";
const SPAN_KIND_LIFECYCLE: &str = "lifecycle";
const SPAN_KIND_WAIT: &str = "wait";
const OUTCOME_ERROR: &str = "error";
const OUTCOME_PANIC: &str = "panic";
const OUTCOME_SUCCESS: &str = "success";
const OUTCOME_TIMEOUT: &str = "timeout";

pub const DEFAULT_REPORT_HOTSPOT_LIMIT: usize = 5;
pub const DEFAULT_TIMING_JSONL: &str = "target/test-artifacts/timings.jsonl";
pub const SUPPORTED_SCHEMA_VERSION: u64 = 1;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum TimingSpanKind {
    Lifecycle,
    Wait,
    Action,
}

impl TimingSpanKind {
    fn parse(value: &str) -> Option<Self> {
        match value {
            SPAN_KIND_LIFECYCLE => Some(Self::Lifecycle),
            SPAN_KIND_WAIT => Some(Self::Wait),
            SPAN_KIND_ACTION => Some(Self::Action),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lifecycle => SPAN_KIND_LIFECYCLE,
            Self::Wait => SPAN_KIND_WAIT,
            Self::Action => SPAN_KIND_ACTION,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimingOutcome {
    Success,
    Error,
    Timeout,
    Panic,
}

impl TimingOutcome {
    fn parse(value: &str) -> Option<Self> {
        match value {
            OUTCOME_SUCCESS => Some(Self::Success),
            OUTCOME_ERROR => Some(Self::Error),
            OUTCOME_TIMEOUT => Some(Self::Timeout),
            OUTCOME_PANIC => Some(Self::Panic),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => OUTCOME_SUCCESS,
            Self::Error => OUTCOME_ERROR,
            Self::Timeout => OUTCOME_TIMEOUT,
            Self::Panic => OUTCOME_PANIC,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimingRecord {
    pub schema_version: u64,
    pub test_name: String,
    pub span_kind: TimingSpanKind,
    pub operation: String,
    pub target: Option<String>,
    pub outcome: TimingOutcome,
    pub elapsed_ms: u128,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TimingProfile {
    pub total_records: usize,
    pub total_elapsed_ms: u128,
    pub outcome_counts: OutcomeCounts,
    pub slow_tests: Vec<TestTimingSummary>,
    pub slow_operations: Vec<OperationTimingSummary>,
    pub lifecycle_breakdown: Vec<LifecycleTimingSummary>,
    pub retry_pressure: Vec<RetryTimingSummary>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct OutcomeCounts {
    pub success: usize,
    pub error: usize,
    pub timeout: usize,
    pub panic: usize,
}

impl OutcomeCounts {
    fn record(&mut self, outcome: TimingOutcome) {
        match outcome {
            TimingOutcome::Success => self.success = self.success.saturating_add(1),
            TimingOutcome::Error => self.error = self.error.saturating_add(1),
            TimingOutcome::Timeout => self.timeout = self.timeout.saturating_add(1),
            TimingOutcome::Panic => self.panic = self.panic.saturating_add(1),
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SpanElapsedTotals {
    pub lifecycle_ms: u128,
    pub wait_ms: u128,
    pub action_ms: u128,
}

impl SpanElapsedTotals {
    fn record(&mut self, span_kind: TimingSpanKind, elapsed_ms: u128) {
        match span_kind {
            TimingSpanKind::Lifecycle => {
                self.lifecycle_ms = self.lifecycle_ms.saturating_add(elapsed_ms);
            }
            TimingSpanKind::Wait => {
                self.wait_ms = self.wait_ms.saturating_add(elapsed_ms);
            }
            TimingSpanKind::Action => {
                self.action_ms = self.action_ms.saturating_add(elapsed_ms);
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TestTimingSummary {
    pub test_name: String,
    pub record_count: usize,
    pub total_elapsed_ms: u128,
    pub span_totals: SpanElapsedTotals,
    pub outcome_counts: OutcomeCounts,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationTimingSummary {
    pub span_kind: TimingSpanKind,
    pub operation: String,
    pub target: Option<String>,
    pub record_count: usize,
    pub total_elapsed_ms: u128,
    pub max_elapsed_ms: u128,
    pub outcome_counts: OutcomeCounts,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LifecycleTimingSummary {
    pub operation: String,
    pub record_count: usize,
    pub total_elapsed_ms: u128,
    pub max_elapsed_ms: u128,
    pub outcome_counts: OutcomeCounts,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RetryTimingSummary {
    pub test_name: String,
    pub attempt_count: usize,
    pub failed_attempts: usize,
    pub total_elapsed_ms: u128,
    pub final_outcome: TimingOutcome,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReportOptions {
    pub hotspot_limit: usize,
}

impl Default for ReportOptions {
    fn default() -> Self {
        Self {
            hotspot_limit: DEFAULT_REPORT_HOTSPOT_LIMIT,
        }
    }
}

#[derive(Debug, thiserror::Error, Eq, PartialEq)]
pub enum TimingProfilerError {
    #[error("empty timing input: no timing records were found")]
    EmptyInput,
    #[error("line {line}: blank JSONL record")]
    BlankRecord { line: usize },
    #[error("line {line}: malformed JSONL record: {message}")]
    MalformedJson { line: usize, message: String },
    #[error("line {line}: timing record must be a JSON object")]
    RecordNotObject { line: usize },
    #[error("line {line}: missing required field {field}")]
    MissingField { line: usize, field: &'static str },
    #[error("line {line}: invalid field {field}; expected {expected}")]
    InvalidField {
        line: usize,
        field: &'static str,
        expected: &'static str,
    },
    #[error(
        "line {line}: unsupported timing schema version {version}; supported version is {supported}"
    )]
    UnsupportedSchemaVersion {
        line: usize,
        version: u64,
        supported: u64,
    },
}

pub type Result<T> = std::result::Result<T, TimingProfilerError>;

pub fn parse_timing_records_jsonl(contents: &str) -> Result<Vec<TimingRecord>> {
    if contents.trim().is_empty() {
        return Err(TimingProfilerError::EmptyInput);
    }

    let mut records = Vec::new();
    for (line_index, line) in contents.lines().enumerate() {
        let line_number = line_index + 1;
        records.push(parse_timing_record_line(line, line_number)?);
    }

    if records.is_empty() {
        Err(TimingProfilerError::EmptyInput)
    } else {
        Ok(records)
    }
}

pub fn profile_timing_records(records: &[TimingRecord]) -> Result<TimingProfile> {
    if records.is_empty() {
        return Err(TimingProfilerError::EmptyInput);
    }

    let mut profile_builder = ProfileBuilder::default();
    for record in records {
        profile_builder.record(record);
    }

    Ok(profile_builder.finish())
}

pub fn profile_timing_jsonl(contents: &str) -> Result<TimingProfile> {
    let records = parse_timing_records_jsonl(contents)?;
    profile_timing_records(&records)
}

pub fn render_timing_report(profile: &TimingProfile, options: ReportOptions) -> String {
    let hotspot_limit = effective_hotspot_limit(options.hotspot_limit);
    let mut report = format!(
        "{REPORT_TITLE}\n\nThis report is advisory timing telemetry, not a release-readiness pass/fail claim.\n\nschema_version={SUPPORTED_SCHEMA_VERSION}\nrecords={}\ntotal_elapsed_ms={}\nsuccesses={}\nerrors={}\ntimeouts={}\npanics={}\n",
        profile.total_records,
        profile.total_elapsed_ms,
        profile.outcome_counts.success,
        profile.outcome_counts.error,
        profile.outcome_counts.timeout,
        profile.outcome_counts.panic,
    );

    append_slow_tests(&mut report, &profile.slow_tests, hotspot_limit);
    append_slow_operations(&mut report, &profile.slow_operations, hotspot_limit);
    append_lifecycle_breakdown(&mut report, &profile.lifecycle_breakdown, hotspot_limit);
    append_retry_pressure(&mut report, &profile.retry_pressure, hotspot_limit);
    report
}

pub fn render_timing_report_from_jsonl(contents: &str, options: ReportOptions) -> Result<String> {
    profile_timing_jsonl(contents).map(|profile| render_timing_report(&profile, options))
}

fn parse_timing_record_line(line: &str, line_number: usize) -> Result<TimingRecord> {
    if line.trim().is_empty() {
        return Err(TimingProfilerError::BlankRecord { line: line_number });
    }

    let value = serde_json::from_str::<serde_json::Value>(line).map_err(|source| {
        TimingProfilerError::MalformedJson {
            line: line_number,
            message: source.to_string(),
        }
    })?;
    let object = value
        .as_object()
        .ok_or(TimingProfilerError::RecordNotObject { line: line_number })?;

    let schema_version = required_u64(object, FIELD_SCHEMA_VERSION, line_number)?;
    if schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(TimingProfilerError::UnsupportedSchemaVersion {
            line: line_number,
            version: schema_version,
            supported: SUPPORTED_SCHEMA_VERSION,
        });
    }

    Ok(TimingRecord {
        schema_version,
        test_name: required_non_empty_string(object, FIELD_TEST_NAME, line_number)?,
        span_kind: required_span_kind(object, line_number)?,
        operation: required_non_empty_string(object, FIELD_OPERATION, line_number)?,
        target: optional_string(object, FIELD_TARGET, line_number)?,
        outcome: required_outcome(object, line_number)?,
        elapsed_ms: u128::from(required_u64(object, FIELD_ELAPSED_MS, line_number)?),
    })
}

fn required_value<'a>(
    object: &'a serde_json::Map<String, serde_json::Value>,
    field: &'static str,
    line: usize,
) -> Result<&'a serde_json::Value> {
    object
        .get(field)
        .ok_or(TimingProfilerError::MissingField { line, field })
}

fn required_u64(
    object: &serde_json::Map<String, serde_json::Value>,
    field: &'static str,
    line: usize,
) -> Result<u64> {
    required_value(object, field, line)?
        .as_u64()
        .ok_or(TimingProfilerError::InvalidField {
            line,
            field,
            expected: if field == FIELD_SCHEMA_VERSION {
                EXPECTED_SCHEMA_VERSION
            } else {
                EXPECTED_UNSIGNED_INTEGER
            },
        })
}

fn required_non_empty_string(
    object: &serde_json::Map<String, serde_json::Value>,
    field: &'static str,
    line: usize,
) -> Result<String> {
    let value = required_value(object, field, line)?;
    let Some(text) = value.as_str() else {
        return Err(TimingProfilerError::InvalidField {
            line,
            field,
            expected: EXPECTED_NON_EMPTY_STRING,
        });
    };
    if text.trim().is_empty() {
        return Err(TimingProfilerError::InvalidField {
            line,
            field,
            expected: EXPECTED_NON_EMPTY_STRING,
        });
    }
    Ok(text.to_owned())
}

fn optional_string(
    object: &serde_json::Map<String, serde_json::Value>,
    field: &'static str,
    line: usize,
) -> Result<Option<String>> {
    match object.get(field) {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(TimingProfilerError::InvalidField {
            line,
            field,
            expected: EXPECTED_OPTIONAL_STRING,
        }),
    }
}

fn required_span_kind(
    object: &serde_json::Map<String, serde_json::Value>,
    line: usize,
) -> Result<TimingSpanKind> {
    let span_kind = required_non_empty_string(object, FIELD_SPAN_KIND, line)?;
    TimingSpanKind::parse(&span_kind).ok_or(TimingProfilerError::InvalidField {
        line,
        field: FIELD_SPAN_KIND,
        expected: "one of lifecycle, wait, action",
    })
}

fn required_outcome(
    object: &serde_json::Map<String, serde_json::Value>,
    line: usize,
) -> Result<TimingOutcome> {
    let outcome = required_non_empty_string(object, FIELD_OUTCOME, line)?;
    TimingOutcome::parse(&outcome).ok_or(TimingProfilerError::InvalidField {
        line,
        field: FIELD_OUTCOME,
        expected: "one of success, error, timeout, panic",
    })
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct ProfileBuilder {
    total_records: usize,
    total_elapsed_ms: u128,
    outcome_counts: OutcomeCounts,
    tests: std::collections::BTreeMap<String, MutableTestSummary>,
    operations: std::collections::BTreeMap<OperationKey, MutableOperationSummary>,
    lifecycle: std::collections::BTreeMap<String, MutableLifecycleSummary>,
    retry_pressure: std::collections::BTreeMap<String, MutableRetryTimingSummary>,
}

impl ProfileBuilder {
    fn record(&mut self, record: &TimingRecord) {
        self.total_records = self.total_records.saturating_add(1);
        self.total_elapsed_ms = self.total_elapsed_ms.saturating_add(record.elapsed_ms);
        self.outcome_counts.record(record.outcome);
        self.record_test(record);
        self.record_operation(record);
        self.record_lifecycle(record);
        self.record_retry_pressure(record);
    }

    fn record_test(&mut self, record: &TimingRecord) {
        let summary = self.tests.entry(record.test_name.clone()).or_default();
        summary.record(record);
    }

    fn record_operation(&mut self, record: &TimingRecord) {
        let key = OperationKey {
            span_kind: record.span_kind,
            operation: record.operation.clone(),
            target: record.target.clone(),
        };
        let summary = self.operations.entry(key).or_default();
        summary.record(record);
    }

    fn record_lifecycle(&mut self, record: &TimingRecord) {
        if record.span_kind != TimingSpanKind::Lifecycle {
            return;
        }
        let summary = self.lifecycle.entry(record.operation.clone()).or_default();
        summary.record(record);
    }

    fn record_retry_pressure(&mut self, record: &TimingRecord) {
        if record.span_kind != TimingSpanKind::Lifecycle {
            return;
        }
        if record.operation != RETRY_ATTEMPT_OPERATION {
            return;
        }
        let summary = self
            .retry_pressure
            .entry(record.test_name.clone())
            .or_default();
        summary.record(record);
    }

    fn finish(self) -> TimingProfile {
        let mut slow_tests = self
            .tests
            .into_iter()
            .map(|(test_name, summary)| summary.finish(test_name))
            .collect::<Vec<_>>();
        slow_tests.sort_by(compare_test_summaries);

        let mut slow_operations = self
            .operations
            .into_iter()
            .map(|(key, summary)| summary.finish(key))
            .collect::<Vec<_>>();
        slow_operations.sort_by(compare_operation_summaries);

        let mut lifecycle_breakdown = self
            .lifecycle
            .into_iter()
            .map(|(operation, summary)| summary.finish(operation))
            .collect::<Vec<_>>();
        lifecycle_breakdown.sort_by(compare_lifecycle_summaries);

        let mut retry_pressure = self
            .retry_pressure
            .into_iter()
            .map(|(test_name, summary)| summary.finish(test_name))
            .collect::<Vec<_>>();
        retry_pressure.sort_by(compare_retry_summaries);

        TimingProfile {
            total_records: self.total_records,
            total_elapsed_ms: self.total_elapsed_ms,
            outcome_counts: self.outcome_counts,
            slow_tests,
            slow_operations,
            lifecycle_breakdown,
            retry_pressure,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct MutableTestSummary {
    record_count: usize,
    total_elapsed_ms: u128,
    span_totals: SpanElapsedTotals,
    outcome_counts: OutcomeCounts,
}

impl MutableTestSummary {
    fn record(&mut self, record: &TimingRecord) {
        self.record_count = self.record_count.saturating_add(1);
        self.total_elapsed_ms = self.total_elapsed_ms.saturating_add(record.elapsed_ms);
        self.span_totals.record(record.span_kind, record.elapsed_ms);
        self.outcome_counts.record(record.outcome);
    }

    fn finish(self, test_name: String) -> TestTimingSummary {
        TestTimingSummary {
            test_name,
            record_count: self.record_count,
            total_elapsed_ms: self.total_elapsed_ms,
            span_totals: self.span_totals,
            outcome_counts: self.outcome_counts,
        }
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct OperationKey {
    span_kind: TimingSpanKind,
    operation: String,
    target: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct MutableOperationSummary {
    record_count: usize,
    total_elapsed_ms: u128,
    max_elapsed_ms: u128,
    outcome_counts: OutcomeCounts,
}

impl MutableOperationSummary {
    fn record(&mut self, record: &TimingRecord) {
        self.record_count = self.record_count.saturating_add(1);
        self.total_elapsed_ms = self.total_elapsed_ms.saturating_add(record.elapsed_ms);
        self.max_elapsed_ms = self.max_elapsed_ms.max(record.elapsed_ms);
        self.outcome_counts.record(record.outcome);
    }

    fn finish(self, key: OperationKey) -> OperationTimingSummary {
        OperationTimingSummary {
            span_kind: key.span_kind,
            operation: key.operation,
            target: key.target,
            record_count: self.record_count,
            total_elapsed_ms: self.total_elapsed_ms,
            max_elapsed_ms: self.max_elapsed_ms,
            outcome_counts: self.outcome_counts,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct MutableLifecycleSummary {
    record_count: usize,
    total_elapsed_ms: u128,
    max_elapsed_ms: u128,
    outcome_counts: OutcomeCounts,
}

impl MutableLifecycleSummary {
    fn record(&mut self, record: &TimingRecord) {
        self.record_count = self.record_count.saturating_add(1);
        self.total_elapsed_ms = self.total_elapsed_ms.saturating_add(record.elapsed_ms);
        self.max_elapsed_ms = self.max_elapsed_ms.max(record.elapsed_ms);
        self.outcome_counts.record(record.outcome);
    }

    fn finish(self, operation: String) -> LifecycleTimingSummary {
        LifecycleTimingSummary {
            operation,
            record_count: self.record_count,
            total_elapsed_ms: self.total_elapsed_ms,
            max_elapsed_ms: self.max_elapsed_ms,
            outcome_counts: self.outcome_counts,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct MutableRetryTimingSummary {
    attempt_count: usize,
    failed_attempts: usize,
    total_elapsed_ms: u128,
    final_outcome: TimingOutcome,
}

impl Default for MutableRetryTimingSummary {
    fn default() -> Self {
        Self {
            attempt_count: 0,
            failed_attempts: 0,
            total_elapsed_ms: 0,
            final_outcome: TimingOutcome::Success,
        }
    }
}

impl MutableRetryTimingSummary {
    fn record(&mut self, record: &TimingRecord) {
        self.attempt_count = self.attempt_count.saturating_add(1);
        self.total_elapsed_ms = self.total_elapsed_ms.saturating_add(record.elapsed_ms);
        if record.outcome != TimingOutcome::Success {
            self.failed_attempts = self.failed_attempts.saturating_add(1);
        }
        self.final_outcome = record.outcome;
    }

    fn finish(self, test_name: String) -> RetryTimingSummary {
        RetryTimingSummary {
            test_name,
            attempt_count: self.attempt_count,
            failed_attempts: self.failed_attempts,
            total_elapsed_ms: self.total_elapsed_ms,
            final_outcome: self.final_outcome,
        }
    }
}

fn compare_test_summaries(
    left: &TestTimingSummary,
    right: &TestTimingSummary,
) -> std::cmp::Ordering {
    right
        .total_elapsed_ms
        .cmp(&left.total_elapsed_ms)
        .then_with(|| left.test_name.cmp(&right.test_name))
}

fn compare_operation_summaries(
    left: &OperationTimingSummary,
    right: &OperationTimingSummary,
) -> std::cmp::Ordering {
    right
        .total_elapsed_ms
        .cmp(&left.total_elapsed_ms)
        .then_with(|| left.span_kind.cmp(&right.span_kind))
        .then_with(|| left.operation.cmp(&right.operation))
        .then_with(|| left.target.cmp(&right.target))
}

fn compare_lifecycle_summaries(
    left: &LifecycleTimingSummary,
    right: &LifecycleTimingSummary,
) -> std::cmp::Ordering {
    right
        .total_elapsed_ms
        .cmp(&left.total_elapsed_ms)
        .then_with(|| left.operation.cmp(&right.operation))
}

fn compare_retry_summaries(
    left: &RetryTimingSummary,
    right: &RetryTimingSummary,
) -> std::cmp::Ordering {
    right
        .attempt_count
        .cmp(&left.attempt_count)
        .then_with(|| right.failed_attempts.cmp(&left.failed_attempts))
        .then_with(|| right.total_elapsed_ms.cmp(&left.total_elapsed_ms))
        .then_with(|| left.test_name.cmp(&right.test_name))
}

fn effective_hotspot_limit(hotspot_limit: usize) -> usize {
    if hotspot_limit == 0 {
        DEFAULT_REPORT_HOTSPOT_LIMIT
    } else {
        hotspot_limit
    }
}

fn append_slow_tests(report: &mut String, summaries: &[TestTimingSummary], limit: usize) {
    report.push_str(
        "\n### slow tests\n\n| elapsed_ms | records | lifecycle_ms | wait_ms | action_ms | errors | timeouts | panics | test |\n|---:|---:|---:|---:|---:|---:|---:|---:|---|\n",
    );
    for summary in summaries.iter().take(limit) {
        report.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            summary.total_elapsed_ms,
            summary.record_count,
            summary.span_totals.lifecycle_ms,
            summary.span_totals.wait_ms,
            summary.span_totals.action_ms,
            summary.outcome_counts.error,
            summary.outcome_counts.timeout,
            summary.outcome_counts.panic,
            markdown_cell(&summary.test_name),
        ));
    }
}

fn append_slow_operations(report: &mut String, summaries: &[OperationTimingSummary], limit: usize) {
    report.push_str(
        "\n### slow operations and selectors\n\n| elapsed_ms | max_ms | records | span | operation | target | errors | timeouts | panics |\n|---:|---:|---:|---|---|---|---:|---:|---:|\n",
    );
    for summary in summaries.iter().take(limit) {
        let target = summary.target.as_deref().unwrap_or(ABSENT_TARGET_LABEL);
        report.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            summary.total_elapsed_ms,
            summary.max_elapsed_ms,
            summary.record_count,
            summary.span_kind.as_str(),
            markdown_cell(&summary.operation),
            markdown_cell(target),
            summary.outcome_counts.error,
            summary.outcome_counts.timeout,
            summary.outcome_counts.panic,
        ));
    }
}

fn append_lifecycle_breakdown(
    report: &mut String,
    summaries: &[LifecycleTimingSummary],
    limit: usize,
) {
    report.push_str(
        "\n### lifecycle breakdown\n\n| elapsed_ms | max_ms | records | operation | errors | timeouts | panics |\n|---:|---:|---:|---|---:|---:|---:|\n",
    );
    for summary in summaries.iter().take(limit) {
        report.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} |\n",
            summary.total_elapsed_ms,
            summary.max_elapsed_ms,
            summary.record_count,
            markdown_cell(&summary.operation),
            summary.outcome_counts.error,
            summary.outcome_counts.timeout,
            summary.outcome_counts.panic,
        ));
    }
}

fn append_retry_pressure(report: &mut String, summaries: &[RetryTimingSummary], limit: usize) {
    report.push_str(
        "\n### retry pressure\n\n| attempts | failed_attempts | elapsed_ms | final_outcome | test |\n|---:|---:|---:|---|---|\n",
    );
    for summary in summaries.iter().take(limit) {
        report.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            summary.attempt_count,
            summary.failed_attempts,
            summary.total_elapsed_ms,
            summary.final_outcome.as_str(),
            markdown_cell(&summary.test_name),
        ));
    }
}

fn markdown_cell(value: &str) -> String {
    value.replace('|', r"\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTION_MS: u128 = 25;
    const BODY_MS: u128 = 250;
    const EXPECTED_ERROR_COUNT: usize = 1;
    const EXPECTED_RECORD_COUNT: usize = 6;
    const EXPECTED_RETRY_ATTEMPTS: usize = 2;
    const EXPECTED_RETRY_ELAPSED_MS: u128 = 200;
    const EXPECTED_REPORT_TIMEOUTS: usize = 2;
    const FIRST_INDEX: usize = 0;
    const HOTSPOT_LIMIT: usize = 3;
    const RETRY_FIRST_ATTEMPT_MS: u128 = 90;
    const RETRY_SECOND_ATTEMPT_MS: u128 = 110;
    const SECOND_INDEX: usize = 1;
    const SETUP_MS: u128 = 75;
    const SLOW_WAIT_MS: u128 = 300;
    const TIED_TOTAL_MS: u128 = 100;
    const TIMEOUT_WAIT_MS: u128 = 40;

    #[test]
    fn aggregates_timing_records_with_stable_tie_breaks() {
        let records = vec![
            record(
                "bravo_test",
                TimingSpanKind::Wait,
                "wait_for_selector",
                Some(".dock-tab"),
                TimingOutcome::Success,
                TIED_TOTAL_MS,
            ),
            record(
                "alpha_test",
                TimingSpanKind::Action,
                "click_by_test_id",
                Some("apply-button"),
                TimingOutcome::Error,
                TIED_TOTAL_MS,
            ),
            record(
                "slow_test",
                TimingSpanKind::Wait,
                "wait_for_text",
                None,
                TimingOutcome::Success,
                SLOW_WAIT_MS,
            ),
            record(
                "slow_test",
                TimingSpanKind::Lifecycle,
                "body",
                None,
                TimingOutcome::Success,
                BODY_MS,
            ),
            record(
                "retry_pressure_test",
                TimingSpanKind::Lifecycle,
                RETRY_ATTEMPT_OPERATION,
                Some("attempt=1/2"),
                TimingOutcome::Timeout,
                RETRY_FIRST_ATTEMPT_MS,
            ),
            record(
                "retry_pressure_test",
                TimingSpanKind::Lifecycle,
                RETRY_ATTEMPT_OPERATION,
                Some("attempt=2/2"),
                TimingOutcome::Success,
                RETRY_SECOND_ATTEMPT_MS,
            ),
        ];

        let profile = profile_timing_records(&records).expect("profile builds");

        assert_eq!(profile.total_records, EXPECTED_RECORD_COUNT);
        assert_eq!(profile.outcome_counts.error, EXPECTED_ERROR_COUNT);
        assert_eq!(profile.outcome_counts.timeout, EXPECTED_ERROR_COUNT);
        assert_eq!(profile.slow_tests[FIRST_INDEX].test_name, "slow_test");
        assert_eq!(
            profile.slow_tests[SECOND_INDEX].test_name,
            "retry_pressure_test"
        );
        assert_eq!(
            profile.retry_pressure[FIRST_INDEX].test_name,
            "retry_pressure_test"
        );
        assert_eq!(
            profile.retry_pressure[FIRST_INDEX].attempt_count,
            EXPECTED_RETRY_ATTEMPTS
        );
        assert_eq!(
            profile.retry_pressure[FIRST_INDEX].failed_attempts,
            EXPECTED_ERROR_COUNT
        );
        assert!(profile.slow_operations[FIRST_INDEX].total_elapsed_ms >= SLOW_WAIT_MS);
    }

    #[test]
    fn renders_advisory_report_with_hotspots_and_breakdowns() {
        let jsonl = valid_jsonl_fixture();

        let report = render_timing_report_from_jsonl(
            &jsonl,
            ReportOptions {
                hotspot_limit: HOTSPOT_LIMIT,
            },
        )
        .expect("report renders");

        assert!(report.contains("advisory timing telemetry"));
        assert!(report.contains("### slow tests"));
        assert!(report.contains("### slow operations and selectors"));
        assert!(report.contains("### lifecycle breakdown"));
        assert!(report.contains("### retry pressure"));
        assert!(report.contains("wait_for_selector"));
        assert!(report.contains(".dock-tab"));
        assert!(report.contains("retry_pressure_test"));
        assert!(report.contains(&format!(
            "| {EXPECTED_RETRY_ATTEMPTS} | {EXPECTED_ERROR_COUNT} | {EXPECTED_RETRY_ELAPSED_MS} | success | retry_pressure_test |"
        )));
        assert!(report.contains(&format!("timeouts={EXPECTED_REPORT_TIMEOUTS}")));
    }

    #[test]
    fn rejects_malformed_jsonl() {
        let error = parse_timing_records_jsonl("not-json").expect_err("malformed JSONL fails");

        assert!(matches!(error, TimingProfilerError::MalformedJson { .. }));
    }

    #[test]
    fn rejects_missing_required_fields() {
        let jsonl = r#"{"schema_version":1,"test_name":"missing-fields"}"#;

        let error = parse_timing_records_jsonl(jsonl).expect_err("missing fields fail");

        assert!(matches!(
            error,
            TimingProfilerError::MissingField {
                field: FIELD_SPAN_KIND,
                ..
            }
        ));
    }

    #[test]
    fn rejects_unsupported_schema_versions() {
        const UNSUPPORTED_SCHEMA_VERSION: u64 = 2;
        let jsonl = format!(
            r#"{{"schema_version":{UNSUPPORTED_SCHEMA_VERSION},"test_name":"test","span_kind":"wait","operation":"wait_for_text","outcome":"success","elapsed_ms":{SLOW_WAIT_MS}}}"#
        );

        let error = parse_timing_records_jsonl(&jsonl).expect_err("unsupported schema fails");

        assert!(matches!(
            error,
            TimingProfilerError::UnsupportedSchemaVersion {
                version: UNSUPPORTED_SCHEMA_VERSION,
                ..
            }
        ));
    }

    #[test]
    fn rejects_empty_timing_input() {
        let error = parse_timing_records_jsonl("\n ").expect_err("empty input fails");

        assert_eq!(error, TimingProfilerError::EmptyInput);
    }

    fn valid_jsonl_fixture() -> String {
        [
            json_line(
                "slow_test",
                SPAN_KIND_WAIT,
                "wait_for_selector",
                Some(".dock-tab"),
                OUTCOME_SUCCESS,
                SLOW_WAIT_MS,
            ),
            json_line(
                "slow_test",
                SPAN_KIND_LIFECYCLE,
                "body",
                None,
                OUTCOME_SUCCESS,
                BODY_MS,
            ),
            json_line(
                "setup_test",
                SPAN_KIND_LIFECYCLE,
                "setup",
                None,
                OUTCOME_SUCCESS,
                SETUP_MS,
            ),
            json_line(
                "click_test",
                SPAN_KIND_ACTION,
                "click_by_test_id",
                Some("apply-button"),
                OUTCOME_ERROR,
                ACTION_MS,
            ),
            json_line(
                "timeout_test",
                SPAN_KIND_WAIT,
                "wait_for_app_idle",
                None,
                OUTCOME_TIMEOUT,
                TIMEOUT_WAIT_MS,
            ),
            json_line(
                "retry_pressure_test",
                SPAN_KIND_LIFECYCLE,
                RETRY_ATTEMPT_OPERATION,
                Some("attempt=1/2"),
                OUTCOME_TIMEOUT,
                RETRY_FIRST_ATTEMPT_MS,
            ),
            json_line(
                "retry_pressure_test",
                SPAN_KIND_LIFECYCLE,
                RETRY_ATTEMPT_OPERATION,
                Some("attempt=2/2"),
                OUTCOME_SUCCESS,
                RETRY_SECOND_ATTEMPT_MS,
            ),
        ]
        .join("\n")
    }

    fn record(
        test_name: &str,
        span_kind: TimingSpanKind,
        operation: &str,
        target: Option<&str>,
        outcome: TimingOutcome,
        elapsed_ms: u128,
    ) -> TimingRecord {
        TimingRecord {
            schema_version: SUPPORTED_SCHEMA_VERSION,
            test_name: test_name.to_owned(),
            span_kind,
            operation: operation.to_owned(),
            target: target.map(str::to_owned),
            outcome,
            elapsed_ms,
        }
    }

    fn json_line(
        test_name: &str,
        span_kind: &str,
        operation: &str,
        target: Option<&str>,
        outcome: &str,
        elapsed_ms: u128,
    ) -> String {
        let target_fragment = target
            .map(|target| format!(r#", "target":"{target}""#))
            .unwrap_or_default();
        format!(
            r#"{{"schema_version":{SUPPORTED_SCHEMA_VERSION},"test_name":"{test_name}","span_kind":"{span_kind}","operation":"{operation}"{target_fragment},"outcome":"{outcome}","elapsed_ms":{elapsed_ms}}}"#
        )
    }
}
