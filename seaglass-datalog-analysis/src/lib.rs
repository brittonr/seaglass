#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
//! Internal bounded Datalog analysis prototype (brittonr/seaglass#1).
//!
//! Evaluates a typed, function-free, positive Datalog fragment with recursion
//! over explicitly supplied finite node snapshots and returns an advisory
//! [`AnalysisReport`] with bounded derivation witnesses. It has no public rule
//! syntax, loads nothing, and does not change validation modes, structural
//! admission or execution. See `docs/datalog-validation-evaluation.md`.

mod admission;
mod budget;
mod compile;
pub mod contracts;
mod digest;
mod domain;
mod engine;
mod errors;
mod findings;
mod fragment;
#[cfg(feature = "polars")]
pub mod frames;
mod run;
mod snapshot;
mod witness;

pub use budget::{
    Limits, Resource, DEFAULT_MAX_DERIVED_TUPLES, DEFAULT_MAX_EXPLANATION_STEPS,
    DEFAULT_MAX_INPUT_FACTS, DEFAULT_MAX_LISTED_VIOLATIONS, DEFAULT_MAX_MEMORY_BYTES,
    DEFAULT_MAX_WORK,
};
pub use digest::{FACTS_CANONICALIZATION, PROGRAM_CANONICALIZATION};
pub use domain::{RecordId, Value, ValueType};
pub use errors::{Rejection, ShapeError, UnsupportedForm};
pub use findings::{
    AnalysisReport, Binding, BoundInput, Derivation, Disclosure, Explanation,
    ExplanationCompleteness, InputReport, InputStatus, Outcome, RecordRef, Stats, Step, Violation,
};
pub use fragment::{Atom, Literal, Program, RelationDecl, Rule, Term};
pub use run::{analyze, binding, evaluate, Evaluation, Request, Revisions};
pub use snapshot::{InputSlot, Relation, Row, SlotTarget, Supplied, UnavailableReason};

/// Evaluator semantics identifier bound into every report. Change it whenever
/// equality, null handling, multiplicity, recursion or witness selection changes.
pub const EVALUATOR_SEMANTICS: &str = "seaglass.datalog-analysis.semantics.v1";

/// Widen a `u32` identifier to a slice index.
#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::platform_dependent_cast,
        reason = "u32 identifiers always fit usize on the supported 32- and 64-bit targets"
    )
)]
pub(crate) const fn widen(id: u32) -> usize {
    id as usize
}

#[cfg(test)]
mod tests;
