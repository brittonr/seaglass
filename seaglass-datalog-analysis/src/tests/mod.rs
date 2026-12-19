//! Unit coverage. Every program and snapshot is generated here at test time.

use super::*;

mod budgets;
mod costs;
mod inputs;
mod reference;
mod rejections;

pub(super) const SCHEMA_VERSION: u32 = 1;
pub(super) const EDGE: &str = "edge";
pub(super) const REACH: &str = "reach";
pub(super) const CYCLE: &str = "cycle";
pub(super) const NODE: &str = "node-under-test";

pub(super) fn var(name: &str) -> Term {
    Term::var(name)
}

/// Recursive closure over a two-column integer input, reporting cycle members.
pub(super) fn closure_program() -> Program {
    Program {
        schema_version: SCHEMA_VERSION,
        inputs: vec![RelationDecl::new(EDGE, vec![ValueType::Int, ValueType::Int])],
        derived: vec![
            RelationDecl::new(REACH, vec![ValueType::Int, ValueType::Int]),
            RelationDecl::new(CYCLE, vec![ValueType::Int]),
        ],
        rules: vec![
            Rule {
                id: "reach-base".to_string(),
                head: Atom::new(REACH, vec![var("x"), var("y")]),
                body: vec![Literal::Atom(Atom::new(EDGE, vec![var("x"), var("y")]))],
            },
            Rule {
                id: "reach-step".to_string(),
                head: Atom::new(REACH, vec![var("x"), var("z")]),
                body: vec![
                    Literal::Atom(Atom::new(REACH, vec![var("x"), var("y")])),
                    Literal::Atom(Atom::new(EDGE, vec![var("y"), var("z")])),
                ],
            },
            Rule {
                id: "cycle".to_string(),
                head: Atom::new(CYCLE, vec![var("x")]),
                body: vec![Literal::Atom(Atom::new(REACH, vec![var("x"), var("x")]))],
            },
        ],
        violations: vec![CYCLE.to_string()],
    }
}

pub(super) fn cell(value: Option<i64>) -> Value {
    value.map_or(Value::Null, Value::Int)
}

pub(super) fn edges(pairs: &[(Option<i64>, Option<i64>)]) -> Relation {
    let rows = pairs
        .iter()
        .zip(0_u64..)
        .map(|((from, to), original_row)| Row {
            values: vec![cell(*from), cell(*to)],
            original_row: Some(original_row),
        })
        .collect();
    Relation::new(vec![ValueType::Int, ValueType::Int], SCHEMA_VERSION, rows)
        .expect("generated edges match the declared columns")
}

pub(super) fn complete(relation: Relation) -> Vec<InputSlot> {
    vec![InputSlot::complete(SlotTarget { relation: EDGE, node_id: NODE }, relation)]
}

pub(super) fn revisions() -> Revisions {
    Revisions {
        pipeline: "pipeline-revision-under-test".to_string(),
        rules: "rule-revision-under-test".to_string(),
    }
}

pub(super) fn run(program: &Program, slots: &[InputSlot], limits: Limits) -> AnalysisReport {
    let revisions = revisions();
    analyze(Request {
        program,
        revisions: &revisions,
        inputs: slots,
        limits,
        disclosure: Disclosure::Withheld,
    })
}

pub(super) fn run_standard(program: &Program, slots: &[InputSlot]) -> AnalysisReport {
    run(program, slots, Limits::standard())
}
