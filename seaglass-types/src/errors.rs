//! Error types shared across the Seaglass workspace.

use thiserror::Error;

/// Schema module error types — used by pipeline execution and transformation registry.
#[derive(Error, Debug)]
pub enum SchemaError {
    #[error("Missing parameter '{parameter}' for {transformation} transformation")]
    MissingParameter {
        transformation: String,
        parameter: String,
    },

    #[error("Invalid parameter value '{value}' for {parameter}: {reason}")]
    InvalidParameterValue {
        parameter: String,
        value: String,
        reason: String,
    },

    #[error("Invalid transformation type: {0}")]
    InvalidTransformationType(String),

    #[error("Parse error for field '{field}': {error}")]
    ParseError { field: String, error: String },

    #[error("Transformation configuration error: {0}")]
    ConfigurationError(String),

    #[error("Expression parse error: {0}")]
    ExpressionParseError(String),
}

/// Validation errors for transformation parameter checking.
#[derive(Debug, Error)]
pub enum ParamValidationError {
    #[error("Missing required parameter: {0}")]
    MissingParameter(String),

    #[error("Invalid parameter value for {parameter}: {message}")]
    InvalidParameter { parameter: String, message: String },

    #[error("Column type mismatch: expected {expected:?}, got {actual:?}")]
    ColumnTypeMismatch {
        expected: polars::prelude::DataType,
        actual: polars::prelude::DataType,
    },

    #[error("Validation failed: {0}")]
    ValidationFailed(String),
}

/// Errors from transformation execution and parameter validation.
#[derive(Error, Debug)]
pub enum TransformationError {
    #[error("Invalid parameter '{parameter}': {reason}")]
    InvalidParameter { parameter: String, reason: String },

    #[error("Missing required parameter: {0}")]
    MissingParameter(String),

    #[error("Column '{column}' not found")]
    ColumnNotFound { column: String },

    #[error("Type mismatch: expected {expected}, found {actual}")]
    TypeMismatch { expected: String, actual: String },

    #[error("Expression compilation failed: {0}")]
    ExpressionError(String),

    #[error("Regex pattern error: {0}")]
    RegexError(String),

    #[error("WHERE clause parsing error: {0}")]
    WhereClauseError(String),

    #[error("Math operation error: {0}")]
    MathError(String),

    #[error("String operation error: {0}")]
    StringError(String),

    #[error("Date/Time operation error: {0}")]
    DateTimeError(String),
}
