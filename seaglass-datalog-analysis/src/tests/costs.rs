//! Cost measurement for the prototype. Ignored by default: it prints numbers for the
//! evaluation record in `docs/datalog-validation-evaluation.md` and asserts only that the
//! run stays inside budget.

use super::*;
use std::time::Instant;

#[test]
#[ignore = "prints measured costs; run with --run-ignored and record the numbers"]
fn measured_costs_for_a_long_recursive_chain() {
    const NODES: i64 = 400;
    let pairs = (0..NODES)
        .map(|node| (Some(node), Some(node + 1)))
        .collect::<Vec<_>>();
    let relation = edges(&pairs);

    let extraction = Instant::now();
    let rows = relation.row_count();
    let extraction_elapsed = extraction.elapsed();

    let evaluation = Instant::now();
    let report = analyze(Request {
        program: &closure_program(),
        revisions: &revisions(),
        inputs: &complete(relation),
        limits: Limits::standard(),
        disclosure: Disclosure::Withheld,
    });
    let evaluation_elapsed = evaluation.elapsed();

    let explanation = Instant::now();
    let steps: usize = report
        .violations
        .iter()
        .map(|violation| violation.explanation.steps.len())
        .sum();
    let explanation_elapsed = explanation.elapsed();

    assert_eq!(report.violation_count, 0, "a chain has no cycles");
    println!(
        "rows={rows} outcome={:?} violations={} derived_tuples={} work={} evaluation_ms={} snapshot_ms={} explanation_scan_ms={} explanation_steps={}",
        report.outcome,
        report.violation_count,
        report.stats.derived_tuples,
        report.stats.work,
        evaluation_elapsed.as_millis(),
        extraction_elapsed.as_millis(),
        explanation_elapsed.as_millis(),
        steps
    );
    assert!(matches!(
        report.outcome,
        Outcome::NoViolations | Outcome::Violations
    ));
}

#[test]
#[ignore = "prints measured costs; run with --run-ignored and record the numbers"]
fn measured_cost_of_one_large_cycle() {
    const NODES: i64 = 200;
    let mut pairs = (0..NODES)
        .map(|node| (Some(node), Some(node + 1)))
        .collect::<Vec<_>>();
    pairs.push((Some(NODES), Some(0)));
    let relation = edges(&pairs);
    let cycle_rows = relation.row_count();

    let evaluation = Instant::now();
    let report = analyze(Request {
        program: &closure_program(),
        revisions: &revisions(),
        inputs: &complete(relation),
        limits: Limits::standard(),
        disclosure: Disclosure::Withheld,
    });
    let evaluation_elapsed = evaluation.elapsed();
    let steps: usize = report
        .violations
        .iter()
        .map(|violation| violation.explanation.steps.len())
        .sum();
    let listed = report.violations.len();
    let report_bytes = serde_json::to_vec(&report)
        .expect("report serializes")
        .len();
    println!(
        "cycle_rows={} violations={} listed={} omitted={} steps={} evaluation_ms={} report_bytes={}",
        cycle_rows,
        report.violation_count,
        listed,
        report.omitted_violations,
        steps,
        evaluation_elapsed.as_millis(),
        report_bytes
    );
    assert!(list_consistent(&report));
}

fn list_consistent(report: &AnalysisReport) -> bool {
    let listed = u64::try_from(report.violations.len()).ok();
    listed
        .and_then(|listed| listed.checked_add(report.omitted_violations))
        == Some(report.violation_count)
        && u64::try_from(report.violations.len()).unwrap_or(u64::MAX)
            <= u64::from(super::DEFAULT_MAX_LISTED_VIOLATIONS)
}
