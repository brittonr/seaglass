//! Bounds, explanations, multiplicity and disclosure.

use super::*;

/// A chain `0 -> 1 -> ... -> length-1 -> 0`, one cycle through every node.
fn ring(length: i64) -> Relation {
    let pairs: Vec<(Option<i64>, Option<i64>)> = (0..length)
        .map(|node| (Some(node), Some((node + 1) % length)))
        .collect();
    edges(&pairs)
}

fn exhausted(report: &AnalysisReport) -> Resource {
    assert!(!report.outcome.is_pass());
    assert!(!report.outcome.is_complete());
    assert_eq!(
        report.violations.len(),
        0,
        "unfinished analysis lists nothing"
    );
    match report.outcome {
        Outcome::Exhausted { resource, .. } => resource,
        ref other => panic!("expected exhaustion, got {other:?}"),
    }
}

#[test]
fn each_budget_stops_evaluation_explicitly() {
    let program = closure_program();
    let slots = complete(ring(8));
    let mut limits = Limits::standard();
    limits.max_work = 10;
    assert_eq!(exhausted(&run(&program, &slots, limits)), Resource::Work);

    let mut limits = Limits::standard();
    limits.max_derived_tuples = 20;
    assert_eq!(
        exhausted(&run(&program, &slots, limits)),
        Resource::DerivedTuples
    );

    let mut limits = Limits::standard();
    limits.max_input_facts = 7;
    assert_eq!(
        exhausted(&run(&program, &slots, limits)),
        Resource::InputFacts
    );

    let mut limits = Limits::standard();
    limits.max_memory_bytes = 4_096;
    assert_eq!(exhausted(&run(&program, &slots, limits)), Resource::Memory);

    let complete_run = run_standard(&program, &slots);
    assert_eq!(complete_run.outcome, Outcome::Violations);
    assert_eq!(complete_run.violation_count, 8);
    assert_eq!(complete_run.stats.derived_tuples, 64 + 8);
}

#[test]
fn explanation_truncation_is_distinct_from_incomplete_evaluation() {
    let program = closure_program();
    let slots = complete(ring(6));
    let mut limits = Limits::standard();
    limits.max_explanation_steps = 3;
    limits.max_listed_violations = 2;
    let report = run(&program, &slots, limits);
    assert_eq!(report.outcome, Outcome::Violations);
    assert!(report.outcome.is_complete());
    assert_eq!(report.violation_count, 6);
    assert_eq!(report.violations.len(), 2);
    assert_eq!(report.omitted_violations, 4);
    for violation in &report.violations {
        assert_eq!(violation.explanation.steps.len(), 3);
        assert_eq!(
            violation.explanation.completeness,
            ExplanationCompleteness::Truncated { max_steps: 3 }
        );
        assert!(violation
            .explanation
            .steps
            .iter()
            .flat_map(|step| &step.premises)
            .any(Option::is_none));
    }
    let full = run_standard(&program, &slots);
    let explanation = &full
        .violations
        .first()
        .expect("ring has violations")
        .explanation;
    assert_eq!(explanation.completeness, ExplanationCompleteness::Complete);
    assert_eq!(
        explanation.records.len(),
        6,
        "a ring cycle is supported by every edge"
    );
    assert!(explanation
        .steps
        .iter()
        .flat_map(|step| &step.premises)
        .all(Option::is_some));
}

#[test]
fn explanations_name_rules_records_and_original_rows() {
    let report = run_standard(&closure_program(), &complete(edges(&[(Some(4), Some(4))])));
    let violation = report.violations.first().expect("self loop is a cycle");
    let steps = &violation.explanation.steps;
    let rules: Vec<&str> = steps
        .iter()
        .filter_map(|step| match &step.derivation {
            Derivation::Rule { rule, .. } => Some(rule.as_str()),
            Derivation::Record(_) => None,
        })
        .collect();
    assert_eq!(rules, vec!["cycle", "reach-base"]);
    let record = violation
        .explanation
        .records
        .first()
        .expect("one supporting record");
    assert_eq!(record.relation, EDGE);
    assert_eq!(record.node_id, NODE);
    assert_eq!(record.position, 0);
    assert_eq!(record.original_row, Some(0));
}

#[test]
fn reports_are_deterministic_and_withhold_values() {
    let program = closure_program();
    let slots = complete(ring(5));
    let first = run_standard(&program, &slots);
    let second = run_standard(&program, &slots);
    assert_eq!(first, second);
    let encoded = serde_json::to_string(&first).expect("reports serialize");
    assert_eq!(
        encoded,
        serde_json::to_string(&second).expect("reports serialize")
    );
    assert!(first
        .violations
        .iter()
        .all(|violation| violation.values.is_none()));
    assert!(first
        .violations
        .iter()
        .flat_map(|violation| &violation.explanation.steps)
        .all(|step| step.values.is_none()));
    assert!(
        !encoded.contains("\"Int\""),
        "withheld reports carry no cell values"
    );
}

#[test]
fn record_bindings_preserve_duplicate_occurrences() {
    let mut program = closure_program();
    program
        .derived
        .push(RelationDecl::new("looped", vec![ValueType::Record]));
    program.violations = vec!["looped".to_string()];
    program.rules.push(Rule {
        id: "looped".to_string(),
        head: Atom::new("looped", vec![var("r")]),
        body: vec![
            Literal::Atom(Atom::new(EDGE, vec![var("x"), var("y")]).with_record("r")),
            Literal::Equal(var("x"), var("y")),
        ],
    });
    let duplicated = edges(&[(Some(3), Some(3)), (Some(1), Some(2)), (Some(3), Some(3))]);
    let report = run_standard(&program, &complete(duplicated.clone()));
    assert_eq!(
        report.violation_count, 2,
        "each identical occurrence is its own violation"
    );
    let positions: Vec<u64> = report
        .violations
        .iter()
        .flat_map(|violation| violation.records.iter().map(|record| record.position))
        .collect();
    assert_eq!(positions, vec![0, 2]);

    let set_semantics = run_standard(&closure_program(), &complete(duplicated));
    assert_eq!(
        set_semantics.violation_count, 1,
        "value tuples are derived once"
    );
}
