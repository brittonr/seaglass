//! SQL-backed compatibility adapter for viewmodel expression validation.

use crate::ports::sql_expression::{
    SqlExpressionDiagnostic, SqlExpressionPort, SqlWhereClauseRequest, SqlWhereClauseValidation,
};
use seaglass_validation_core::advanced::{expression_bridge, ValidationExpression};

/// Compatibility adapter backed by the current `seaglass-sql` parser.
#[derive(Debug, Clone, Copy, Default)]
pub struct SeaglassSqlExpressionAdapter;

impl SeaglassSqlExpressionAdapter {
    pub fn validate_where_clause(
        &self,
        request: impl Into<SqlWhereClauseRequest>,
    ) -> Result<SqlWhereClauseValidation, SqlExpressionDiagnostic> {
        let request = request.into();
        <Self as SqlExpressionPort>::validate_where_clause(self, &request)
    }
}

impl SqlExpressionPort for SeaglassSqlExpressionAdapter {
    fn validate_where_clause(
        &self,
        request: &SqlWhereClauseRequest,
    ) -> Result<SqlWhereClauseValidation, SqlExpressionDiagnostic> {
        seaglass_sql::WhereClauseAdapter::new()
            .parse_where_clause(&request.clause)
            .map(|_| SqlWhereClauseValidation::new(request.clause.clone()))
            .map_err(|error| SqlExpressionDiagnostic::new(error.to_string()))
    }
}

pub fn parse_custom_validation_expression(
    request: &SqlWhereClauseRequest,
) -> Result<ValidationExpression, SqlExpressionDiagnostic> {
    seaglass_sql::parse_sql(&request.clause)
        .map_err(|error| SqlExpressionDiagnostic::new(error.to_string()))
        .and_then(|parsed_expr| {
            expression_bridge::try_to_validation_expr(parsed_expr.as_sqlparser_expr())
                .map_err(|error| SqlExpressionDiagnostic::new(error.to_string()))
        })
}

#[cfg(test)]
mod tests {
    use super::{SeaglassSqlExpressionAdapter, SqlWhereClauseRequest};

    const VALID_WHERE_CLAUSE: &str = "price > 0";
    const INVALID_WHERE_CLAUSE: &str = ">>> invalid <<<";

    #[test]
    fn sql_expression_adapter_accepts_valid_typed_request() {
        let adapter = SeaglassSqlExpressionAdapter;
        let request = SqlWhereClauseRequest::new(VALID_WHERE_CLAUSE);

        let validation = adapter
            .validate_where_clause(&request)
            .expect("valid SQL where clause should pass");

        assert_eq!(validation.accepted_clause, VALID_WHERE_CLAUSE);
    }

    #[test]
    fn sql_expression_adapter_rejects_invalid_typed_request() {
        let adapter = SeaglassSqlExpressionAdapter;
        let request = SqlWhereClauseRequest::new(INVALID_WHERE_CLAUSE);

        let error = adapter
            .validate_where_clause(&request)
            .expect_err("invalid SQL where clause should fail");

        assert!(!error.message.is_empty());
    }
}
