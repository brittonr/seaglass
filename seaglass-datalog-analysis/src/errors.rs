//! Typed rejection reasons. Names in these errors are rule-authored
//! identifiers, never record values.

/// Rule form outside the supported fragment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum UnsupportedForm {
    /// Negation is deferred until a complete-input boundary is defined.
    Negation,
    /// A comparison between two constants generates nothing and is refused.
    ConstantComparison,
    /// A comparison operand that is `Ignore` reads nothing and is refused.
    IgnoreInComparison,
}

/// Why a program is outside the supported fragment.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum Rejection {
    /// A relation, rule or variable name is empty.
    EmptyName,
    /// Two relations share a name.
    DuplicateRelation { relation: String },
    /// An input relation declares a record column.
    RecordColumnInInput { relation: String },
    /// Two rules share an identifier.
    DuplicateRule { rule: String },
    /// An atom names an undeclared relation.
    UnknownRelation { rule: String, relation: String },
    /// An atom's term count differs from the relation's column count.
    ArityMismatch {
        rule: String,
        relation: String,
        expected: u32,
        found: u32,
    },
    /// A rule head targets an input relation.
    HeadIsInput { rule: String, relation: String },
    /// A head uses `Ignore` or a record binding.
    HeadForm { rule: String },
    /// A record binding on a derived relation atom.
    RecordOnDerived { rule: String, relation: String },
    /// The body has no positive atom.
    NoPositiveAtom { rule: String },
    /// A variable in the head or a comparison is not bound by a positive atom.
    UnsafeVariable { rule: String, variable: String },
    /// A variable is used at two different types.
    TypeConflict { rule: String, variable: String },
    /// A constant has no domain type or the wrong type for its position.
    ConstantType { rule: String },
    /// A comparison's operands have different types.
    ComparisonType { rule: String },
    /// A rule form outside the fragment.
    Unsupported { rule: String, form: UnsupportedForm },
    /// A violation relation is not a declared derived relation.
    ViolationNotDerived { relation: String },
    /// The program designates no violation relation.
    NoViolationRelation,
    /// A count exceeds the fixed-width identifiers the evaluator uses.
    TooLarge,
}

/// Why a supplied snapshot could not be built.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum ShapeError {
    /// A row's cell count differs from the declared column count.
    RowArity { position: u64, expected: u32, found: u32 },
    /// A cell's type differs from its column type.
    CellType { position: u64, column: u32 },
    /// Snapshots never carry record references.
    RecordColumn { column: u32 },
    /// More rows than a fixed-width row position can address.
    TooManyRows,
}
