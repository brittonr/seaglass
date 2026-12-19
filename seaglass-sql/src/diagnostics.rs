//! Functional core: expression error types and result alias.

#[derive(thiserror::Error, Debug, Clone, PartialEq)]
pub enum ExpressionError {
    #[error("Syntax error: {0}")]
    SyntaxError(String),

    #[error("Unexpected token: {0}")]
    UnexpectedToken(String),

    #[error("Unexpected end of input")]
    UnexpectedEof,

    #[error("Invalid number: {0}")]
    InvalidNumber(String),

    #[error("Invalid date format: {0}")]
    InvalidDate(String),

    #[error("Unknown function: {0}{hint}", hint = unknown_function_hint(.0))]
    UnknownFunction(String),

    #[error("Invalid function arguments: {function} expects {expected} arguments, got {actual}")]
    InvalidArgumentCount {
        function: String,
        expected: usize,
        actual: usize,
    },

    #[error("Type error: {0}")]
    TypeError(String),

    #[error("Column not found: {0}")]
    ColumnNotFound(String),

    #[error("ORDER BY term '{term}' references a column that is neither grouped nor aggregated and cannot be used after aggregation")]
    AggregateOrderByNotSupported { term: String },

    #[error("Invalid operator: {0}")]
    InvalidOperator(String),

    #[error("{kind} by zero: {operator} divides by the literal 0")]
    DivisionByZero {
        kind: &'static str,
        operator: String,
    },

    #[error("Invalid regex pattern: {0}")]
    InvalidRegex(String),

    #[error("Evaluation error: {0}")]
    EvaluationError(String),

    #[error("Type mismatch: {0}")]
    TypeMismatch(String),

    #[error("Unsupported operation: {0}")]
    UnsupportedOperation(String),

    #[error("Unsupported type: {0}")]
    UnsupportedType(String),

    #[error("Feature not supported: {0}")]
    FeatureNotSupported(String),

    #[error("Boundary violation: {0}")]
    BoundaryViolation(String),

    #[error("Expression exceeds maximum nesting depth of {0}")]
    RecursionDepthExceeded(u32),

    #[error("Too many {item_type}: found {count}, maximum allowed is {max}")]
    TooManyItems {
        item_type: String,
        count: u32,
        max: u32,
    },
}

pub type Result<T> = std::result::Result<T, ExpressionError>;

/// `; did you mean NAME?` for the closest catalog function to a misspelled name
/// (at most a third of its letters different), or nothing.
fn unknown_function_hint(name: &str) -> String {
    let wanted = name.to_ascii_lowercase();
    let limit = (wanted.chars().count() / 3).max(1);
    crate::function_owner::function_registry::all_functions()
        .into_keys()
        .map(|candidate| (strsim::levenshtein(&wanted, &candidate.to_ascii_lowercase()), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min()
        .map_or_else(String::new, |(_, candidate)| format!("; did you mean {}?", candidate.to_uppercase()))
}
