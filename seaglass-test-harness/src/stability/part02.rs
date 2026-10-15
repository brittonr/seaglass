pub fn validate_retry_record(record: &RetryRecord) -> Result<(), RetryEvidenceError> {
    if record.schema_version != RETRY_SCHEMA_VERSION {
        return Err(RetryEvidenceError::UnsupportedSchema {
            expected: RETRY_SCHEMA_VERSION,
            actual: record.schema_version,
        });
    }
    if record.test_name.trim().is_empty() {
        return Err(RetryEvidenceError::EmptyTestName);
    }
    validate_attempt_bounds(record.attempt, record.max_attempts)?;
    validate_outcome_class(record.attempt, record.outcome, record.failure_class)
}

pub fn parse_retry_record_json_line(
    line: &str,
    line_number: u64,
) -> Result<RetryRecord, RetryEvidenceError> {
    let record = serde_json::from_str::<RetryRecord>(line).map_err(|source| {
        RetryEvidenceError::MalformedRecord {
            line: line_number,
            source,
        }
    })?;
    validate_retry_record(&record)?;
    Ok(record)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
pub fn flake_report(records: &[RetryRecord], budget: FlakeBudget) -> FlakeReport {
    let mut grouped: std::collections::BTreeMap<String, Vec<RetryRecord>> = std::collections::BTreeMap::new();
    for record in records {
        grouped
            .entry(record.test_name.clone())
            .or_default()
            .push(record.clone());
    }

    let mut tests = Vec::with_capacity(grouped.len());
    let mut first_pass_tests = 0_u32;
    let mut retry_pass_tests = 0_u32;
    let mut retry_failure_tests = 0_u32;
    let mut class_counts = std::collections::BTreeMap::new();

    for (test_name, mut test_records) in grouped {
        test_records.sort_by_key(|record| record.attempt);
        let summary = summarize_test(&test_name, &test_records);
        match summary.final_status {
            RetryFinalStatus::FirstPass => first_pass_tests = first_pass_tests.saturating_add(1),
            RetryFinalStatus::RetryPass => retry_pass_tests = retry_pass_tests.saturating_add(1),
            RetryFinalStatus::RetryExhausted => {
                retry_failure_tests = retry_failure_tests.saturating_add(1);
            }
        }
        for class in &summary.failure_classes {
            add_class_count(&mut class_counts, class.failure_class, class.count);
        }
        tests.push(summary);
    }

    tests.sort_by(compare_test_summaries);
    let failure_classes = class_counts_to_summaries(&class_counts);
    let timed_out_failure_count = class_count(&class_counts, RetryFailureClass::Timeout);
    let error_failures = class_count(&class_counts, RetryFailureClass::Error);
    let panic_failures = class_count(&class_counts, RetryFailureClass::Panic);
    let summary = FlakeSummary {
        total_records: usize_to_u32(records.len()),
        total_tests: usize_to_u32(tests.len()),
        first_pass_tests,
        retry_pass_tests,
        retry_failure_tests,
        timeout_failures: timed_out_failure_count,
        error_failures,
        panic_failures,
    };
    let budget = evaluate_budget(&summary, budget);
    FlakeReport {
        summary,
        tests,
        failure_classes,
        budget,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
pub fn render_flake_report(report: &FlakeReport) -> String {
    let mut output = String::new();
    push_line(&mut output, "Retry flake report");
    push_line(
        &mut output,
        &format!("budget_mode: {}", report.budget.mode.as_str()),
    );
    push_line(
        &mut output,
        &format!(
            "budget_status: {}",
            gate_status_label(report.budget.gate_pass)
        ),
    );
    push_line(&mut output, "summary:");
    push_line(
        &mut output,
        &format!("  total_records: {}", report.summary.total_records),
    );
    push_line(
        &mut output,
        &format!("  total_tests: {}", report.summary.total_tests),
    );
    push_line(
        &mut output,
        &format!("  first_pass_tests: {}", report.summary.first_pass_tests),
    );
    push_line(
        &mut output,
        &format!("  retry_pass_tests: {}", report.summary.retry_pass_tests),
    );
    push_line(
        &mut output,
        &format!(
            "  retry_failure_tests: {}",
            report.summary.retry_failure_tests
        ),
    );
    push_line(
        &mut output,
        &format!("  timeout_failures: {}", report.summary.timeout_failures),
    );
    push_line(
        &mut output,
        &format!("  error_failures: {}", report.summary.error_failures),
    );
    push_line(
        &mut output,
        &format!("  panic_failures: {}", report.summary.panic_failures),
    );
    push_line(&mut output, "failure_classes:");
    push_failure_classes(&mut output, &report.failure_classes);
    push_line(&mut output, "tests:");
    push_tests(&mut output, &report.tests);
    push_line(&mut output, "budget_violations:");
    push_budget_violations(&mut output, &report.budget.violations);
    output
}

pub fn default_retry_jsonl_path() -> std::path::PathBuf {
    let manifest_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    match manifest_dir.parent() {
        Some(workspace_root) => workspace_root.join(DEFAULT_RETRY_JSONL),
        None => std::path::PathBuf::from(DEFAULT_RETRY_JSONL),
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambient_env, reason = "the imperative shell captures optional process configuration and passes validated facts into deterministic helpers"))]
pub fn retry_jsonl_path_from_env_or_default() -> std::path::PathBuf {
    match std::env::var_os(RETRY_JSONL_ENV) {
        Some(path) if !path.is_empty() => std::path::PathBuf::from(path),
        Some(_) | None => default_retry_jsonl_path(),
    }
}

pub fn append_retry_records(path: &std::path::Path, records: &[RetryRecord]) -> io::Result<()> {
    if records.is_empty() {
        return Ok(());
    }
    let _guard = RETRY_WRITE_LOCK
        .lock()
        .map_err(|_| io::Error::other("retry writer lock poisoned"))?;
    append_retry_records_locked(path, records)
}

pub fn read_retry_records(path: &std::path::Path) -> Result<Vec<RetryRecord>, RetryEvidenceError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let file = fs::File::open(path)?;
    let reader = io::BufReader::new(file);
    let mut records = Vec::with_capacity(RETRY_RECORD_INITIAL_CAPACITY);
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let line_number = u64::try_from(index.saturating_add(1))
            .map_err(|_| RetryEvidenceError::LineNumberOverflow)?;
        records.push(parse_retry_record_json_line(&line, line_number)?);
    }
    Ok(records)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn validate_attempt_facts(
    test_name: &str,
    max_attempts: u32,
    attempts: &[RetryAttemptFact],
) -> Result<(), RetryEvidenceError> {
    if test_name.trim().is_empty() {
        return Err(RetryEvidenceError::EmptyTestName);
    }
    if attempts.is_empty() {
        return Err(RetryEvidenceError::EmptyAttempts);
    }
    for (index, attempt) in attempts.iter().enumerate() {
        let expected = usize_to_u32(index).saturating_add(FIRST_ATTEMPT);
        if attempt.attempt != expected {
            return Err(RetryEvidenceError::NonSequentialAttempt {
                expected,
                actual: attempt.attempt,
            });
        }
        validate_attempt_bounds(attempt.attempt, max_attempts)?;
        validate_outcome_class(attempt.attempt, attempt.outcome, attempt.failure_class)?;
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
const fn validate_attempt_bounds(attempt: u32, max_attempts: u32) -> Result<(), RetryEvidenceError> {
    if attempt < FIRST_ATTEMPT || max_attempts < FIRST_ATTEMPT || attempt > max_attempts {
        return Err(RetryEvidenceError::InvalidAttempt {
            attempt,
            max_attempts,
        });
    }
    Ok(())
}

const fn validate_outcome_class(
    attempt: u32,
    outcome: RetryOutcome,
    failure_class: Option<RetryFailureClass>,
) -> Result<(), RetryEvidenceError> {
    match (outcome, failure_class) {
        (RetryOutcome::Success, Some(_)) => {
            Err(RetryEvidenceError::UnexpectedFailureClass { attempt })
        }
        (RetryOutcome::Failure, None) => Err(RetryEvidenceError::MissingFailureClass { attempt }),
        _ => Ok(()),
    }
}

const fn final_status_for_attempts(
    attempts: &[RetryAttemptFact],
) -> Result<RetryFinalStatus, RetryEvidenceError> {
    let Some(last) = attempts.last() else {
        return Err(RetryEvidenceError::EmptyAttempts);
    };
    match (last.outcome, last.attempt) {
        (RetryOutcome::Success, FIRST_ATTEMPT) => Ok(RetryFinalStatus::FirstPass),
        (RetryOutcome::Success, _) => Ok(RetryFinalStatus::RetryPass),
        (RetryOutcome::Failure, _) => Ok(RetryFinalStatus::RetryExhausted),
    }
}
