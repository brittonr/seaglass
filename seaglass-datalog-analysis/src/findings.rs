//! Analysis report: binding, per-input status, outcome, violations and
//! explanations. Record values appear only under explicit disclosure.

/// Identity of one supplied input as evaluated.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BoundInput {
    /// Input relation name.
    pub relation: String,
    /// Producing node.
    pub node_id: String,
    /// Fact digest of the supplied complete snapshot, if one was supplied.
    pub fact_digest: Option<String>,
}

/// Everything a report's conclusions depend on. A report is current for a
/// later run only when both bindings are equal.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Binding {
    /// Caller-supplied pipeline/configuration revision.
    pub pipeline_revision: String,
    /// Caller-supplied rule revision.
    pub rule_revision: String,
    /// Canonical digest of the evaluated program.
    pub program_digest: String,
    /// Fact-schema version declared by the program.
    pub fact_schema_version: u32,
    /// Evaluator semantics identifier.
    pub evaluator_semantics: String,
    /// Supplied inputs in slot order.
    pub inputs: Vec<BoundInput>,
}

/// Status of one input relation or supplied slot.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum InputStatus {
    /// Complete snapshot with at least one row.
    Complete { rows: u64 },
    /// Complete snapshot that has no rows.
    CompleteEmpty,
    /// The program reads this relation but no snapshot was supplied.
    Missing,
    /// The node output could not be supplied.
    Unavailable(crate::snapshot::UnavailableReason),
    /// Only some chunks were supplied.
    Partial {
        chunks_received: u32,
        chunks_total: Option<u32>,
    },
    /// The supplied facts differ from the expected snapshot digest.
    Stale { expected_digest: String },
    /// The snapshot was extracted under another fact-schema version.
    SchemaVersion { expected: u32, supplied: u32 },
    /// The snapshot's column types differ from the declared relation.
    ColumnMismatch,
    /// A column some rule reads holds values the backend could not supply.
    UnavailableValues { column: u32, cells: u64 },
    /// More than one slot supplies this relation.
    Duplicate,
    /// A slot names a relation the program does not declare as input.
    Undeclared,
}

/// Status of one input in a report.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct InputReport {
    /// Relation name.
    pub relation: String,
    /// Producing node, when a slot named one.
    pub node_id: Option<String>,
    /// Admission status.
    pub status: InputStatus,
}

/// Explicit analysis outcome. Only [`Outcome::NoViolations`] is a pass.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum Outcome {
    /// Fixpoint reached; no violation tuple derived.
    NoViolations,
    /// Fixpoint reached; at least one violation tuple derived.
    Violations,
    /// Some input is missing, unavailable, partial, or holds unavailable values
    /// in a read column. Nothing was evaluated.
    UnavailableInputs,
    /// Some supplied snapshot does not match its expected digest.
    StaleInputs,
    /// Some snapshot does not match the declared schema, or slots are
    /// duplicated or undeclared.
    UnsupportedInputs,
    /// The program is outside the supported fragment.
    UnsupportedProgram(crate::errors::Rejection),
    /// A bound stopped evaluation before the fixpoint; `violations_so_far`
    /// counts violations derived before stopping (a lower bound).
    Exhausted {
        resource: crate::budget::Resource,
        violations_so_far: u64,
    },
    /// An evaluator invariant failed.
    InternalError { detail: String },
}

impl Outcome {
    /// Whether the analysis completed and found no violations.
    pub const fn is_pass(&self) -> bool {
        matches!(self, Self::NoViolations)
    }

    /// Whether evaluation reached its fixpoint.
    pub const fn is_complete(&self) -> bool {
        matches!(self, Self::NoViolations | Self::Violations)
    }
}

/// Reference to one input row occurrence.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct RecordRef {
    /// Input relation name.
    pub relation: String,
    /// Producing node.
    pub node_id: String,
    /// Row position in the supplied snapshot.
    pub position: u64,
    /// Row index in the node's original input, when tracked.
    pub original_row: Option<u64>,
}

/// How an explanation step's fact holds.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum Derivation {
    /// The fact is a supplied row occurrence.
    Record(RecordRef),
    /// The fact was first derived by `rule` in `round`.
    Rule { rule: String, round: u32 },
}

/// One explanation step.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Step {
    /// Relation of the step's fact.
    pub relation: String,
    /// Record or rule that establishes the fact.
    pub derivation: Derivation,
    /// Premise steps; `None` marks a premise cut by the explanation bound.
    pub premises: Vec<Option<u32>>,
    /// The fact's values, only under [`Disclosure::Included`].
    pub values: Option<Vec<crate::domain::Value>>,
}

/// Whether an explanation of a completed evaluation was cut short.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum ExplanationCompleteness {
    /// Every step down to supplied records is listed.
    Complete,
    /// The step bound cut the explanation; evaluation itself completed.
    Truncated { max_steps: u32 },
}

/// Bounded derivation witness of one violation, in breadth-first step order
/// from the violation (step 0) down to supplied records.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Explanation {
    /// Steps; premises refer to step indices.
    pub steps: Vec<Step>,
    /// Contributing records among the listed steps, sorted and deduplicated.
    pub records: Vec<RecordRef>,
    /// Whether the step bound cut the explanation.
    pub completeness: ExplanationCompleteness,
}

/// One derived violation tuple.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Violation {
    /// Violation relation.
    pub relation: String,
    /// Record-typed columns of the tuple, in column order.
    pub records: Vec<RecordRef>,
    /// Tuple values, only under [`Disclosure::Included`].
    pub values: Option<Vec<crate::domain::Value>>,
    /// Bounded witness.
    pub explanation: Explanation,
}

/// Whether reports carry record values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Disclosure {
    /// Default: reports carry record references and rule identifiers only.
    Withheld,
    /// Reports also carry tuple values (local diagnosis and tests).
    Included,
}

/// Evaluation counters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Stats {
    /// Semi-naive rounds run.
    pub rounds: u32,
    /// Admitted input row occurrences.
    pub input_facts: u64,
    /// Distinct derived tuples.
    pub derived_tuples: u64,
    /// Candidate facts examined.
    pub work: u64,
    /// Peak estimated retained bytes.
    pub estimated_peak_bytes: u64,
}

/// Analysis report. It is advisory: it does not change validation modes,
/// structural admission or execution.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct AnalysisReport {
    /// Inputs, program and semantics the report is bound to.
    pub binding: Binding,
    /// Per-input admission status.
    pub inputs: Vec<InputReport>,
    /// Explicit outcome.
    pub outcome: Outcome,
    /// Exact number of violation tuples (zero unless the outcome is complete).
    pub violation_count: u64,
    /// Listed violations, at most `Limits::max_listed_violations`.
    pub violations: Vec<Violation>,
    /// Violations counted but not listed.
    pub omitted_violations: u64,
    /// Evaluation counters.
    pub stats: Stats,
}
