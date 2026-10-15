#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn summarize_test(test_name: &str, records: &[RetryRecord]) -> TestFlakeSummary {
    let final_status = records
        .last()
        .map(|record| record.final_status)
        .unwrap_or(RetryFinalStatus::FirstPass);
    let mut failed_attempts = 0_u32;
    let mut classes = std::collections::BTreeMap::new();
    for record in records {
        if record.outcome != RetryOutcome::Failure {
            continue;
        }
        failed_attempts = failed_attempts.saturating_add(1);
        if let Some(class) = record.failure_class {
            add_class_count(&mut classes, class, 1);
        }
    }
    TestFlakeSummary {
        test_name: test_name.to_owned(),
        final_status,
        attempts: usize_to_u32(records.len()),
        failed_attempts,
        failure_classes: class_counts_to_summaries(&classes),
    }
}

fn compare_test_summaries(left: &TestFlakeSummary, right: &TestFlakeSummary) -> std::cmp::Ordering {
    right
        .attempts
        .cmp(&left.attempts)
        .then_with(|| right.failed_attempts.cmp(&left.failed_attempts))
        .then_with(|| {
            failure_class_label(first_failure_class(left))
                .cmp(failure_class_label(first_failure_class(right)))
        })
        .then_with(|| left.test_name.cmp(&right.test_name))
}

fn first_failure_class(summary: &TestFlakeSummary) -> Option<RetryFailureClass> {
    summary
        .failure_classes
        .first()
        .map(|class_summary| class_summary.failure_class)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::assertion_density, reason = "fallible shell and test helpers preserve structured failure evidence; assertions would replace required errors with panics"))]
fn evaluate_budget(summary: &FlakeSummary, budget: FlakeBudget) -> BudgetEvaluation {
    let mut violations = Vec::new();
    push_budget_violation(
        &mut violations,
        METRIC_RETRY_PASS,
        summary.retry_pass_tests,
        budget.retry_pass_limit,
    );
    push_budget_violation(
        &mut violations,
        METRIC_RETRY_FAILURE,
        summary.retry_failure_tests,
        budget.retry_failure_limit,
    );
    push_budget_violation(
        &mut violations,
        METRIC_TIMEOUT_FAILURES,
        summary.timeout_failures,
        budget.timeout_limit,
    );
    push_budget_violation(
        &mut violations,
        METRIC_PANIC_FAILURES,
        summary.panic_failures,
        budget.panic_limit,
    );
    let is_gate_pass = budget.mode == FlakeBudgetMode::Advisory || violations.is_empty();
    BudgetEvaluation {
        mode: budget.mode,
        gate_pass: is_gate_pass,
        violations,
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::ambiguous_params, reason = "parameter roles are fixed by the compatibility API and positive and negative adapter tests cover invalid role values"))]
fn push_budget_violation(
    violations: &mut Vec<BudgetViolation>,
    metric: &str,
    observed: u32,
    maximum_count: u32,
) {
    if observed <= maximum_count {
        return;
    }
    violations.push(BudgetViolation {
        metric: metric.to_owned(),
        observed,
        limit: maximum_count,
    });
}

fn add_class_count(
    counts: &mut std::collections::BTreeMap<RetryFailureClass, u32>,
    failure_class: RetryFailureClass,
    amount: u32,
) {
    let entry = counts.entry(failure_class).or_insert(0);
    *entry = entry.saturating_add(amount);
}

fn class_counts_to_summaries(
    counts: &std::collections::BTreeMap<RetryFailureClass, u32>,
) -> Vec<FailureClassSummary> {
    counts
        .iter()
        .map(|(failure_class, count)| FailureClassSummary {
            failure_class: *failure_class,
            count: *count,
        })
        .collect()
}

fn class_count(counts: &std::collections::BTreeMap<RetryFailureClass, u32>, failure_class: RetryFailureClass) -> u32 {
    counts.get(&failure_class).copied().unwrap_or(0)
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_failure_classes(output: &mut String, classes: &[FailureClassSummary]) {
    if classes.is_empty() {
        push_line(output, "  none");
        return;
    }
    for class in classes {
        push_line(
            output,
            &format!(
                "  - class: {} count: {}",
                failure_class_label(Some(class.failure_class)),
                class.count
            ),
        );
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_tests(output: &mut String, tests: &[TestFlakeSummary]) {
    if tests.is_empty() {
        push_line(output, "  none");
        return;
    }
    for test in tests {
        push_line(
            output,
            &format!(
                "  - test: {} status: {} attempts: {} failed_attempts: {} classes: {}",
                test.test_name,
                final_status_label(test.final_status),
                test.attempts,
                test.failed_attempts,
                class_list_label(&test.failure_classes)
            ),
        );
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_budget_violations(output: &mut String, violations: &[BudgetViolation]) {
    if violations.is_empty() {
        push_line(output, "  none");
        return;
    }
    for violation in violations {
        push_line(
            output,
            &format!(
                "  - metric: {} observed: {} limit: {}",
                violation.metric, violation.observed, violation.limit
            ),
        );
    }
}

fn class_list_label(classes: &[FailureClassSummary]) -> String {
    if classes.is_empty() {
        return "none".to_owned();
    }
    let mut label = String::new();
    for (index, class) in classes.iter().enumerate() {
        if index > 0 {
            label.push(',');
        }
        label.push_str(failure_class_label(Some(class.failure_class)));
        label.push(':');
        label.push_str(&class.count.to_string());
    }
    label
}

fn gate_status_label(is_gate_pass: bool) -> &'static str {
    if is_gate_pass { "pass" } else { "fail" }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::fragile_exhaustive_enum_match, reason = "the matched enum is a closed internal protocol domain with positive and negative fixture coverage"))]
const fn final_status_label(status: RetryFinalStatus) -> &'static str {
    match status {
        RetryFinalStatus::FirstPass => "first_pass",
        RetryFinalStatus::RetryPass => "retry_pass",
        RetryFinalStatus::RetryExhausted => "retry_exhausted",
    }
}

const fn failure_class_label(failure_class: Option<RetryFailureClass>) -> &'static str {
    match failure_class {
        Some(RetryFailureClass::Timeout) => "timeout",
        Some(RetryFailureClass::Error) => "error",
        Some(RetryFailureClass::Panic) => "panic",
        None => "none",
    }
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::borrowed_argument_types, reason = "the helper appends in place and therefore requires mutable owned collection capacity that a slice or str cannot provide"))]
fn push_line(output: &mut String, line: &str) {
    output.push_str(line);
    output.push('\n');
}

fn append_retry_records_locked(path: &std::path::Path, records: &[RetryRecord]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    for record in records {
        serde_json::to_writer(&mut file, record).map_err(io::Error::other)?;
        file.write_all(b"\n")?;
    }
    Ok(())
}

#[cfg_attr(any(dylint, dylint_lib = "tigerstyle"), allow(tigerstyle::missing_const_fn, reason = "the pinned compiler rejects const evaluation because this helper implements a trait or calls non-const library operations"))]
fn usize_to_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(converted) => converted,
        Err(_) => u32::MAX,
    }
}

#[cfg(test)]
mod tests;
