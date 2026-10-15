//! SQL expression validation port for viewmodel display logic.

pub use crate::adapters::sql_expression::SeaglassSqlExpressionAdapter;

/// Typed request sent to SQL expression adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlWhereClauseRequest {
    pub clause: String,
}

impl SqlWhereClauseRequest {
    pub fn new(clause: impl Into<String>) -> Self {
        Self {
            clause: clause.into(),
        }
    }
}

impl From<&str> for SqlWhereClauseRequest {
    fn from(clause: &str) -> Self {
        Self::new(clause)
    }
}

impl From<String> for SqlWhereClauseRequest {
    fn from(clause: String) -> Self {
        Self::new(clause)
    }
}

impl From<&SqlWhereClauseRequest> for SqlWhereClauseRequest {
    fn from(request: &SqlWhereClauseRequest) -> Self {
        request.clone()
    }
}

/// Typed result returned by SQL expression adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlWhereClauseValidation {
    pub accepted_clause: String,
}

impl SqlWhereClauseValidation {
    pub fn new(accepted_clause: impl Into<String>) -> Self {
        Self {
            accepted_clause: accepted_clause.into(),
        }
    }
}

/// Structured diagnostic returned by SQL expression adapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlExpressionDiagnostic {
    pub message: String,
}

impl SqlExpressionDiagnostic {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Narrow port for validating user-authored SQL/WHERE expressions.
pub trait SqlExpressionPort {
    fn validate_where_clause(
        &self,
        request: &SqlWhereClauseRequest,
    ) -> Result<SqlWhereClauseValidation, SqlExpressionDiagnostic>;
}
