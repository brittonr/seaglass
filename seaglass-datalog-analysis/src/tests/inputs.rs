//! Snapshot contract and input admission boundaries.

use super::*;

fn status_of(report: &AnalysisReport) -> &InputStatus {
    &report.inputs.first().expect("one declared input").status
}

fn slot(supplied: Supplied) -> Vec<InputSlot> {
    vec![InputSlot {
        relation: EDGE.to_string(),
        node_id: NODE.to_string(),
        expected_digest: "digest-recorded-earlier".to_string(),
        supplied,
    }]
}

#[test]
fn missing_unavailable_partial_and_empty_inputs_stay_distinct() {
    let program = closure_program();
    let missing = run_standard(&program, &[]);
    assert_eq!(missing.outcome, Outcome::UnavailableInputs);
    assert_eq!(status_of(&missing), &InputStatus::Missing);

    let unavailable = run_standard(&program, &slot(Supplied::Unavailable(UnavailableReason::NotMaterialized)));
    assert_eq!(unavailable.outcome, Outcome::UnavailableInputs);
    assert_eq!(
        status_of(&unavailable),
        &InputStatus::Unavailable(UnavailableReason::NotMaterialized)
    );

    let partial = run_standard(
        &program,
        &slot(Supplied::Partial {
            chunks_received: 2,
            chunks_total: Some(3),
        }),
    );
    assert_eq!(partial.outcome, Outcome::UnavailableInputs);
    assert!(matches!(status_of(&partial), InputStatus::Partial { chunks_received: 2, .. }));

    let empty = run_standard(&program, &complete(edges(&[])));
    assert_eq!(empty.outcome, Outcome::NoViolations);
    assert!(empty.outcome.is_pass());
    assert_eq!(status_of(&empty), &InputStatus::CompleteEmpty);
    for blocked in [&missing, &unavailable, &partial] {
        assert!(!blocked.outcome.is_pass());
        assert!(!blocked.outcome.is_complete());
        assert_eq!(blocked.violation_count, 0);
    }
}

#[test]
fn stale_and_mismatched_snapshots_are_refused() {
    let program = closure_program();
    let mut stale = complete(edges(&[(Some(1), Some(1))]));
    if let Some(first) = stale.first_mut() {
        first.expected_digest = edges(&[(Some(1), Some(2))]).digest().to_string();
    }
    let report = run_standard(&program, &stale);
    assert_eq!(report.outcome, Outcome::StaleInputs);
    assert!(matches!(status_of(&report), InputStatus::Stale { .. }));

    let other_version = Relation::new(vec![ValueType::Int, ValueType::Int], SCHEMA_VERSION + 1, Vec::new())
        .expect("empty relation");
    let report = run_standard(&program, &complete(other_version));
    assert_eq!(report.outcome, Outcome::UnsupportedInputs);
    assert!(matches!(status_of(&report), InputStatus::SchemaVersion { .. }));

    let other_columns =
        Relation::new(vec![ValueType::Int, ValueType::Text], SCHEMA_VERSION, Vec::new()).expect("empty relation");
    let report = run_standard(&program, &complete(other_columns));
    assert_eq!(report.outcome, Outcome::UnsupportedInputs);
    assert_eq!(status_of(&report), &InputStatus::ColumnMismatch);
}

#[test]
fn duplicate_and_undeclared_slots_are_refused() {
    let program = closure_program();
    let mut slots = complete(edges(&[]));
    slots.extend(complete(edges(&[])));
    let report = run_standard(&program, &slots);
    assert_eq!(report.outcome, Outcome::UnsupportedInputs);
    assert_eq!(status_of(&report), &InputStatus::Duplicate);

    let mut slots = complete(edges(&[]));
    slots.push(InputSlot::complete(SlotTarget { relation: "not-declared", node_id: NODE }, edges(&[])));
    let report = run_standard(&program, &slots);
    assert_eq!(report.outcome, Outcome::UnsupportedInputs);
    assert_eq!(report.inputs.last().map(|input| &input.status), Some(&InputStatus::Undeclared));
}

#[test]
fn unavailable_values_block_only_columns_a_rule_reads() {
    let unavailable_row = Row {
        values: vec![Value::Int(1), Value::Unavailable],
        original_row: None,
    };
    let relation = Relation::new(vec![ValueType::Int, ValueType::Int], SCHEMA_VERSION, vec![unavailable_row])
        .expect("unavailable fits any column");
    let report = run_standard(&closure_program(), &complete(relation.clone()));
    assert_eq!(report.outcome, Outcome::UnavailableInputs);
    assert_eq!(status_of(&report), &InputStatus::UnavailableValues { column: 1, cells: 1 });

    let mut ignores_target = closure_program();
    ignores_target.rules = vec![Rule {
        id: "self-source".to_string(),
        head: Atom::new(CYCLE, vec![var("x")]),
        body: vec![Literal::Atom(Atom::new(EDGE, vec![var("x"), Term::Ignore]))],
    }];
    let report = run_standard(&ignores_target, &complete(relation));
    assert_eq!(report.outcome, Outcome::Violations);
    assert_eq!(report.violation_count, 1);
}

#[test]
fn nulls_never_join_or_bind() {
    let report = run_standard(
        &closure_program(),
        &complete(edges(&[(Some(1), None), (None, Some(1)), (None, None)])),
    );
    assert_eq!(report.outcome, Outcome::NoViolations);
    assert_eq!(report.stats.derived_tuples, 0);
}

#[test]
fn snapshot_shape_is_checked_at_construction() {
    let short = Row {
        values: vec![Value::Int(1)],
        original_row: None,
    };
    assert!(matches!(
        Relation::new(vec![ValueType::Int, ValueType::Int], SCHEMA_VERSION, vec![short]),
        Err(ShapeError::RowArity { position: 0, .. })
    ));
    let wrong = Row {
        values: vec![Value::Int(1), Value::Bool(true)],
        original_row: None,
    };
    assert_eq!(
        Relation::new(vec![ValueType::Int, ValueType::Int], SCHEMA_VERSION, vec![wrong]),
        Err(ShapeError::CellType { position: 0, column: 1 })
    );
    assert_eq!(
        Relation::new(vec![ValueType::Record], SCHEMA_VERSION, Vec::new()),
        Err(ShapeError::RecordColumn { column: 0 })
    );
}

#[test]
fn digests_and_bindings_track_exact_snapshots() {
    let forward = edges(&[(Some(1), Some(2)), (Some(1), Some(2))]);
    assert_eq!(forward.row_count(), 2, "identical payloads stay distinct occurrences");
    let single = edges(&[(Some(1), Some(2))]);
    assert_ne!(forward.digest(), single.digest());
    let reordered = edges(&[(Some(2), Some(3)), (Some(1), Some(2))]);
    let ordered = edges(&[(Some(1), Some(2)), (Some(2), Some(3))]);
    assert_ne!(reordered.digest(), ordered.digest());

    let program = closure_program();
    let first = run_standard(&program, &complete(ordered));
    let second = run_standard(&program, &complete(reordered));
    assert_eq!(first.binding.evaluator_semantics, EVALUATOR_SEMANTICS);
    assert_eq!(first.binding.fact_schema_version, SCHEMA_VERSION);
    assert_eq!(first.binding.program_digest, second.binding.program_digest);
    assert_ne!(first.binding, second.binding, "an earlier report is not current for new snapshots");
    assert_eq!(first.binding.inputs.first().map(|input| input.node_id.as_str()), Some(NODE));
}
