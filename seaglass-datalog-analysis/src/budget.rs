//! Evaluation and explanation limits.

/// Default bound on admitted input row occurrences.
pub const DEFAULT_MAX_INPUT_FACTS: u64 = 1_000_000;
/// Default bound on distinct derived tuples.
pub const DEFAULT_MAX_DERIVED_TUPLES: u64 = 4_000_000;
/// Default bound on evaluation work units (candidate facts examined).
pub const DEFAULT_MAX_WORK: u64 = 200_000_000;
/// Default bound on the evaluator's estimated retained bytes.
pub const DEFAULT_MAX_MEMORY_BYTES: u64 = 1_073_741_824;
/// Default bound on violations listed with explanations.
pub const DEFAULT_MAX_LISTED_VIOLATIONS: u32 = 100;
/// Default bound on steps in one explanation.
pub const DEFAULT_MAX_EXPLANATION_STEPS: u32 = 64;

/// Resource whose bound stopped evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum Resource {
    /// Admitted input row occurrences.
    InputFacts,
    /// Distinct derived tuples.
    DerivedTuples,
    /// Candidate facts examined while joining.
    Work,
    /// Estimated retained bytes of facts, derivations and indexes.
    Memory,
}

/// Bounds applied to one analysis. Every bound is inclusive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Limits {
    /// Most input row occurrences admitted across all inputs.
    pub max_input_facts: u64,
    /// Most distinct derived tuples.
    pub max_derived_tuples: u64,
    /// Most candidate facts examined while joining.
    pub max_work: u64,
    /// Most estimated retained bytes.
    pub max_memory_bytes: u64,
    /// Most violations listed (with explanations) in a report.
    pub max_listed_violations: u32,
    /// Most steps in one explanation.
    pub max_explanation_steps: u32,
}

impl Limits {
    /// The reviewed prototype defaults.
    pub const fn standard() -> Self {
        Self {
            max_input_facts: DEFAULT_MAX_INPUT_FACTS,
            max_derived_tuples: DEFAULT_MAX_DERIVED_TUPLES,
            max_work: DEFAULT_MAX_WORK,
            max_memory_bytes: DEFAULT_MAX_MEMORY_BYTES,
            max_listed_violations: DEFAULT_MAX_LISTED_VIOLATIONS,
            max_explanation_steps: DEFAULT_MAX_EXPLANATION_STEPS,
        }
    }
}
