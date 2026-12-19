//! Programs outside the fragment are rejected before any input is read.

use super::*;

fn rejection_of(program: &Program) -> Rejection {
    let report = run_standard(program, &complete(edges(&[(Some(1), Some(2))])));
    assert!(!report.outcome.is_pass());
    assert_eq!(report.inputs.len(), 0, "a rejected program reads no input");
    match report.outcome {
        Outcome::UnsupportedProgram(rejection) => rejection,
        other => panic!("expected a rejected program, got {other:?}"),
    }
}

fn with_rule(rule: Rule) -> Program {
    let mut program = closure_program();
    program.rules.push(rule);
    program
}

fn cycle_rule(id: &str, body: Vec<Literal>) -> Rule {
    Rule {
        id: id.to_string(),
        head: Atom::new(CYCLE, vec![var("x")]),
        body,
    }
}

fn edge_atom(left: Term, right: Term) -> Literal {
    Literal::Atom(Atom::new(EDGE, vec![left, right]))
}

#[test]
fn negation_is_deferred() {
    let rule = cycle_rule(
        "negated",
        vec![
            edge_atom(var("x"), Term::Ignore),
            Literal::Negated(Atom::new(REACH, vec![var("x"), var("x")])),
        ],
    );
    assert_eq!(
        rejection_of(&with_rule(rule)),
        Rejection::Unsupported {
            rule: "negated".to_string(),
            form: UnsupportedForm::Negation,
        }
    );
}

#[test]
fn unsafe_variables_are_rejected() {
    let head_only = cycle_rule("head-only", vec![edge_atom(var("y"), var("z"))]);
    let comparison_only = cycle_rule(
        "comparison-only",
        vec![
            edge_atom(var("x"), var("y")),
            Literal::Equal(var("x"), var("w")),
        ],
    );
    for (program, variable) in [
        (with_rule(head_only), "x"),
        (with_rule(comparison_only), "w"),
    ] {
        match rejection_of(&program) {
            Rejection::UnsafeVariable {
                variable: found, ..
            } => assert_eq!(found, variable),
            other => panic!("expected an unsafe variable, got {other:?}"),
        }
    }
}

#[test]
fn value_generation_and_ill_typed_forms_are_rejected() {
    let no_atom = cycle_rule("no-atom", Vec::new());
    assert_eq!(
        rejection_of(&with_rule(no_atom)),
        Rejection::NoPositiveAtom {
            rule: "no-atom".to_string()
        }
    );
    let null_constant = cycle_rule(
        "null-constant",
        vec![edge_atom(var("x"), Term::Const(Value::Null))],
    );
    assert!(matches!(
        rejection_of(&with_rule(null_constant)),
        Rejection::ConstantType { .. }
    ));
    let text_constant = cycle_rule(
        "text-constant",
        vec![edge_atom(var("x"), Term::Const(Value::text("t")))],
    );
    assert!(matches!(
        rejection_of(&with_rule(text_constant)),
        Rejection::ConstantType { .. }
    ));
    let constants = cycle_rule(
        "constants",
        vec![
            edge_atom(var("x"), Term::Ignore),
            Literal::Equal(Term::Const(Value::Int(1)), Term::Const(Value::Int(1))),
        ],
    );
    assert!(matches!(
        rejection_of(&with_rule(constants)),
        Rejection::Unsupported {
            form: UnsupportedForm::ConstantComparison,
            ..
        }
    ));
    let ignored = cycle_rule(
        "ignored",
        vec![
            edge_atom(var("x"), Term::Ignore),
            Literal::Equal(var("x"), Term::Ignore),
        ],
    );
    assert!(matches!(
        rejection_of(&with_rule(ignored)),
        Rejection::Unsupported {
            form: UnsupportedForm::IgnoreInComparison,
            ..
        }
    ));
}

#[test]
fn type_conflicts_are_rejected() {
    let mut program = with_rule(cycle_rule(
        "conflict",
        vec![
            Literal::Atom(Atom::new(EDGE, vec![var("x"), Term::Ignore]).with_record("r")),
            Literal::Equal(var("x"), var("r")),
        ],
    ));
    assert!(matches!(
        rejection_of(&program),
        Rejection::ComparisonType { .. }
    ));
    program.rules.pop();
    program.rules.push(cycle_rule(
        "record-as-int",
        vec![
            Literal::Atom(Atom::new(EDGE, vec![var("x"), Term::Ignore]).with_record("r")),
            edge_atom(var("r"), Term::Ignore),
        ],
    ));
    assert!(matches!(
        rejection_of(&program),
        Rejection::TypeConflict { .. }
    ));
}

#[test]
fn structural_misuse_is_rejected() {
    let mut into_input = closure_program();
    into_input.rules.push(Rule {
        id: "into-input".to_string(),
        head: Atom::new(EDGE, vec![var("x"), var("x")]),
        body: vec![edge_atom(var("x"), Term::Ignore)],
    });
    assert!(matches!(
        rejection_of(&into_input),
        Rejection::HeadIsInput { .. }
    ));

    let record_on_derived = cycle_rule(
        "record-on-derived",
        vec![Literal::Atom(
            Atom::new(REACH, vec![var("x"), var("x")]).with_record("r"),
        )],
    );
    assert!(matches!(
        rejection_of(&with_rule(record_on_derived)),
        Rejection::RecordOnDerived { .. }
    ));

    let unknown = cycle_rule(
        "unknown",
        vec![Literal::Atom(Atom::new("absent", vec![var("x")]))],
    );
    assert!(matches!(
        rejection_of(&with_rule(unknown)),
        Rejection::UnknownRelation { .. }
    ));

    let arity = cycle_rule(
        "arity",
        vec![Literal::Atom(Atom::new(EDGE, vec![var("x")]))],
    );
    assert!(matches!(
        rejection_of(&with_rule(arity)),
        Rejection::ArityMismatch {
            expected: 2,
            found: 1,
            ..
        }
    ));

    let mut duplicate = closure_program();
    let repeated = duplicate
        .rules
        .first()
        .cloned()
        .expect("closure program has rules");
    duplicate.rules.push(repeated);
    assert!(matches!(
        rejection_of(&duplicate),
        Rejection::DuplicateRule { .. }
    ));
}

#[test]
fn declarations_and_violation_designations_are_checked() {
    let mut not_derived = closure_program();
    not_derived.violations = vec![EDGE.to_string()];
    assert!(matches!(
        rejection_of(&not_derived),
        Rejection::ViolationNotDerived { .. }
    ));

    let mut none = closure_program();
    none.violations.clear();
    assert_eq!(rejection_of(&none), Rejection::NoViolationRelation);

    let mut record_input = closure_program();
    record_input
        .inputs
        .push(RelationDecl::new("refs", vec![ValueType::Record]));
    assert!(matches!(
        rejection_of(&record_input),
        Rejection::RecordColumnInInput { .. }
    ));

    let mut duplicate_relation = closure_program();
    duplicate_relation
        .derived
        .push(RelationDecl::new(EDGE, vec![ValueType::Int]));
    assert!(matches!(
        rejection_of(&duplicate_relation),
        Rejection::DuplicateRelation { .. }
    ));
}
