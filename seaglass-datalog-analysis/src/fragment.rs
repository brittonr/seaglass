//! Rule fragment: typed, function-free, positive Datalog over declared relations.
//!
//! Programs are built through these Rust types; there is no public rule syntax.
//! [`crate::compile`] admits a program or rejects it with a typed reason.

/// Declared relation: a name plus positional column types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationDecl {
    /// Relation name, unique across inputs and derived relations.
    pub name: String,
    /// Positional column types.
    pub columns: Vec<crate::domain::ValueType>,
}

impl RelationDecl {
    /// Declare a relation.
    pub fn new(name: &str, columns: Vec<crate::domain::ValueType>) -> Self {
        Self {
            name: name.to_string(),
            columns,
        }
    }
}

/// One argument position of an atom or comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    /// A named variable; every variable must be bound by a positive atom.
    Var(String),
    /// A typed constant; `Null`, `Unavailable` and record constants are rejected.
    Const(crate::domain::Value),
    /// Matches any cell, including `Null` and `Unavailable`, and reads nothing.
    Ignore,
}

impl Term {
    /// Variable term.
    pub fn var(name: &str) -> Self {
        Self::Var(name.to_string())
    }
}

/// Relation atom. `record` optionally binds the matched input row occurrence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Atom {
    /// Relation name.
    pub relation: String,
    /// One term per declared column.
    pub terms: Vec<Term>,
    /// Variable bound to the matched input row (input relations only).
    pub record: Option<String>,
}

impl Atom {
    /// Atom without a record binding.
    pub fn new(relation: &str, terms: Vec<Term>) -> Self {
        Self {
            relation: relation.to_string(),
            terms,
            record: None,
        }
    }

    /// The same atom, also binding the matched input row occurrence to `record`.
    pub fn with_record(self, record: &str) -> Self {
        Self {
            record: Some(record.to_string()),
            ..self
        }
    }
}

/// Body literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Literal {
    /// Positive relation atom.
    Atom(Atom),
    /// Typed equality between bound terms.
    Equal(Term, Term),
    /// Typed inequality between bound terms.
    NotEqual(Term, Term),
    /// Negated atom. Always rejected: negation needs a separately defined
    /// complete-input boundary before it can be evaluated soundly.
    Negated(Atom),
}

/// One rule: `head :- body`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// Stable rule identifier, reported in explanations.
    pub id: String,
    /// Derived head atom; it may not bind a record or use `Ignore`.
    pub head: Atom,
    /// Body literals; at least one positive atom is required.
    pub body: Vec<Literal>,
}

/// A complete analysis program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    /// Fact-schema version the input snapshots must be extracted under.
    pub schema_version: u32,
    /// Input relations, supplied as snapshots.
    pub inputs: Vec<RelationDecl>,
    /// Relations derived by rules.
    pub derived: Vec<RelationDecl>,
    /// Rules, evaluated together to a fixpoint.
    pub rules: Vec<Rule>,
    /// Derived relations whose tuples are reported as violations.
    pub violations: Vec<String>,
}
